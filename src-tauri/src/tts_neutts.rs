//! Pure-Rust offline Neuphonic NeuTTS-2E ONNX engine
//! (`Danny-Dasilva/neutts-2e-onnx` INT8 backbone + `KitsuMate/neutts-2e-onnx` speaker refs +
//!  `danyalmalik/NeuTTS-Air-ONNX-WebGPU` 134 MB NeuCodec 24 kHz decoder).
//!
//! - 236M Qwen3-architecture emotional TTS backbone (INT8 ONNX, ~349 MB, FP32 KV cache)
//! - 4 built-in studio speakers (`emily`, `paul`, `sophie`, `steven`)
//! - 7 controllable emotions (`neutral`, `happy`, `sad`, `angry`, `surprised`, `fearful`, `disgusted`)
//! - ~508 MB total download, fast CPU execution (3–4 threads), 24 kHz mono speech.

use crate::tts::{
    apply_speed_and_pitch_wsola, strip_known_emotion_tags, TtsDownloadEvent, TtsVoiceEntry,
};
use crate::tts_qwen3::{split_qwen3_chunks, Qwen2BpeTokenizer};
use futures_util::StreamExt;
use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;
use unicode_normalization::UnicodeNormalization;

pub const NEUTTS_ENGINE_ID: &str = "neutts";
pub const NEUTTS_SAMPLE_RATE: u32 = 24_000;
pub const NEUTTS_AVAILABLE_LANGS: &[&str] = &["en"];
pub const NEUTTS_EMOTIONS: &[&str] = &[
    "neutral",
    "happy",
    "sad",
    "angry",
    "surprised",
    "fearful",
    "disgusted",
];

const BACKBONE_URL: &str =
    "https://huggingface.co/Danny-Dasilva/neutts-2e-onnx/resolve/main/model_int8.onnx";
const TOKENIZER_URL: &str =
    "https://huggingface.co/Danny-Dasilva/neutts-2e-onnx/resolve/main/tokenizer.json";
const REFS_URL: &str =
    "https://huggingface.co/KitsuMate/neutts-2e-onnx/resolve/main/neutts.json";
const CODEC_URL: &str =
    "https://huggingface.co/danyalmalik/NeuTTS-Air-ONNX-WebGPU/resolve/main/onnx/codec_decoder.onnx";

const PREFILL_SLICE: usize = 64;
const MIN_NEW_TOKENS: usize = 50;
const TOP_K: usize = 50;
const TOP_P: f32 = 0.95;
const MIN_P: f32 = 0.05;

struct ModelAsset {
    url: &'static str,
    local_name: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        url: REFS_URL,
        local_name: "neutts.json",
        approx_bytes: 871_319,
        min_valid_bytes: 10_000,
    },
    ModelAsset {
        url: TOKENIZER_URL,
        local_name: "tokenizer.json",
        approx_bytes: 24_063_947,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        url: BACKBONE_URL,
        local_name: "model_int8.onnx",
        approx_bytes: 349_402_919,
        min_valid_bytes: 50_000_000,
    },
    ModelAsset {
        url: CODEC_URL,
        local_name: "codec_decoder.onnx",
        approx_bytes: 134_604_036,
        min_valid_bytes: 20_000_000,
    },
];

pub fn neutts_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("neutts2e")
}

pub fn is_neutts_installed(tts_dir: &Path) -> bool {
    let base = neutts_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.local_name);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn delete_neutts_files(tts_dir: &Path) -> Result<(), String> {
    let dir = neutts_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات NeuTTS-2E: {e}"))?;
    }
    Ok(())
}

