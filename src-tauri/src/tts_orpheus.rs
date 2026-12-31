//! Pure-Rust offline Orpheus 3B ONNX TTS engine
//! (`danyalmalik/Orpheus-3B-ONNX-WebGPU`).
//!
//! - Llama 3.2 3B Q4 ONNX backbone (28 layers, `f16` KV cache) + SNAC 24 kHz Q4 decoder (8.4 MB)
//! - 8 expressive English voices (`tara`, `leah`, `jess`, `leo`, `dan`, `mia`, `zac`, `zoe`)
//! - Supports inline paralinguistic tags: `<laugh>`, `<chuckle>`, `<sigh>`, `<cough>`,
//!   `<sniffle>`, `<groan>`, `<yawn>`, `<gasp>`
//! - Runs 100% locally via `ort` (ONNX Runtime) with zero-copy `f16` KV-cache handoff.

use crate::tts::{
    apply_speed_and_pitch_wsola, map_known_emotion_tags, TtsDownloadEvent, TtsVoiceEntry,
};
use crate::tts_qwen3::{split_qwen3_chunks, Qwen2BpeTokenizer};
use futures_util::StreamExt;
use half::f16;
use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

pub const ORPHEUS_ENGINE_ID: &str = "orpheus";
pub const ORPHEUS_SAMPLE_RATE: u32 = 24_000;
pub const ORPHEUS_AVAILABLE_LANGS: &[&str] = &["en"];

const HF_BASE: &str = "https://huggingface.co/danyalmalik/Orpheus-3B-ONNX-WebGPU/resolve/main";

const START_OF_HUMAN: i64 = 128_259;
const BOS_TOKEN: i64 = 128_000;
const END_OF_TURN: i64 = 128_009;
const END_OF_HUMAN: i64 = 128_260;
const START_OF_AI: i64 = 128_261;
const START_OF_SPEECH: i64 = 128_257;
const END_OF_SPEECH: i64 = 128_258;
const AUDIO_TOKEN_BASE: i64 = 128_266;
const SNAC_CODEBOOK_SIZE: i64 = 4_096;

const NUM_LAYERS: usize = 28;
const NUM_KV_HEADS: usize = 8;
const HEAD_DIM: usize = 128;
const PREFILL_SLICE: usize = 32;
const MAX_NEW_TOKENS: usize = 1_200;
const REPETITION_PENALTY: f32 = 1.3;
const TOP_P: f32 = 0.8;
const SKIP_INITIAL_SAMPLES: usize = 2_048;

struct ModelAsset {
    rel_path: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        rel_path: "tokenizer.json",
        approx_bytes: 22_849_547,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        rel_path: "onnx/model.onnx",
        approx_bytes: 246_135,
        min_valid_bytes: 10_000,
    },
    ModelAsset {
        rel_path: "onnx/model.onnx.data",
        approx_bytes: 3_194_030_336,
        min_valid_bytes: 100_000_000,
    },
    ModelAsset {
        rel_path: "onnx/snac_decoder_q4.onnx",
        approx_bytes: 8_446_438,
        min_valid_bytes: 1_000_000,
    },
];

pub fn orpheus_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("orpheus")
}

pub fn is_orpheus_installed(tts_dir: &Path) -> bool {
    let base = orpheus_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.rel_path);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn delete_orpheus_files(tts_dir: &Path) -> Result<(), String> {
    let dir = orpheus_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات Orpheus 3B: {e}"))?;
    }
    Ok(())
}

pub fn orpheus_voice_catalog() -> Vec<TtsVoiceEntry> {
    let defs: &[(&str, &str, &str, &str, bool)] = &[
        ("tara", "Tara — Conversational Expressive", "Tara — تعبيري طبيعي (أنثى)", "female", true),
        ("leah", "Leah — Warm Narrative", "Leah — دافئ سردي (أنثى)", "female", false),
        ("jess", "Jess — Bright Expressive", "Jess — حيوي مشرق (أنثى)", "female", false),
        ("mia", "Mia — Soft Studio", "Mia — ناعم استوديو (أنثى)", "female", false),
        ("zoe", "Zoe — Clear Energetic", "Zoe — واضح نشيط (أنثى)", "female", false),
        ("leo", "Leo — Natural Male", "Leo — طبيعي (ذكر)", "male", false),
        ("dan", "Dan — Calm Broadcast", "Dan — إذاعي هادئ (ذكر)", "male", false),
        ("zac", "Zac — Dynamic Male", "Zac — ديناميكي (ذكر)", "male", false),
    ];

    defs.iter()
        .map(|(spk, name_en, name_ar, gender, recommended)| TtsVoiceEntry {
            id: format!("orpheus_{spk}"),
            engine_id: ORPHEUS_ENGINE_ID.into(),
            name_en: (*name_en).into(),
            name_ar: (*name_ar).into(),
            language_code: "en".into(),
            language_label_en: "English (Expressive)".into(),
            language_label_ar: "الإنجليزية (تعبيري)".into(),
            gender: (*gender).into(),
            quality: "studio".into(),
            onnx_filename: (*spk).into(),
            config_filename: "tokenizer.json".into(),
            onnx_url: format!("{HF_BASE}/onnx/model.onnx"),
            config_url: format!("{HF_BASE}/tokenizer.json"),
            estimated_mb: 3076,
            sample_rate: ORPHEUS_SAMPLE_RATE,
            recommended: *recommended,
        })
        .collect()
}

