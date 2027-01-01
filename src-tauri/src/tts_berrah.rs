//! Pure-Rust offline Berrah Moroccan Darija TTS engine (`kuln4/berrah`).
//!
//! - Full fine-tune of VoxCPM2 (2.29B) on conversational Moroccan Darija with French code-switching
//! - Outputs native 48 kHz studio mono audio via AudioVAE V2 (`audiovae.pth`)
//! - Supports zero-shot voice cloning from any reference audio clip (5–15 s)
//! - Supports Berrah tone directives: `(quiet)`, `(loud)`, `(high-pitched)`, `(low-pitched)`
//! - Runs 100% locally in pure Rust via `voxcpm-rs` (Burn `NdArray` CPU + SIMD, or `Wgpu` with `--features vulkan`).

use crate::media::decode_to_native_pcm;
use crate::tts::{
    apply_speed_and_pitch_wsola, map_known_emotion_tags, TtsDownloadEvent, TtsVoiceEntry,
};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;
use voxcpm_rs::{GenerateOptions, Prompt, PromptAudio, VoxCPM};

pub const BERRAH_ENGINE_ID: &str = "berrah";
pub const BERRAH_DEFAULT_VOICE_ID: &str = "berrah_default";
pub const BERRAH_SAMPLE_RATE: u32 = 48_000;
pub const BERRAH_AVAILABLE_LANGS: &[&str] = &["ar", "fr"];
pub const BERRAH_TONES: &[&str] = &["neutral", "quiet", "loud", "high-pitched", "low-pitched"];

const HF_BASE: &str = "https://huggingface.co/kuln4/berrah/resolve/main";
const MAX_REF_AUDIO_SECS: f32 = 15.0;
const SELF_REF_MAX_SECS: f32 = 12.0;
const MAX_WORDS_PER_CHUNK: usize = 32;
const MAX_CHARS_PER_CHUNK: usize = 200;

struct ModelAsset {
    filename: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        filename: "config.json",
        approx_bytes: 4_336,
        min_valid_bytes: 512,
    },
    ModelAsset {
        filename: "tokenizer.json",
        approx_bytes: 3_676_772,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        filename: "audiovae.pth",
        approx_bytes: 376_951_122,
        min_valid_bytes: 50_000_000,
    },
    ModelAsset {
        filename: "model.safetensors",
        approx_bytes: 9_160_089_192,
        min_valid_bytes: 1_000_000_000,
    },
];

pub fn berrah_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("berrah")
}

pub fn is_berrah_installed(tts_dir: &Path) -> bool {
    let base = berrah_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.filename);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn delete_berrah_files(tts_dir: &Path) -> Result<(), String> {
    let dir = berrah_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات Berrah: {e}"))?;
    }
    Ok(())
}

pub fn berrah_voice_catalog() -> Vec<TtsVoiceEntry> {
    vec![TtsVoiceEntry {
        id: BERRAH_DEFAULT_VOICE_ID.into(),
        engine_id: BERRAH_ENGINE_ID.into(),
        name_en: "Berrah Darija (Auto / Reference Clone)".into(),
        name_ar: "برّاح — الدارجة المغربية (تلقائي أو استنساخ من عينة)".into(),
        language_code: "ar".into(),
        language_label_en: "Moroccan Darija + French".into(),
        language_label_ar: "الدارجة المغربية + الفرنسية".into(),
        gender: "female".into(),
        quality: "studio".into(),
        onnx_filename: "model.safetensors".into(),
        config_filename: "config.json".into(),
        onnx_url: format!("{HF_BASE}/model.safetensors"),
        config_url: format!("{HF_BASE}/config.json"),
        estimated_mb: 9099,
        sample_rate: BERRAH_SAMPLE_RATE,
        recommended: true,
    }]
}

// -----------------------------------------------------------------------------
// Asset Downloader (Resumable HTTP Range — supports 9.1 GB checkpoint safely)
// -----------------------------------------------------------------------------