pub fn neutts_voice_catalog() -> Vec<TtsVoiceEntry> {
    let defs: &[(&str, &str, &str, &str, bool)] = &[
        ("emily", "Emily — Emotional English (Female)", "Emily — إنجليزي عاطفي (أنثى)", "female", true),
        ("sophie", "Sophie — Warm English (Female)", "Sophie — إنجليزي دافئ (أنثى)", "female", false),
        ("paul", "Paul — Narrative English (Male)", "Paul — إنجليزي سردي (ذكر)", "male", false),
        ("steven", "Steven — Deep English (Male)", "Steven — إنجليزي عميق (ذكر)", "male", false),
    ];

    defs.iter()
        .map(|(spk, name_en, name_ar, gender, recommended)| TtsVoiceEntry {
            id: format!("neutts_{spk}"),
            engine_id: NEUTTS_ENGINE_ID.into(),
            name_en: (*name_en).into(),
            name_ar: (*name_ar).into(),
            language_code: "en".into(),
            language_label_en: "English (7 Emotions)".into(),
            language_label_ar: "الإنجليزية (7 مشاعر)".into(),
            gender: (*gender).into(),
            quality: "studio".into(),
            onnx_filename: (*spk).into(),
            config_filename: "neutts.json".into(),
            onnx_url: BACKBONE_URL.into(),
            config_url: REFS_URL.into(),
            estimated_mb: 508,
            sample_rate: NEUTTS_SAMPLE_RATE,
            recommended: *recommended,
        })
        .collect()
}

// -----------------------------------------------------------------------------
// Resumable Asset Downloader
// -----------------------------------------------------------------------------

pub async fn install_neutts_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<(), String> {
    let base = neutts_dir(tts_dir);
    std::fs::create_dir_all(&base)
        .map_err(|e| format!("تعذر إنشاء مجلد NeuTTS-2E: {e}"))?;

    let total_approx: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let _ = on_event.send(TtsDownloadEvent {
        item_id: NEUTTS_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: total_approx,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("بدء تحميل محرك NeuTTS-2E INT8 (508 MB)...".into()),
    });

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/0.1 (NeuTTS-2E ONNX)")
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("فشل إنشاء عميل التحميل: {e}"))?;

    let mut completed_bytes: u64 = 0;
    let overall_start = Instant::now();

    for (idx, asset) in CORE_ASSETS.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: NEUTTS_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_approx,
                percent: (completed_bytes as f64 / total_approx.max(1) as f64) * 100.0,
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل NeuTTS-2E".into()),
            });
            return Err("cancelled".into());
        }

        let dest = base.join(asset.local_name);
        if let Ok(meta) = std::fs::metadata(&dest) {
            if meta.is_file() && meta.len() >= asset.min_valid_bytes {
                completed_bytes = completed_bytes.saturating_add(meta.len());
                continue;
            }
        }

        let label = format!(
            "NeuTTS-2E ({}/{}) — {}",
            idx + 1,
            CORE_ASSETS.len(),
            asset.local_name
        );
        let file_bytes = download_single_asset(
            &client,
            asset.url,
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
        item_id: NEUTTS_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes.max(total_approx),
        total_bytes: completed_bytes.max(total_approx),
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت محرك NeuTTS-2E بنجاح!".into()),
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
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut part_os = dest.as_os_str().to_os_string();
    part_os.push(".part");
    let part = PathBuf::from(part_os);

    let mut allow_resume = true;
    let (resp, mut resume_from) = loop {
        let existing = if allow_resume {
            std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        let mut req = client.get(url);
        if existing > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={existing}-"));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("فشل الاتصال لتحميل {label}: {e}"))?;
        let status = resp.status();
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && allow_resume {
            if part.exists() {
                std::fs::remove_file(&part)
                    .map_err(|e| format!("تعذر حذف الملف الجزئي لـ {label}: {e}"))?;
            }
            allow_resume = false;
            continue;
        }
        if !status.is_success() {
            return Err(format!("فشل تحميل {label}: HTTP {status}"));
        }
        break (resp, existing);
    };
    let status = resp.status();

    let mut file = if status == reqwest::StatusCode::PARTIAL_CONTENT && resume_from > 0 {
        tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part)
            .await
            .map_err(|e| e.to_string())?
    } else {
        resume_from = 0;
        tokio::fs::File::create(&part)
            .await
            .map_err(|e| e.to_string())?
    };

    let mut downloaded = resume_from;
    let mut last_emit = Instant::now();
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = file.flush().await;
            let _ = on_event.send(TtsDownloadEvent {
                item_id: NEUTTS_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: base_offset.saturating_add(downloaded),
                total_bytes: grand_total,
                percent: ((base_offset.saturating_add(downloaded) as f64 / grand_total.max(1) as f64)
                    * 100.0)
                    .min(99.5),
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل NeuTTS-2E".into()),
            });
            return Err("cancelled".into());
        }
        let chunk = chunk_res.map_err(|e| format!("انقطع تحميل {label}: {e}"))?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);

        if last_emit.elapsed().as_millis() >= 180 {
            let total_so_far = base_offset.saturating_add(downloaded);
            let denom = grand_total.max(total_so_far).max(1);
            let elapsed = overall_start.elapsed().as_secs_f64().max(0.05);
            let speed = total_so_far as f64 / elapsed;
            let remaining = denom.saturating_sub(total_so_far) as f64;
            let eta = if speed > 1.0 {
                Some(remaining / speed)
            } else {
                None
            };
            let _ = on_event.send(TtsDownloadEvent {
                item_id: NEUTTS_ENGINE_ID.into(),
                phase: "downloading".into(),
                downloaded_bytes: total_so_far,
                total_bytes: denom,
                percent: ((total_so_far as f64 / denom as f64) * 100.0).min(99.5),
                speed_bps: speed,
                eta_secs: eta,
                message: Some(label.to_string()),
            });
            last_emit = Instant::now();
        }
    }

    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    #[cfg(windows)]
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&part, dest).map_err(|e| format!("فشل حفظ {label}: {e}"))?;
    Ok(downloaded)
}