// -----------------------------------------------------------------------------
// Resumable Asset Downloader
// -----------------------------------------------------------------------------

pub async fn install_orpheus_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<(), String> {
    let base = orpheus_dir(tts_dir);
    std::fs::create_dir_all(base.join("onnx"))
        .map_err(|e| format!("تعذر إنشاء مجلد Orpheus 3B ONNX: {e}"))?;

    let total_approx: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let _ = on_event.send(TtsDownloadEvent {
        item_id: ORPHEUS_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: total_approx,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("بدء تحميل محرك Orpheus 3B Q4 (3.08 GB)...".into()),
    });

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/0.1 (Orpheus-3B ONNX)")
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("فشل إنشاء عميل التحميل: {e}"))?;

    let mut completed_bytes: u64 = 0;
    let overall_start = Instant::now();

    for (idx, asset) in CORE_ASSETS.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: ORPHEUS_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_approx,
                percent: (completed_bytes as f64 / total_approx.max(1) as f64) * 100.0,
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Orpheus 3B".into()),
            });
            return Err("cancelled".into());
        }

        let dest = base.join(asset.rel_path);
        if let Ok(meta) = std::fs::metadata(&dest) {
            if meta.is_file() && meta.len() >= asset.min_valid_bytes {
                completed_bytes = completed_bytes.saturating_add(meta.len());
                continue;
            }
        }

        let url = format!("{HF_BASE}/{}", asset.rel_path);
        let label = format!(
            "Orpheus 3B ({}/{}) — {}",
            idx + 1,
            CORE_ASSETS.len(),
            asset.rel_path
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
        item_id: ORPHEUS_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes.max(total_approx),
        total_bytes: completed_bytes.max(total_approx),
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت محرك Orpheus 3B بنجاح!".into()),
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
                item_id: ORPHEUS_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: base_offset.saturating_add(downloaded),
                total_bytes: grand_total,
                percent: ((base_offset.saturating_add(downloaded) as f64 / grand_total.max(1) as f64)
                    * 100.0)
                    .min(99.5),
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Orpheus 3B".into()),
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
                item_id: ORPHEUS_ENGINE_ID.into(),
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
// Prompt, SNAC Unpacking & Nucleus Top-P Sampler
// -----------------------------------------------------------------------------

fn normalize_orpheus_tags(text: &str) -> String {
    map_known_emotion_tags(text, |tag| match tag {
        "[laughter]" | "[laugh]" => Some("<laugh>"),
        "[chuckle]" => Some("<chuckle>"),
        "[sigh]" => Some("<sigh>"),
        "[cough]" => Some("<cough>"),
        "[yawn]" => Some("<yawn>"),
        "[gasp]" => Some("<gasp>"),
        _ => None,
    })
}

fn build_orpheus_prompt(tokenizer: &Qwen2BpeTokenizer, voice: &str, text: &str) -> Vec<i64> {
    let normalized = normalize_orpheus_tags(text);
    let body = tokenizer.encode(&format!("{voice}: {normalized}"));
    let mut prompt = Vec::with_capacity(body.len() + 6);
    prompt.push(START_OF_HUMAN);
    prompt.push(BOS_TOKEN);
    prompt.extend(body);
    prompt.push(END_OF_TURN);
    prompt.push(END_OF_HUMAN);
    prompt.push(START_OF_AI);
    prompt.push(START_OF_SPEECH);
    prompt
}

/// Unpack Orpheus audio token stream (7 tokens per 85ms SNAC frame) into the 3 hierarchical
/// SNAC code layers `[L1 (n), L2 (2n), L3 (4n)]`.
fn unpack_orpheus_snac_codes(tokens: &[i64]) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let codes: Vec<i64> = tokens
        .iter()
        .copied()
        .filter(|&t| t >= AUDIO_TOKEN_BASE)
        .enumerate()
        .map(|(idx, t)| {
            let slot = (idx % 7) as i64;
            (t - AUDIO_TOKEN_BASE - slot * SNAC_CODEBOOK_SIZE).clamp(0, SNAC_CODEBOOK_SIZE - 1)
        })
        .collect();

    let num_frames = codes.len() / 7;
    let mut l1 = Vec::with_capacity(num_frames);
    let mut l2 = Vec::with_capacity(num_frames * 2);
    let mut l3 = Vec::with_capacity(num_frames * 4);
    for f in 0..num_frames {
        let base = f * 7;
        l1.push(codes[base]);
        l2.push(codes[base + 1]);
        l2.push(codes[base + 4]);
        l3.push(codes[base + 2]);
        l3.push(codes[base + 3]);
        l3.push(codes[base + 5]);
        l3.push(codes[base + 6]);
    }
    (l1, l2, l3)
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

fn sample_top_p(logits: &[f32], temperature: f32, top_p: f32, rng: &mut XorShift64) -> usize {
    let temp = temperature.max(0.05);
    // Keep top 128 finite candidates before sorting for fast sampling over 156k vocab
    let mut pairs: Vec<(usize, f32)> = logits
        .iter()
        .enumerate()
        .filter(|(_, &v)| v.is_finite())
        .map(|(i, &v)| (i, v / temp))
        .collect();
    if pairs.is_empty() {
        return 0;
    }
    let pre_k = 128.min(pairs.len());
    pairs.select_nth_unstable_by(pre_k - 1, |a, b| b.1.total_cmp(&a.1));
    pairs.truncate(pre_k);
    pairs.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));

    let max_l = pairs[0].1;
    let mut probs: Vec<(usize, f64)> = Vec::with_capacity(pre_k);
    let mut total = 0.0f64;
    for (idx, v) in pairs {
        let p = ((v - max_l) as f64).exp();
        total += p;
        probs.push((idx, p));
    }
    if total <= 0.0 || !total.is_finite() {
        return probs[0].0;
    }

    let cutoff_p = (top_p.clamp(0.1, 1.0) as f64) * total;
    let mut cum = 0.0;
    let mut keep = probs.len();
    for (i, &(_, p)) in probs.iter().enumerate() {
        cum += p;
        if cum >= cutoff_p {
            keep = i + 1;
            break;
        }
    }
    probs.truncate(keep.max(1));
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