pub async fn install_berrah_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<(), String> {
    let base = berrah_dir(tts_dir);
    std::fs::create_dir_all(&base)
        .map_err(|e| format!("تعذر إنشاء مجلد Berrah: {e}"))?;

    let total_approx: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let _ = on_event.send(TtsDownloadEvent {
        item_id: BERRAH_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: total_approx,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("بدء تحميل نموذج Berrah للدارجة المغربية (9.1 GB)...".into()),
    });

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/1.3 (Berrah VoxCPM2)")
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("فشل إنشاء عميل التحميل: {e}"))?;

    let mut completed_bytes: u64 = 0;
    let overall_start = Instant::now();

    for (idx, asset) in CORE_ASSETS.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: BERRAH_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_approx,
                percent: (completed_bytes as f64 / total_approx.max(1) as f64) * 100.0,
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Berrah (يمكن استكمال التحميل لاحقاً)".into()),
            });
            return Err("cancelled".into());
        }

        let dest = base.join(asset.filename);
        if let Ok(meta) = std::fs::metadata(&dest) {
            if meta.is_file() && meta.len() >= asset.min_valid_bytes {
                completed_bytes = completed_bytes.saturating_add(meta.len());
                continue;
            }
        }

        let url = format!("{HF_BASE}/{}", asset.filename);
        let label = format!(
            "Berrah ({}/{}) — {}",
            idx + 1,
            CORE_ASSETS.len(),
            asset.filename
        );
        let file_bytes = download_single_asset(
            &client,
            &url,
            &dest,
            completed_bytes,
            total_approx,
            overall_start,
            &label,
            cancel_flag,
            on_event,
        )
        .await?;
        completed_bytes = completed_bytes.saturating_add(file_bytes);
    }

    let _ = on_event.send(TtsDownloadEvent {
        item_id: BERRAH_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes.max(total_approx),
        total_bytes: completed_bytes.max(total_approx),
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت محرك Berrah للدارجة المغربية بنجاح!".into()),
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn download_single_asset(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    base_offset: u64,
    grand_total: u64,
    overall_start: Instant,
    label: &str,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<u64, String> {
    let part_path = dest.with_file_name(format!(
        "{}.part",
        dest.file_name().and_then(|s| s.to_str()).unwrap_or("asset")
    ));
    let existing = tokio::fs::metadata(&part_path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let mut req = client.get(url);
    if existing > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={existing}-"));
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("فشل الاتصال بـ Hugging Face لتحميل {label}: {e}"))?;
    let status = resp.status();

    let (mut file_done, mut file) =
        if status == reqwest::StatusCode::PARTIAL_CONTENT && existing > 0 {
            let f = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&part_path)
                .await
                .map_err(|e| e.to_string())?;
            (existing, f)
        } else if status.is_success() {
            let f = tokio::fs::File::create(&part_path)
                .await
                .map_err(|e| e.to_string())?;
            (0u64, f)
        } else {
            return Err(format!("HTTP error {} أثناء تحميل {label}", status.as_u16()));
        };

    let mut stream = resp.bytes_stream();
    let mut last_emit = Instant::now();
    let started_bytes = base_offset.saturating_add(file_done);

    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = file.flush().await;
            let done_now = base_offset.saturating_add(file_done);
            let _ = on_event.send(TtsDownloadEvent {
                item_id: BERRAH_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: done_now,
                total_bytes: grand_total.max(done_now),
                percent: (done_now as f64 / grand_total.max(1) as f64 * 100.0).min(99.9),
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Berrah (يمكن استكمال التحميل لاحقاً)".into()),
            });
            return Err("cancelled".into());
        }

        let chunk = chunk_res.map_err(|e| format!("انقطع تحميل {label}: {e}"))?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        file_done = file_done.saturating_add(chunk.len() as u64);

        if last_emit.elapsed().as_millis() >= 250 {
            last_emit = Instant::now();
            let done_now = base_offset.saturating_add(file_done);
            let total_now = grand_total.max(done_now);
            let elapsed = overall_start.elapsed().as_secs_f64().max(0.1);
            let speed_bps = done_now.saturating_sub(started_bytes) as f64 / elapsed;
            let remaining = total_now.saturating_sub(done_now) as f64;
            let eta = if speed_bps > 1024.0 {
                Some(remaining / speed_bps)
            } else {
                None
            };
            let pct = ((done_now as f64 / total_now.max(1) as f64) * 100.0).min(99.5);
            let _ = on_event.send(TtsDownloadEvent {
                item_id: BERRAH_ENGINE_ID.into(),
                phase: "downloading".into(),
                downloaded_bytes: done_now,
                total_bytes: total_now,
                percent: (pct * 10.0).round() / 10.0,
                speed_bps,
                eta_secs: eta,
                message: Some(label.to_string()),
            });
        }
    }

    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    #[cfg(windows)]
    if dest.exists() {
        let _ = tokio::fs::remove_file(dest).await;
    }
    tokio::fs::rename(&part_path, dest)
        .await
        .map_err(|e| format!("فشل حفظ {label}: {e}"))?;
    Ok(file_done)
}