// -----------------------------------------------------------------------------
// Metadata, Prompt Normalization & Sampler
// -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeuTtsEmotionDef {
    name: String,
    token: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeuTtsSpeakerDef {
    name: String,
    text: String,
    codes: Vec<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeuTtsManifest {
    sample_rate: u32,
    max_context: usize,
    layers: usize,
    kv_heads: usize,
    head_dim: usize,
    speech_token_ids: Vec<i64>,
    speech_start: i64,
    speech_end: i64,
    text_start: i64,
    text_end: i64,
    emotions: Vec<NeuTtsEmotionDef>,
    speakers: Vec<NeuTtsSpeakerDef>,
}

fn normalize_neutts_text(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| match c {
            '‘' | '’' => '\'',
            '“' | '”' => '"',
            other => other,
        })
        .collect();
    mapped.nfkc().collect::<String>()
}

fn normalize_default_emotion(default_emotion: &str) -> String {
    let emo = default_emotion.trim().to_ascii_lowercase();
    if NEUTTS_EMOTIONS.contains(&emo.as_str()) {
        emo
    } else {
        "neutral".to_string()
    }
}

fn match_neutts_emotion_tag(slice: &str) -> Option<(usize, &'static str)> {
    const TAG_MAP: &[(&str, &str)] = &[
        ("[happy]", "happy"),
        ("[excited]", "happy"),
        ("[sad]", "sad"),
        ("[angry]", "angry"),
        ("[shouting]", "angry"),
        ("[scared]", "fearful"),
        ("[fearful]", "fearful"),
        ("[surprised]", "surprised"),
        ("[disgusted]", "disgusted"),
        ("[neutral]", "neutral"),
        ("[calm]", "neutral"),
        ("<happy>", "happy"),
        ("<sad>", "sad"),
        ("<angry>", "angry"),
        ("<surprised>", "surprised"),
        ("<fearful>", "fearful"),
        ("<disgusted>", "disgusted"),
        ("<neutral>", "neutral"),
        ("<|happy|>", "happy"),
        ("<|sad|>", "sad"),
        ("<|angry|>", "angry"),
        ("<|surprised|>", "surprised"),
        ("<|fearful|>", "fearful"),
        ("<|disgusted|>", "disgusted"),
        ("<|neutral|>", "neutral"),
    ];
    for &(tag, emo) in TAG_MAP {
        if slice.len() >= tag.len()
            && slice.is_char_boundary(tag.len())
            && slice[..tag.len()].eq_ignore_ascii_case(tag)
        {
            return Some((tag.len(), emo));
        }
    }
    None
}