fn empty_f16_kv_cache() -> Result<Vec<(String, DynValue)>, String> {
    let mut kv = Vec::with_capacity(NUM_LAYERS * 2);
    for l in 0..NUM_LAYERS {
        let k = Tensor::from_array(([1usize, NUM_KV_HEADS, 0, HEAD_DIM], Vec::<f16>::new()))
            .map_err(|e| format!("فشل تهيئة Orpheus KV key #{l}: {e}"))?
            .into_dyn();
        let v = Tensor::from_array(([1usize, NUM_KV_HEADS, 0, HEAD_DIM], Vec::<f16>::new()))
            .map_err(|e| format!("فشل تهيئة Orpheus KV value #{l}: {e}"))?
            .into_dyn();
        kv.push((format!("past_key_values.{l}.key"), k));
        kv.push((format!("past_key_values.{l}.value"), v));
    }
    Ok(kv)
}

// -----------------------------------------------------------------------------
// Cached 2-Session ONNX Engine
// -----------------------------------------------------------------------------

struct LoadedOrpheus {
    base_dir: PathBuf,
    tokenizer: Qwen2BpeTokenizer,
    lm: Session,
    snac: Session,
}

pub struct OrpheusEngine {
    inner: Mutex<Option<LoadedOrpheus>>,
}

impl Default for OrpheusEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl OrpheusEngine {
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