// -----------------------------------------------------------------------------
// Text Normalization, Berrah Tone Directives & Sentence Chunking
// -----------------------------------------------------------------------------

fn normalize_tone_name(tone: &str) -> Option<&'static str> {
    match tone.trim().to_ascii_lowercase().as_str() {
        "quiet" | "whisper" | "whispering" | "calm" => Some("quiet"),
        "loud" | "shouting" | "angry" | "excited" => Some("loud"),
        "high-pitched" | "high_pitched" | "high" => Some("high-pitched"),
        "low-pitched" | "low_pitched" | "low" => Some("low-pitched"),
        _ => None,
    }
}

/// Extract an explicit Berrah parenthetical tone directive at the start of `text`,
/// such as `(quiet)`, `(loud)`, `(high-pitched)`, or `(low-pitched)`.
fn split_explicit_tone_prefix(text: &str) -> (Option<&'static str>, &str) {
    let trimmed = text.trim_start();
    if let Some(rest) = trimmed.strip_prefix('(') {
        if let Some(close_idx) = rest.find(')') {
            let inside = &rest[..close_idx];
            if let Some(tone) = normalize_tone_name(inside) {
                return (Some(tone), rest[close_idx + 1..].trim_start());
            }
        }
    }
    (None, trimmed)
}

/// Strip bracketed Studio emotion/vocal tags (`[Whispering]`, `[Shouting]`, etc.),
/// inferring a matching Berrah tone directive when the user didn't pick one explicitly.
fn prepare_berrah_text(raw: &str, selected_tone: &str) -> (Option<&'static str>, String) {
    let (explicit_tone, without_prefix) = split_explicit_tone_prefix(raw);
    let mut inferred_tone: Option<&'static str> = None;

    let cleaned = map_known_emotion_tags(without_prefix, |tag| {
        if inferred_tone.is_none() {
            inferred_tone = match tag {
                "[whispering]" | "[whisper]" | "[calm]" => Some("quiet"),
                "[shouting]" | "[angry]" | "[excited]" => Some("loud"),
                _ => None,
            };
        }
        None
    });

    let tone = explicit_tone
        .or_else(|| normalize_tone_name(selected_tone))
        .or(inferred_tone);

    (tone, cleaned)
}