/// Split input text into `(emotion, clean_text)` segments whenever an inline emotion tag
/// appears anywhere in the script (leading or mid-paragraph), stripping unsupported vocal tags.
fn split_emotion_segments(raw: &str, default_emotion: &str) -> Vec<(String, String)> {
    let mut active_emotion = normalize_default_emotion(default_emotion);
    let mut segments: Vec<(String, String)> = Vec::new();
    let mut buf = String::new();

    let flush = |emo: &str, buf: &mut String, out: &mut Vec<(String, String)>| {
        let cleaned = strip_known_emotion_tags(buf);
        buf.clear();
        if !cleaned.is_empty() {
            out.push((emo.to_string(), cleaned));
        }
    };

    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'[' || bytes[i] == b'<' {
            if let Some((tag_len, next_emo)) = match_neutts_emotion_tag(&raw[i..]) {
                flush(&active_emotion, &mut buf, &mut segments);
                active_emotion = next_emo.to_string();
                i += tag_len;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }
    flush(&active_emotion, &mut buf, &mut segments);
    segments
}

struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self(seed.max(0x9E37_79B9_7F4A_7C15))
    }

    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let bits = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        (bits as f64) / ((1u64 << 53) as f64)
    }
}

/// Top-K -> Top-P -> Min-P sampler mirroring `Danny-Dasilva/neutts-2e-onnx/onnx_infer.py`.
fn sample_neutts(
    logits: &[f32],
    temperature: f32,
    top_k: usize,
    top_p: f32,
    min_p: f32,
    rng: &mut XorShift64,
) -> usize {
    let temp = temperature.max(0.05);
    let mut pairs: Vec<(usize, f32)> = logits
        .iter()
        .enumerate()
        .filter(|(_, &v)| v.is_finite())
        .map(|(i, &v)| (i, v / temp))
        .collect();
    if pairs.is_empty() {
        return 0;
    }
    let k = top_k.clamp(1, pairs.len());
    pairs.select_nth_unstable_by(k - 1, |a, b| b.1.total_cmp(&a.1));
    pairs.truncate(k);
    pairs.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));

    let max_l = pairs[0].1;
    let mut probs: Vec<(usize, f64)> = Vec::with_capacity(k);
    let mut sum = 0.0f64;
    for (idx, v) in pairs {
        let p = ((v - max_l) as f64).exp();
        sum += p;
        probs.push((idx, p));
    }
    if sum <= 0.0 || !sum.is_finite() {
        return probs[0].0;
    }
    for (_, p) in &mut probs {
        *p /= sum;
    }

    // Top-P filter
    if top_p < 1.0 {
        let mut cum = 0.0;
        let mut keep = 0usize;
        for &(_, p) in &probs {
            if cum < top_p as f64 || keep == 0 {
                keep += 1;
            }
            cum += p;
        }
        probs.truncate(keep.max(1));
    }

    // Min-P filter
    if min_p > 0.0 && !probs.is_empty() {
        let thresh = (min_p as f64) * probs[0].1;
        let filtered: Vec<(usize, f64)> = probs
            .iter()
            .copied()
            .filter(|&(_, p)| p >= thresh)
            .collect();
        if !filtered.is_empty() {
            probs = filtered;
        }
    }

    let kept_sum: f64 = probs.iter().map(|&(_, p)| p).sum();
    let target = rng.next_f64() * kept_sum;
    let mut acc = 0.0;
    for &(idx, p) in &probs {
        acc += p;
        if acc >= target {
            return idx;
        }
    }
    probs.last().map(|&(idx, _)| idx).unwrap_or(0)
}

fn empty_f32_kv_cache(layers: usize, kv_heads: usize, head_dim: usize) -> Result<Vec<(String, DynValue)>, String> {
    let mut kv = Vec::with_capacity(layers * 2);
    for l in 0..layers {
        let k = Tensor::from_array(([1usize, kv_heads, 0, head_dim], Vec::<f32>::new()))
            .map_err(|e| format!("فشل تهيئة NeuTTS KV key #{l}: {e}"))?
            .into_dyn();
        let v = Tensor::from_array(([1usize, kv_heads, 0, head_dim], Vec::<f32>::new()))
            .map_err(|e| format!("فشل تهيئة NeuTTS KV value #{l}: {e}"))?
            .into_dyn();
        kv.push((format!("past_key_values.{l}.key"), k));
        kv.push((format!("past_key_values.{l}.value"), v));
    }
    Ok(kv)
}

// -----------------------------------------------------------------------------
// Cached 2-Session ONNX Engine
// -----------------------------------------------------------------------------