    fn run_lm_step(
        lm: &mut Session,
        ids: &[i64],
        total_seq_len: usize,
        kv: &mut [(String, DynValue)],
        read_logits: bool,
    ) -> Result<Option<Vec<f32>>, String> {
        let ids_t = Tensor::from_array(([1usize, ids.len()], ids.to_vec()))
            .map_err(|e| e.to_string())?
            .into_dyn();
        let mask_t = Tensor::from_array(([1usize, total_seq_len], vec![1i64; total_seq_len]))
            .map_err(|e| e.to_string())?
            .into_dyn();

        let mut inputs: Vec<(String, SessionInputValue<'_>)> = Vec::with_capacity(kv.len() + 2);
        inputs.push(("input_ids".into(), SessionInputValue::from(ids_t)));
        inputs.push(("attention_mask".into(), SessionInputValue::from(mask_t)));
        for (name, val) in kv.iter() {
            inputs.push((name.clone(), SessionInputValue::from(val)));
        }

        let mut out = lm
            .run(inputs)
            .map_err(|e| format!("فشل خطوة Orpheus 3B LM: {e}"))?;

        let logits_opt = if read_logits {
            let (shape, data_f16) = out["logits"]
                .try_extract_tensor::<f16>()
                .map_err(|e| format!("فشل قراءة logits (f16) من Orpheus 3B: {e}"))?;
            let vocab = *shape.last().unwrap_or(&0) as usize;
            let start = data_f16.len().saturating_sub(vocab);
            Some(data_f16[start..].iter().map(|v| v.to_f32()).collect())
        } else {
            None
        };

        for l in 0..NUM_LAYERS {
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
        voice: &str,
        speed: f32,
        pitch_semitones: f32,
        temperature: f32,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_orpheus_installed(tts_dir) {
            return Err("محرك Orpheus 3B غير مثبت بعد — يرجى تحميله أولاً".into());
        }

        let base = orpheus_dir(tts_dir);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "تعذر قفل جلسة Orpheus 3B".to_string())?;

        let needs_load = guard
            .as_ref()
            .map(|l| l.base_dir != base)
            .unwrap_or(true);
        if needs_load {
            let env = crate::tts_supertonic::ort_environment()?;
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 6))
                .unwrap_or(4);
            let tokenizer = Qwen2BpeTokenizer::load(&base.join("tokenizer.json"))?;

            let lm = Session::builder(env)
                .map_err(|e| format!("فشل إنشاء جلسة Orpheus LM: {e}"))?
                .with_intra_threads(threads)
                .map_err(|e| format!("فشل ضبط خيوط Orpheus LM: {e}"))?
                .commit_from_file(base.join("onnx/model.onnx"))
                .map_err(|e| format!("فشل تحميل Orpheus 3B LM ONNX: {e}"))?;

            let snac = Session::builder(env)
                .map_err(|e| format!("فشل إنشاء جلسة SNAC decoder: {e}"))?
                .with_intra_threads(threads.min(4))
                .map_err(|e| format!("فشل ضبط خيوط SNAC decoder: {e}"))?
                .commit_from_file(base.join("onnx/snac_decoder_q4.onnx"))
                .map_err(|e| format!("فشل تحميل SNAC decoder ONNX: {e}"))?;

            *guard = Some(LoadedOrpheus {
                base_dir: base,
                tokenizer,
                lm,
                snac,
            });
        }

        let loaded = guard.as_mut().ok_or("جلسة Orpheus 3B غير جاهزة")?;
        let spk = voice.trim().to_ascii_lowercase();
        let valid_voice = if matches!(
            spk.as_str(),
            "tara" | "leah" | "jess" | "leo" | "dan" | "mia" | "zac" | "zoe"
        ) {
            spk.as_str()
        } else {
            "tara"
        };