/// Split Moroccan Darija / Arabic + French text into short natural chunks
/// (Berrah works best under ~15 seconds / ~35 words per call).
fn split_berrah_chunks(text: &str) -> Vec<String> {
    let mut sentences: Vec<String> = Vec::new();
    let mut buf = String::new();

    for ch in text.chars() {
        if ch == '\n' || ch == '\r' {
            let t = buf.trim();
            if !t.is_empty() {
                sentences.push(t.to_string());
            }
            buf.clear();
            continue;
        }
        buf.push(ch);
        if matches!(ch, '.' | '!' | '?' | '؟' | '؛' | '…' | '۔') {
            let t = buf.trim();
            if !t.is_empty() {
                sentences.push(t.to_string());
            }
            buf.clear();
        }
    }
    let tail = buf.trim();
    if !tail.is_empty() {
        sentences.push(tail.to_string());
    }

    // Sub-split any overly long sentence on commas or word boundaries.
    let mut atomic: Vec<String> = Vec::new();
    for s in sentences {
        let word_count = s.split_whitespace().count();
        if word_count <= MAX_WORDS_PER_CHUNK && s.chars().count() <= MAX_CHARS_PER_CHUNK {
            atomic.push(s);
            continue;
        }

        let mut current = String::new();
        let mut cur_words = 0usize;
        for word in s.split_whitespace() {
            let next_chars = current.chars().count() + word.chars().count() + 1;
            if !current.is_empty()
                && (cur_words >= MAX_WORDS_PER_CHUNK || next_chars > MAX_CHARS_PER_CHUNK)
            {
                atomic.push(current.trim().to_string());
                current.clear();
                cur_words = 0;
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
            cur_words += 1;
            if (word.ends_with(',') || word.ends_with('،')) && cur_words >= 14 {
                atomic.push(current.trim().to_string());
                current.clear();
                cur_words = 0;
            }
        }
        if !current.trim().is_empty() {
            atomic.push(current.trim().to_string());
        }
    }

    // Merge tiny neighboring fragments while staying well under the 32-word cap.
    let mut chunks: Vec<String> = Vec::new();
    for piece in atomic {
        let p_words = piece.split_whitespace().count();
        let p_chars = piece.chars().count();
        if let Some(last) = chunks.last_mut() {
            let l_words = last.split_whitespace().count();
            let l_chars = last.chars().count();
            if l_words + p_words <= MAX_WORDS_PER_CHUNK
                && l_chars + p_chars < MAX_CHARS_PER_CHUNK
            {
                last.push(' ');
                last.push_str(&piece);
                continue;
            }
        }
        chunks.push(piece);
    }

    chunks
}

// -----------------------------------------------------------------------------
// Reference Audio Preparation
// -----------------------------------------------------------------------------

fn load_reference_prompt_audio(path: &Path) -> Result<PromptAudio, String> {
    let decoded = decode_to_native_pcm(path)
        .map_err(|e| format!("تعذر قراءة العينة الصوتية للاستنساخ: {e}"))?;
    if decoded.samples.is_empty() || decoded.sample_rate == 0 {
        return Err("ملف العينة الصوتية فارغ أو غير صالح".into());
    }

    let channels = decoded.channels.max(1) as usize;
    let total_frames = decoded.samples.len() / channels;
    let max_frames = (decoded.sample_rate as f32 * MAX_REF_AUDIO_SECS).round() as usize;
    let kept_frames = total_frames.min(max_frames.max(1));

    let mut mono = Vec::with_capacity(kept_frames);
    if channels == 1 {
        mono.extend_from_slice(&decoded.samples[..kept_frames]);
    } else {
        let inv_ch = 1.0 / channels as f32;
        for f in 0..kept_frames {
            let base = f * channels;
            let mut sum = 0.0f32;
            for c in 0..channels {
                sum += decoded.samples[base + c];
            }
            mono.push((sum * inv_ch).clamp(-1.0, 1.0));
        }
    }

    Ok(PromptAudio::Pcm {
        samples: mono,
        sample_rate: decoded.sample_rate,
    })
}

// -----------------------------------------------------------------------------
// Pure-Rust Berrah VoxCPM2 Runtime (CPU NdArray + optional Wgpu GPU)
// -----------------------------------------------------------------------------

enum LoadedBerrah {
    Cpu(VoxCPM<burn::backend::NdArray<f32>>),
    #[cfg(feature = "vulkan")]
    Wgpu(VoxCPM<burn::backend::Wgpu<f32, i32>>),
}

impl LoadedBerrah {
    fn sample_rate(&self) -> u32 {
        match self {
            LoadedBerrah::Cpu(m) => m.sample_rate(),
            #[cfg(feature = "vulkan")]
            LoadedBerrah::Wgpu(m) => m.sample_rate(),
        }
    }

    fn generate(&self, text: &str, opts: GenerateOptions) -> Result<Vec<f32>, String> {
        match self {
            LoadedBerrah::Cpu(m) => m
                .generate(text, opts)
                .map_err(|e| format!("فشل توليد الصوت عبر Berrah (CPU): {e}")),
            #[cfg(feature = "vulkan")]
            LoadedBerrah::Wgpu(m) => m
                .generate(text, opts)
                .map_err(|e| format!("فشل توليد الصوت عبر Berrah (GPU): {e}")),
        }
    }
}

pub struct BerrahEngine {
    loaded: Mutex<Option<LoadedBerrah>>,
}

impl Default for BerrahEngine {
    fn default() -> Self {
        Self {
            loaded: Mutex::new(None),
        }
    }
}

impl BerrahEngine {
    pub fn unload(&self) {
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = None;
        }
    }

    fn ensure_loaded<'a>(
        guard: &'a mut Option<LoadedBerrah>,
        tts_dir: &Path,
    ) -> Result<&'a LoadedBerrah, String> {
        if guard.is_none() {
            if !is_berrah_installed(tts_dir) {
                return Err(
                    "نموذج Berrah غير مثبت بعد — يرجى تحميل المحرك أولاً من لوحة المحركات"
                        .into(),
                );
            }
            let dir = berrah_dir(tts_dir);

            #[cfg(feature = "vulkan")]
            let use_wgpu = std::env::var("SUBCRAFT_BERRAH_BACKEND")
                .map(|v| !v.eq_ignore_ascii_case("cpu"))
                .unwrap_or(true);

            #[cfg(feature = "vulkan")]
            let model = if use_wgpu {
                let device = burn::backend::wgpu::WgpuDevice::default();
                let m = VoxCPM::<burn::backend::Wgpu<f32, i32>>::from_local(&dir, &device)
                    .map_err(|e| format!("فشل تحميل نموذج Berrah على GPU: {e}"))?;
                LoadedBerrah::Wgpu(m)
            } else {
                let device = burn::backend::ndarray::NdArrayDevice::default();
                let m = VoxCPM::<burn::backend::NdArray<f32>>::from_local(&dir, &device)
                    .map_err(|e| format!("فشل تحميل نموذج Berrah: {e}"))?;
                LoadedBerrah::Cpu(m)
            };

            #[cfg(not(feature = "vulkan"))]
            let model = {
                let device = burn::backend::ndarray::NdArrayDevice::default();
                let m = VoxCPM::<burn::backend::NdArray<f32>>::from_local(&dir, &device)
                    .map_err(|e| format!("فشل تحميل نموذج Berrah: {e}"))?;
                LoadedBerrah::Cpu(m)
            };

            *guard = Some(model);
        }
        Ok(guard.as_ref().expect("Berrah model loaded"))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_pcm(
        &self,
        tts_dir: &Path,
        text: &str,
        reference_audio_path: Option<&str>,
        tone: &str,
        cfg_value: f32,
        inference_timesteps: usize,
        speed: f32,
        pitch_semitones: f32,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        let (resolved_tone, clean_text) = prepare_berrah_text(text, tone);
        if clean_text.is_empty() {
            return Err("يرجى إدخال نص منطوق بجانب وسوم المشاعر".into());
        }

        let chunks = split_berrah_chunks(&clean_text);
        if chunks.is_empty() {
            return Err("يرجى إدخال نص لتحويله إلى صوت".into());
        }

        // Decode optional reference clip once before locking the model.
        let mut active_ref: Option<PromptAudio> = match reference_audio_path {
            Some(raw) if !raw.trim().is_empty() => {
                let p = Path::new(raw.trim());
                if !p.is_file() {
                    return Err(format!("ملف العينة الصوتية غير موجود: {}", p.display()));
                }
                Some(load_reference_prompt_audio(p)?)
            }
            _ => None,
        };

        let safe_cfg = if cfg_value.is_finite() {
            cfg_value.clamp(1.0, 3.5)
        } else {
            2.0
        };
        let safe_steps = inference_timesteps.clamp(4, 20);
        let safe_silence = if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 2.0)
        } else {
            0.25
        };

        let mut guard = self
            .loaded
            .lock()
            .map_err(|_| "تعذر قفل محرك Berrah الصوتي".to_string())?;
        let model = Self::ensure_loaded(&mut guard, tts_dir)?;
        let sample_rate = model.sample_rate().max(1);
        let silence_samples = (sample_rate as f32 * safe_silence).round() as usize;

        let mut combined: Vec<f32> = Vec::new();
        for (idx, chunk) in chunks.iter().enumerate() {
            let chunk_text = match resolved_tone {
                Some(t) => format!("({t}){chunk}"),
                None => chunk.clone(),
            };
            let word_count = chunk.split_whitespace().count().max(1);
            // ~80 ms per patch; give generous headroom without allowing runaway audio.
            let max_len = (word_count * 12).clamp(80, 420);

            let prompt = match &active_ref {
                Some(audio) => Prompt::Reference {
                    audio: audio.clone(),
                },
                None => Prompt::None,
            };

            let opts = GenerateOptions::builder()
                .cfg(safe_cfg)
                .timesteps(safe_steps)
                .min_len(2)
                .max_len(max_len)
                .prompt(prompt)
                .build();

            let wav = model.generate(&chunk_text, opts)?;

            // When no user reference clip was provided, reuse the first chunk's
            // generated voice so multi-sentence scripts keep the exact same speaker.
            if active_ref.is_none() && chunks.len() > 1 && !wav.is_empty() {
                let cap = ((sample_rate as f32 * SELF_REF_MAX_SECS).round() as usize).max(1);
                let ref_slice = &wav[..wav.len().min(cap)];
                active_ref = Some(PromptAudio::Pcm {
                    samples: ref_slice.to_vec(),
                    sample_rate,
                });
            }

            if idx > 0 && silence_samples > 0 && !combined.is_empty() && !wav.is_empty() {
                combined.resize(combined.len() + silence_samples, 0.0);
            }
            combined.extend_from_slice(&wav);
        }

        drop(guard);

        if combined.is_empty() {
            return Err("أنتج Berrah ملفاً صوتياً فارغاً".into());
        }

        let final_pcm = apply_speed_and_pitch_wsola(&combined, sample_rate, speed, pitch_semitones);
        Ok((final_pcm, sample_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn berrah_voice_catalog_exposes_darija_entry() {
        let voices = berrah_voice_catalog();
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].id, BERRAH_DEFAULT_VOICE_ID);
        assert_eq!(voices[0].engine_id, BERRAH_ENGINE_ID);
        assert_eq!(voices[0].sample_rate, 48_000);
        assert_eq!(voices[0].language_code, "ar");
    }

    #[test]
    fn prepare_berrah_text_maps_tone_and_preserves_explicit_prefix() {
        assert_eq!(
            prepare_berrah_text("(quiet)هضر غير بشوية عافاك.", "loud"),
            (Some("quiet"), "هضر غير بشوية عافاك.".to_string())
        );
        assert_eq!(
            prepare_berrah_text("[Whispering] مرحبا بيك فالمغرب", "neutral"),
            (Some("quiet"), "مرحبا بيك فالمغرب".to_string())
        );
        assert_eq!(
            prepare_berrah_text("البارح كان عندي un rendez-vous.", "high-pitched"),
            (
                Some("high-pitched"),
                "البارح كان عندي un rendez-vous.".to_string()
            )
        );
        assert_eq!(
            prepare_berrah_text("إيوا صافي.", "neutral"),
            (None, "إيوا صافي.".to_string())
        );
    }

    #[test]
    fn split_berrah_chunks_keeps_sentences_under_word_cap() {
        let long = "البارح كان عندي un rendez-vous مع le médecin، ووصلت معطلة حيت الطريق كانت عامرة بزاف. \
                    إيوا صافي، غدا نتلاقاو ف القهوة ونهضرو على هادشي بالتفصيل ونشوفو شنو غادي نديرو ف المشروع الجديد ديالنا؟ \
                    ماشي مشكل، كلشي غادي يدوز مزيان إن شاء الله!";
        let chunks = split_berrah_chunks(long);
        assert!(chunks.len() >= 2);
        for c in &chunks {
            assert!(c.split_whitespace().count() <= MAX_WORDS_PER_CHUNK);
            assert!(!c.trim().is_empty());
        }
    }
}