struct LoadedNeuTts {
    base_dir: PathBuf,
    manifest: NeuTtsManifest,
    emotion_map: HashMap<String, i64>,
    token_to_speech_code: HashMap<i64, i32>,
    tokenizer: Qwen2BpeTokenizer,
    backbone: Session,
    codec: Session,
}

pub struct NeuTtsEngine {
    inner: Mutex<Option<LoadedNeuTts>>,
}

impl Default for NeuTtsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl NeuTtsEngine {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    pub fn unload(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = None;
        }
    }

    fn run_backbone_step(
        backbone: &mut Session,
        layers: usize,
        ids: &[i64],
        pos_start: usize,
        kv: &mut [(String, DynValue)],
        read_logits: bool,
    ) -> Result<Option<Vec<f32>>, String> {
        let seq_len = ids.len();
        let total_len = pos_start + seq_len;
        let ids_t = Tensor::from_array(([1usize, seq_len], ids.to_vec()))
            .map_err(|e| e.to_string())?
            .into_dyn();
        let mask_t = Tensor::from_array(([1usize, total_len], vec![1i64; total_len]))
            .map_err(|e| e.to_string())?
            .into_dyn();
        let pos_ids: Vec<i64> = (pos_start..total_len).map(|p| p as i64).collect();
        let pos_t = Tensor::from_array(([1usize, seq_len], pos_ids))
            .map_err(|e| e.to_string())?
            .into_dyn();

        let mut inputs: Vec<(String, SessionInputValue<'_>)> = Vec::with_capacity(kv.len() + 3);
        inputs.push(("input_ids".into(), SessionInputValue::from(ids_t)));
        inputs.push(("attention_mask".into(), SessionInputValue::from(mask_t)));
        inputs.push(("position_ids".into(), SessionInputValue::from(pos_t)));
        for (name, val) in kv.iter() {
            inputs.push((name.clone(), SessionInputValue::from(val)));
        }

        let mut out = backbone
            .run(inputs)
            .map_err(|e| format!("فشل خطوة NeuTTS-2E backbone: {e}"))?;

        let logits_opt = if read_logits {
            let (shape, data) = out[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة logits من NeuTTS-2E: {e}"))?;
            let vocab = *shape.last().unwrap_or(&0) as usize;
            let start = data.len().saturating_sub(vocab);
            Some(data[start..].to_vec())
        } else {
            None
        };

        for l in 0..layers {
            let next_k = out
                .remove(format!("present.{l}.key"))
                .ok_or_else(|| format!("KV key مفقود للطبقة {l}"))?;
            let next_v = out
                .remove(format!("present.{l}.value"))
                .ok_or_else(|| format!("KV value مفقود للطبقة {l}"))?;
            kv[l * 2].1 = next_k;
            kv[l * 2 + 1].1 = next_v;
        }

        Ok(logits_opt)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_pcm(
        &self,
        tts_dir: &Path,
        text: &str,
        speaker: &str,
        emotion: &str,
        speed: f32,
        pitch_semitones: f32,
        temperature: f32,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_neutts_installed(tts_dir) {
            return Err("محرك NeuTTS-2E غير مثبت بعد — يرجى تحميله أولاً".into());
        }

        let base = neutts_dir(tts_dir);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "تعذر قفل جلسة NeuTTS-2E".to_string())?;

        let needs_load = guard
            .as_ref()
            .map(|l| l.base_dir != base)
            .unwrap_or(true);
        if needs_load {
            let env = crate::tts_supertonic::ort_environment()?;
            // 3–4 threads is optimal for NeuTTS-2E INT8 on desktop CPUs
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 4))
                .unwrap_or(4);

            let manifest_raw = std::fs::read_to_string(base.join("neutts.json"))
                .map_err(|e| format!("تعذر قراءة neutts.json: {e}"))?;
            let manifest: NeuTtsManifest = serde_json::from_str(&manifest_raw)
                .map_err(|e| format!("ملف neutts.json غير صالح: {e}"))?;
            let tokenizer = Qwen2BpeTokenizer::load(&base.join("tokenizer.json"))?;

            let mut emotion_map = HashMap::with_capacity(manifest.emotions.len());
            for e in &manifest.emotions {
                emotion_map.insert(e.name.to_ascii_lowercase(), e.token);
            }
            let mut token_to_speech_code = HashMap::with_capacity(manifest.speech_token_ids.len());
            for (code_idx, &tok_id) in manifest.speech_token_ids.iter().enumerate() {
                token_to_speech_code.insert(tok_id, code_idx as i32);
            }

            let backbone = Session::builder(env)
                .map_err(|e| format!("فشل إنشاء جلسة NeuTTS-2E backbone: {e}"))?
                .with_intra_threads(threads)
                .map_err(|e| format!("فشل ضبط خيوط NeuTTS-2E backbone: {e}"))?
                .commit_from_file(base.join("model_int8.onnx"))
                .map_err(|e| format!("فشل تحميل NeuTTS-2E INT8 ONNX: {e}"))?;

            let codec = Session::builder(env)
                .map_err(|e| format!("فشل إنشاء جلسة NeuCodec decoder: {e}"))?
                .with_intra_threads(threads)
                .map_err(|e| format!("فشل ضبط خيوط NeuCodec decoder: {e}"))?
                .commit_from_file(base.join("codec_decoder.onnx"))
                .map_err(|e| format!("فشل تحميل NeuCodec decoder ONNX: {e}"))?;

            *guard = Some(LoadedNeuTts {
                base_dir: base,
                manifest,
                emotion_map,
                token_to_speech_code,
                tokenizer,
                backbone,
                codec,
            });
        }

        let loaded = guard.as_mut().ok_or("جلسة NeuTTS-2E غير جاهزة")?;

        let spk_key = speaker.trim().to_ascii_lowercase();
        let spk_def = loaded
            .manifest
            .speakers
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&spk_key))
            .or_else(|| loaded.manifest.speakers.first())
            .ok_or("لا توجد بيانات متحدثين في neutts.json")?;
        let ref_text = normalize_neutts_text(spk_def.text.trim());
        let ref_code_tokens: Vec<i64> = spk_def
            .codes
            .iter()
            .filter_map(|&c| loaded.manifest.speech_token_ids.get(c as usize).copied())
            .collect();

        let safe_temp = if temperature.is_finite() {
            temperature.clamp(0.2, 1.2)
        } else {
            0.9
        };
        let silence_samples = ((if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 1.5)
        } else {
            0.22
        }) * loaded.manifest.sample_rate as f32) as usize;

        let segments = split_emotion_segments(text, emotion);
        let mut chunks: Vec<(String, String)> = Vec::new();
        for (emo_name, seg_text) in segments {
            for c in split_qwen3_chunks(&seg_text, 220) {
                chunks.push((emo_name.clone(), c));
            }
        }
        if chunks.is_empty() {
            return Err("النص فارغ بعد المعالجة".into());
        }

        let mut rng = XorShift64::new(0x4E45_5554_5453_3245);
        let mut all_audio: Vec<f32> = Vec::new();
        let layers = loaded.manifest.layers;
        let kv_heads = loaded.manifest.kv_heads;
        let head_dim = loaded.manifest.head_dim;
        let max_ctx = loaded.manifest.max_context.max(512);
        let eos_id = loaded.manifest.speech_end;

        for (chunk_idx, (emo_name, clean_chunk)) in chunks.iter().enumerate() {
            let norm_input = normalize_neutts_text(clean_chunk);
            if norm_input.is_empty() {
                continue;
            }

            let emo_token = loaded
                .emotion_map
                .get(emo_name)
                .copied()
                .filter(|&tid| tid >= 0);

            let text_ids = if let Some(etok) = emo_token {
                let mut ids = loaded.tokenizer.encode(&ref_text);
                ids.push(etok);
                ids.extend(loaded.tokenizer.encode(&norm_input));
                ids
            } else {
                loaded
                    .tokenizer
                    .encode(&format!("{ref_text} {norm_input}"))
            };

            let mut prompt_ids = Vec::with_capacity(text_ids.len() + ref_code_tokens.len() + 4);
            prompt_ids.push(loaded.manifest.text_start);
            prompt_ids.extend(text_ids);
            prompt_ids.push(loaded.manifest.text_end);
            prompt_ids.push(loaded.manifest.speech_start);
            prompt_ids.extend_from_slice(&ref_code_tokens);

            if prompt_ids.len() + 8 >= max_ctx {
                continue;
            }

            let mut kv = empty_f32_kv_cache(layers, kv_heads, head_dim)?;
            let prefix_len = prompt_ids.len() - 1;
            let mut pos = 0usize;
            while pos < prefix_len {
                let end = (pos + PREFILL_SLICE).min(prefix_len);
                let _ = Self::run_backbone_step(
                    &mut loaded.backbone,
                    layers,
                    &prompt_ids[pos..end],
                    pos,
                    &mut kv,
                    false,
                )?;
                pos = end;
            }

            let mut logits = Self::run_backbone_step(
                &mut loaded.backbone,
                layers,
                &prompt_ids[prefix_len..],
                prefix_len,
                &mut kv,
                true,
            )?
            .ok_or("لم تُرجع خطوة NeuTTS-2E logits")?;
            let max_gen = (max_ctx - prompt_ids.len()).min(1_200);
            let mut speech_codes: Vec<i32> = Vec::with_capacity(256);

            for (cur_pos, step) in (prompt_ids.len()..).zip(0..max_gen) {
                if step < MIN_NEW_TOKENS && (eos_id as usize) < logits.len() {
                    logits[eos_id as usize] = f32::NEG_INFINITY;
                }
                let next_id = sample_neutts(&logits, safe_temp, TOP_K, TOP_P, MIN_P, &mut rng) as i64;
                if next_id == eos_id {
                    break;
                }
                if let Some(&code) = loaded.token_to_speech_code.get(&next_id) {
                    speech_codes.push(code);
                }
                if step + 1 >= max_gen {
                    break;
                }
                logits = Self::run_backbone_step(
                    &mut loaded.backbone,
                    layers,
                    &[next_id],
                    cur_pos,
                    &mut kv,
                    true,
                )?
                .ok_or("لم تُرجع خطوة NeuTTS-2E logits")?;
            }

            if speech_codes.len() < 2 {
                continue;
            }

            let codes_t = Tensor::from_array(([1usize, 1, speech_codes.len()], speech_codes))
                .map_err(|e| format!("فشل تجهيز رموز NeuCodec: {e}"))?;
            let dec_out = loaded
                .codec
                .run(ort::inputs!["codes" => codes_t])
                .map_err(|e| format!("فشل فك ترميز NeuCodec لـ NeuTTS-2E: {e}"))?;
            let (_, pcm) = dec_out["audio"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة الصوت من NeuCodec: {e}"))?;

            if chunk_idx > 0 && !all_audio.is_empty() && silence_samples > 0 {
                all_audio.resize(all_audio.len() + silence_samples, 0.0);
            }
            all_audio.extend(pcm.iter().map(|&x| x.clamp(-1.0, 1.0)));
        }

        if all_audio.is_empty() {
            return Err("أنتج NeuTTS-2E ملفاً صوتياً فارغاً".into());
        }

        all_audio = apply_speed_and_pitch_wsola(
            &all_audio,
            loaded.manifest.sample_rate,
            speed,
            pitch_semitones,
        );
        Ok((all_audio, loaded.manifest.sample_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_emotion_segments_handles_leading_mid_paragraph_and_unsupported_tags() {
        assert_eq!(
            split_emotion_segments("<happy> What a wonderful day!", "neutral"),
            vec![("happy".into(), "What a wonderful day!".into())]
        );
        assert_eq!(
            split_emotion_segments("Hello there. [Sad] I missed you. [Laughter] [Scared] Who is there?", "neutral"),
            vec![
                ("neutral".into(), "Hello there.".into()),
                ("sad".into(), "I missed you.".into()),
                ("fearful".into(), "Who is there?".into()),
            ]
        );
        assert_eq!(
            split_emotion_segments("[Whispering] Normal sentence.", "invalid"),
            vec![("neutral".into(), "Normal sentence.".into())]
        );
    }

    #[test]
    fn normalize_neutts_text_maps_curly_quotes_and_nfkc() {
        assert_eq!(
            normalize_neutts_text("“Don’t worry,” he said."),
            "\"Don't worry,\" he said."
        );
    }
}