        let safe_temp = if temperature.is_finite() {
            temperature.clamp(0.2, 1.1)
        } else {
            0.6
        };
        let silence_samples = ((if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 1.5)
        } else {
            0.22
        }) * ORPHEUS_SAMPLE_RATE as f32) as usize;

        let prepared_text = normalize_orpheus_tags(text);
        let chunks = split_qwen3_chunks(&prepared_text, 200);
        if chunks.is_empty() {
            return Err("النص فارغ بعد المعالجة".into());
        }

        let mut rng = XorShift64::new(0x4F52_5048_4555_5333);
        let mut all_audio: Vec<f32> = Vec::new();

        for (chunk_idx, chunk) in chunks.iter().enumerate() {
            let prompt = build_orpheus_prompt(&loaded.tokenizer, valid_voice, chunk);
            if prompt.len() < 7 {
                continue;
            }

            let mut kv = empty_f16_kv_cache()?;
            let mut total_seq = 0usize;

            // Prefill prompt in slices (up to prompt.len() - 1) so logits don't allocate huge buffers
            let prefix_len = prompt.len() - 1;
            let mut pos = 0usize;
            while pos < prefix_len {
                let end = (pos + PREFILL_SLICE).min(prefix_len);
                total_seq += end - pos;
                let _ = Self::run_lm_step(&mut loaded.lm, &prompt[pos..end], total_seq, &mut kv, false)?;
                pos = end;
            }

            total_seq += 1;
            let mut logits = Self::run_lm_step(
                &mut loaded.lm,
                &prompt[prefix_len..],
                total_seq,
                &mut kv,
                true,
            )?
            .ok_or("لم تُرجع خطوة Orpheus logits")?;

            let mut seen: HashSet<usize> = prompt.iter().map(|&id| id as usize).collect();
            let mut generated: Vec<i64> = Vec::with_capacity(256);

            while generated.len() < MAX_NEW_TOKENS {
                for &tok in &seen {
                    if tok < logits.len() {
                        logits[tok] = if logits[tok] > 0.0 {
                            logits[tok] / REPETITION_PENALTY
                        } else {
                            logits[tok] * REPETITION_PENALTY
                        };
                    }
                }
                if generated.len() < 7 && (END_OF_SPEECH as usize) < logits.len() {
                    logits[END_OF_SPEECH as usize] = f32::NEG_INFINITY;
                }

                let next = sample_top_p(&logits, safe_temp, TOP_P, &mut rng);
                if next as i64 == END_OF_SPEECH {
                    break;
                }
                generated.push(next as i64);
                seen.insert(next);

                if generated.len() >= MAX_NEW_TOKENS {
                    break;
                }
                total_seq += 1;
                logits = Self::run_lm_step(
                    &mut loaded.lm,
                    &[next as i64],
                    total_seq,
                    &mut kv,
                    true,
                )?
                .ok_or("لم تُرجع خطوة Orpheus logits")?;
            }

            let (l1, l2, l3) = unpack_orpheus_snac_codes(&generated);
            if l1.is_empty() {
                continue;
            }

            let t0 = Tensor::from_array(([1usize, l1.len()], l1)).map_err(|e| e.to_string())?;
            let t1 = Tensor::from_array(([1usize, l2.len()], l2)).map_err(|e| e.to_string())?;
            let t2 = Tensor::from_array(([1usize, l3.len()], l3)).map_err(|e| e.to_string())?;

            let snac_out = loaded
                .snac
                .run(ort::inputs![
                    "audio_codes.0" => t0,
                    "audio_codes.1" => t1,
                    "audio_codes.2" => t2,
                ])
                .map_err(|e| format!("فشل فك ترميز SNAC لـ Orpheus 3B: {e}"))?;
            let (_, pcm) = snac_out["audio_values"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة عينات الصوت من SNAC: {e}"))?;

            let skip = SKIP_INITIAL_SAMPLES.min(pcm.len());
            if chunk_idx > 0 && !all_audio.is_empty() && silence_samples > 0 {
                all_audio.resize(all_audio.len() + silence_samples, 0.0);
            }
            all_audio.extend(pcm[skip..].iter().map(|&x| x.clamp(-1.0, 1.0)));
        }

        if all_audio.is_empty() {
            return Err("أنتج Orpheus 3B ملفاً صوتياً فارغاً".into());
        }

        all_audio = apply_speed_and_pitch_wsola(&all_audio, ORPHEUS_SAMPLE_RATE, speed, pitch_semitones);
        Ok((all_audio, ORPHEUS_SAMPLE_RATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_orpheus_tags_maps_supported_and_strips_unsupported() {
        assert_eq!(
            normalize_orpheus_tags("[Whispering] Wait [Laughter] what? [Scared] [gasp]"),
            "Wait <laugh> what? <gasp>"
        );
    }

    #[test]
    fn unpack_orpheus_snac_codes_maps_7_tokens_per_frame_correctly() {
        // 1 valid SNAC frame: slots 0..7 with codes [10, 20, 30, 40, 50, 60, 70]
        let frame_tokens: Vec<i64> = [10, 20, 30, 40, 50, 60, 70]
            .iter()
            .enumerate()
            .map(|(slot, &code)| AUDIO_TOKEN_BASE + (slot as i64) * SNAC_CODEBOOK_SIZE + code)
            .collect();
        // Add an incomplete trailing token that must be dropped
        let mut tokens = frame_tokens;
        tokens.push(AUDIO_TOKEN_BASE + 99);
        let (l1, l2, l3) = unpack_orpheus_snac_codes(&tokens);
        assert_eq!(l1, vec![10]);
        assert_eq!(l2, vec![20, 50]);
        assert_eq!(l3, vec![30, 40, 60, 70]);
    }
}
