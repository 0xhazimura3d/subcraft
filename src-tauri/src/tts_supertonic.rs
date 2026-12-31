//! Pure-Rust offline Supertonic 3 ONNX TTS engine (`Supertone/supertonic-3`).
//!
//! - 99M parameters total across 4 ONNX models (~398 MB), 44.1 kHz studio audio
//! - 31 languages including native Arabic (`ar`), English (`en`), French (`fr`), etc.
//! - 10 built-in voice styles (`F1`–`F5`, `M1`–`M5`) + expression tags (`<laugh>`, `<breath>`, `<sigh>`)
//! - Runs 100% locally on CPU via `ort` (ONNX Runtime) with cached sessions — zero Python, zero `espeak-ng`.

use crate::tts::{strip_known_emotion_tags, TtsDownloadEvent, TtsVoiceEntry};
use futures_util::StreamExt;
use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use serde::Deserialize;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock,
};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;
use unicode_normalization::UnicodeNormalization;

pub const SUPERTONIC_ENGINE_ID: &str = "supertonic";
const HF_BASE: &str = "https://huggingface.co/Supertone/supertonic-3/resolve/main";

pub const SUPERTONIC_AVAILABLE_LANGS: &[&str] = &[
    "ar", "en", "fr", "es", "de", "it", "pt", "tr", "ru", "ja", "ko", "hi", "nl", "pl", "id", "vi",
    "uk", "sv", "da", "fi", "cs", "el", "ro", "hu", "bg", "hr", "sk", "sl", "et", "lt", "lv", "na",
];

struct ModelAsset {
    rel_path: &'static str,
    approx_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        rel_path: "onnx/tts.json",
        approx_bytes: 8_500,
    },
    ModelAsset {
        rel_path: "onnx/unicode_indexer.json",
        approx_bytes: 278_000,
    },
    ModelAsset {
        rel_path: "onnx/duration_predictor.onnx",
        approx_bytes: 3_700_147,
    },
    ModelAsset {
        rel_path: "onnx/text_encoder.onnx",
        approx_bytes: 36_416_150,
    },
    ModelAsset {
        rel_path: "onnx/vocoder.onnx",
        approx_bytes: 101_424_195,
    },
    ModelAsset {
        rel_path: "onnx/vector_estimator.onnx",
        approx_bytes: 256_534_781,
    },
];

const VOICE_STYLE_FILES: &[&str] = &[
    "F1.json", "F2.json", "F3.json", "F4.json", "F5.json", "M1.json", "M2.json", "M3.json",
    "M4.json", "M5.json",
];

pub fn supertonic_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("supertonic")
}

pub fn supertonic_onnx_dir(tts_dir: &Path) -> PathBuf {
    supertonic_dir(tts_dir).join("onnx")
}

pub fn supertonic_styles_dir(tts_dir: &Path) -> PathBuf {
    supertonic_dir(tts_dir).join("voice_styles")
}

pub fn is_supertonic_installed(tts_dir: &Path) -> bool {
    let base = supertonic_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.rel_path);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() > 1024)
            .unwrap_or(false)
    })
}

pub fn supertonic_style_path(tts_dir: &Path, style_filename: &str) -> PathBuf {
    supertonic_styles_dir(tts_dir).join(style_filename)
}

pub fn is_supertonic_voice_ready(tts_dir: &Path, style_filename: &str) -> bool {
    if !is_supertonic_installed(tts_dir) {
        return false;
    }
    let p = supertonic_style_path(tts_dir, style_filename);
    std::fs::metadata(&p)
        .map(|m| m.is_file() && m.len() > 1024)
        .unwrap_or(false)
}

pub fn supertonic_voice_catalog() -> Vec<TtsVoiceEntry> {
    let specs: &[(&str, &str, &str, &str, &str, bool)] = &[
        (
            "st3_M1",
            "M1.json",
            "M1 — Warm Narrator (Male)",
            "M1 — راوٍ دافئ (ذكر)",
            "male",
            true,
        ),
        (
            "st3_F1",
            "F1.json",
            "F1 — Clear Studio (Female)",
            "F1 — استوديو واضح (أنثى)",
            "female",
            true,
        ),
        (
            "st3_M2",
            "M2.json",
            "M2 — Deep Broadcast (Male)",
            "M2 — إذاعي عميق (ذكر)",
            "male",
            false,
        ),
        (
            "st3_F2",
            "F2.json",
            "F2 — Bright & Natural (Female)",
            "F2 — طبيعي ومشرق (أنثى)",
            "female",
            false,
        ),
        (
            "st3_M3",
            "M3.json",
            "M3 — Conversational (Male)",
            "M3 — حواري طبيعي (ذكر)",
            "male",
            false,
        ),
        (
            "st3_F3",
            "F3.json",
            "F3 — Calm Documentary (Female)",
            "F3 — وثائقي هادئ (أنثى)",
            "female",
            false,
        ),
        (
            "st3_M4",
            "M4.json",
            "M4 — Crisp Explainer (Male)",
            "M4 — شرح واضح (ذكر)",
            "male",
            false,
        ),
        (
            "st3_F4",
            "F4.json",
            "F4 — Expressive Storyteller (Female)",
            "F4 — سرد تعبيري (أنثى)",
            "female",
            false,
        ),
        (
            "st3_M5",
            "M5.json",
            "M5 — Youthful & Energetic (Male)",
            "M5 — شبابي وحيوي (ذكر)",
            "male",
            false,
        ),
        (
            "st3_F5",
            "F5.json",
            "F5 — Soft & Warm (Female)",
            "F5 — ناعم ودافئ (أنثى)",
            "female",
            false,
        ),
    ];

    specs
        .iter()
        .map(|&(id, style_file, name_en, name_ar, gender, recommended)| TtsVoiceEntry {
            id: id.into(),
            engine_id: SUPERTONIC_ENGINE_ID.into(),
            name_en: name_en.into(),
            name_ar: name_ar.into(),
            language_code: "ar".into(),
            language_label_en: "Arabic + 30 Languages".into(),
            language_label_ar: "العربية + 30 لغة".into(),
            gender: gender.into(),
            quality: "studio".into(),
            onnx_filename: style_file.into(),
            config_filename: style_file.into(),
            onnx_url: format!("{HF_BASE}/voice_styles/{style_file}"),
            config_url: format!("{HF_BASE}/voice_styles/{style_file}"),
            estimated_mb: 1,
            sample_rate: 44_100,
            recommended,
        })
        .collect()
}

pub fn delete_supertonic_files(tts_dir: &Path) -> Result<(), String> {
    let dir = supertonic_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("تعذر حذف ملفات Supertonic 3: {e}"))?;
    }
    Ok(())
}

/// Download all Supertonic 3 ONNX weights, configs, and 10 voice styles (~401 MB total)
/// with streaming progress, resume support, and cancellation.
pub async fn install_supertonic3_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<PathBuf, String> {
    let base = supertonic_dir(tts_dir);
    tokio::fs::create_dir_all(supertonic_onnx_dir(tts_dir))
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::create_dir_all(supertonic_styles_dir(tts_dir))
        .await
        .map_err(|e| e.to_string())?;

    let mut queue: Vec<(String, PathBuf, u64)> = Vec::new();
    for asset in CORE_ASSETS {
        queue.push((
            format!("{HF_BASE}/{}", asset.rel_path),
            base.join(asset.rel_path),
            asset.approx_bytes,
        ));
    }
    for style in VOICE_STYLE_FILES {
        queue.push((
            format!("{HF_BASE}/voice_styles/{style}"),
            supertonic_styles_dir(tts_dir).join(style),
            292_000,
        ));
    }

    let grand_total: u64 = queue.iter().map(|(_, _, sz)| *sz).sum();
    let mut completed_bytes: u64 = 0;

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/1.2")
        .build()
        .map_err(|e| e.to_string())?;

    let _ = on_event.send(TtsDownloadEvent {
        item_id: SUPERTONIC_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: grand_total,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("جاري الاتصال لتحميل Supertonic 3 (99M ONNX)...".into()),
    });

    let started_at = Instant::now();
    let mut session_downloaded: u64 = 0;
    let mut last_emit = Instant::now();

    for (url, dest, approx_size) in &queue {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }

        if let Ok(meta) = tokio::fs::metadata(dest).await {
            if meta.is_file() && meta.len() > 1024 {
                completed_bytes += meta.len();
                continue;
            }
        }

        let part_path = dest.with_extension("part");
        let existing_part = tokio::fs::metadata(&part_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        let mut req = client.get(url);
        if existing_part > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={existing_part}-"));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("فشل الاتصال بـ Hugging Face لتحميل Supertonic 3: {e}"))?;
        let status = resp.status();

        let (mut file_done, mut file) =
            if status == reqwest::StatusCode::PARTIAL_CONTENT && existing_part > 0 {
                let f = tokio::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&part_path)
                    .await
                    .map_err(|e| e.to_string())?;
                (existing_part, f)
            } else if status.is_success() {
                let f = tokio::fs::File::create(&part_path)
                    .await
                    .map_err(|e| e.to_string())?;
                (0u64, f)
            } else {
                return Err(format!(
                    "HTTP error {} أثناء تحميل {}",
                    status.as_u16(),
                    dest.file_name().and_then(|n| n.to_str()).unwrap_or("asset")
                ));
            };

        let mut stream = resp.bytes_stream();
        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = file.flush().await;
                let total_so_far = completed_bytes + file_done;
                let _ = on_event.send(TtsDownloadEvent {
                    item_id: SUPERTONIC_ENGINE_ID.into(),
                    phase: "cancelled".into(),
                    downloaded_bytes: total_so_far,
                    total_bytes: grand_total,
                    percent: ((total_so_far as f64 / grand_total.max(1) as f64) * 100.0).min(99.0),
                    speed_bps: 0.0,
                    eta_secs: None,
                    message: Some("تم إيقاف تحميل Supertonic 3 (يمكن الاستكمال لاحقاً)".into()),
                });
                return Err("cancelled".into());
            }

            let chunk = chunk_res.map_err(|e| format!("انقطع تحميل Supertonic 3: {e}"))?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            let n = chunk.len() as u64;
            file_done += n;
            session_downloaded += n;

            if last_emit.elapsed().as_millis() >= 220 {
                last_emit = Instant::now();
                let total_so_far = completed_bytes + file_done;
                let elapsed = started_at.elapsed().as_secs_f64().max(0.1);
                let speed_bps = session_downloaded as f64 / elapsed;
                let remaining = grand_total.saturating_sub(total_so_far) as f64;
                let eta = if speed_bps > 1024.0 {
                    Some(remaining / speed_bps)
                } else {
                    None
                };
                let pct = ((total_so_far as f64 / grand_total.max(1) as f64) * 100.0).min(99.5);
                let _ = on_event.send(TtsDownloadEvent {
                    item_id: SUPERTONIC_ENGINE_ID.into(),
                    phase: "downloading".into(),
                    downloaded_bytes: total_so_far,
                    total_bytes: grand_total,
                    percent: (pct * 10.0).round() / 10.0,
                    speed_bps,
                    eta_secs: eta,
                    message: None,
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
            .map_err(|e| format!("فشل حفظ ملف Supertonic 3: {e}"))?;

        completed_bytes += file_done.max(*approx_size.min(&file_done));
    }

    let _ = on_event.send(TtsDownloadEvent {
        item_id: SUPERTONIC_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes,
        total_bytes: completed_bytes,
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("اكتمل تحميل Supertonic 3 (10 أصوات + العربية و30 لغة)".into()),
    });

    Ok(base)
}

// -----------------------------------------------------------------------------
// Supertonic 3 Config, Style Loading & Text Preprocessing
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct SupertonicConfig {
    ae: AeConfig,
    ttl: TtlConfig,
}

#[derive(Debug, Clone, Deserialize)]
struct AeConfig {
    sample_rate: usize,
    base_chunk_size: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct TtlConfig {
    chunk_compress_factor: usize,
    latent_dim: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct VoiceStyleFile {
    style_ttl: StyleTensorData,
    style_dp: StyleTensorData,
}

#[derive(Debug, Clone, Deserialize)]
struct StyleTensorData {
    data: Vec<Vec<Vec<f32>>>,
    dims: Vec<usize>,
}

struct LoadedStyle {
    ttl_dims: [usize; 3],
    ttl_data: Vec<f32>,
    dp_dims: [usize; 3],
    dp_data: Vec<f32>,
}

fn load_voice_style(path: &Path) -> Result<LoadedStyle, String> {
    let file = File::open(path).map_err(|e| format!("تعذر فتح ملف الصوت {}: {e}", path.display()))?;
    let parsed: VoiceStyleFile = serde_json::from_reader(BufReader::new(file))
        .map_err(|e| format!("ملف نمط الصوت غير صالح: {e}"))?;

    if parsed.style_ttl.dims.len() != 3 || parsed.style_dp.dims.len() != 3 {
        return Err("أبعاد نمط الصوت غير متوقعة".into());
    }
    let ttl_dims = [
        1,
        parsed.style_ttl.dims[1],
        parsed.style_ttl.dims[2],
    ];
    let dp_dims = [
        1,
        parsed.style_dp.dims[1],
        parsed.style_dp.dims[2],
    ];

    let mut ttl_data = Vec::with_capacity(ttl_dims[1] * ttl_dims[2]);
    if let Some(batch0) = parsed.style_ttl.data.first() {
        for row in batch0 {
            ttl_data.extend_from_slice(row);
        }
    }
    let mut dp_data = Vec::with_capacity(dp_dims[1] * dp_dims[2]);
    if let Some(batch0) = parsed.style_dp.data.first() {
        for row in batch0 {
            dp_data.extend_from_slice(row);
        }
    }

    if ttl_data.len() != ttl_dims[1] * ttl_dims[2] || dp_data.len() != dp_dims[1] * dp_dims[2] {
        return Err("حجم بيانات نمط الصوت لا يطابق الأبعاد".into());
    }

    Ok(LoadedStyle {
        ttl_dims,
        ttl_data,
        dp_dims,
        dp_data,
    })
}

fn is_emoji_char(c: char) -> bool {
    let u = c as u32;
    (0x1F600..=0x1F64F).contains(&u)
        || (0x1F300..=0x1F5FF).contains(&u)
        || (0x1F680..=0x1F6FF).contains(&u)
        || (0x1F700..=0x1F77F).contains(&u)
        || (0x1F780..=0x1F7FF).contains(&u)
        || (0x1F800..=0x1F8FF).contains(&u)
        || (0x1F900..=0x1F9FF).contains(&u)
        || (0x1FA00..=0x1FA6F).contains(&u)
        || (0x1FA70..=0x1FAFF).contains(&u)
        || (0x2600..=0x26FF).contains(&u)
        || (0x2700..=0x27BF).contains(&u)
        || (0x1F1E6..=0x1F1FF).contains(&u)
}

pub fn preprocess_supertonic_text(raw: &str, lang: &str) -> Result<String, String> {
    let safe_lang = if SUPERTONIC_AVAILABLE_LANGS.contains(&lang) {
        lang
    } else {
        "ar"
    };

    let stripped = strip_known_emotion_tags(raw);
    let mut text: String = stripped
        .nfkd()
        .filter(|&c| {
            !is_emoji_char(c)
                && !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{200E}' | '\u{200F}' | '\u{FEFF}')
        })
        .collect();

    const REPLACEMENTS: &[(&str, &str)] = &[
        ("–", "-"),
        ("‑", "-"),
        ("—", "-"),
        ("…", "."),
        ("؛", ";"),
        ("_", " "),
        ("\u{201C}", "\""),
        ("\u{201D}", "\""),
        ("\u{2018}", "'"),
        ("\u{2019}", "'"),
        ("´", "'"),
        ("`", "'"),
        ("[", " "),
        ("]", " "),
        ("|", " "),
        ("/", " "),
        ("#", " "),
        ("→", " "),
        ("←", " "),
        ("♥", ""),
        ("☆", ""),
        ("♡", ""),
        ("©", ""),
        ("\\", ""),
        ("@", " at "),
        ("e.g.,", "for example, "),
        ("i.e.,", "that is, "),
    ];

    for (from, to) in REPLACEMENTS {
        text = text.replace(from, to);
    }

    for (from, to) in [
        (" ,", ","),
        (" .", "."),
        (" !", "!"),
        (" ?", "?"),
        (" ؟", "؟"),
        (" ،", "،"),
        (" ;", ";"),
        (" :", ":"),
        (" '", "'"),
    ] {
        text = text.replace(from, to);
    }

    while text.contains("\"\"") {
        text = text.replace("\"\"", "\"");
    }
    while text.contains("''") {
        text = text.replace("''", "'");
    }
    while text.contains("``") {
        text = text.replace("``", "`");
    }

    // Collapse whitespace
    let collapsed: Vec<&str> = text.split_whitespace().collect();
    let mut text = collapsed.join(" ");

    if !text.is_empty() {
        let last = text.chars().last().unwrap_or('.');
        let is_terminal = matches!(
            last,
            '.' | '!'
                | '?'
                | '؟'
                | ';'
                | '؛'
                | ':'
                | ','
                | '،'
                | '\''
                | '"'
                | ')'
                | ']'
                | '}'
                | '…'
                | '。'
                | '」'
                | '』'
                | '】'
                | '〉'
                | '》'
                | '›'
                | '»'
        );
        if !is_terminal {
            text.push('.');
        }
    }

    Ok(format!("<{safe_lang}>{text}</{safe_lang}>"))
}

/// Arabic- and multilingual-aware text chunker (char-count based so multi-byte
/// Arabic UTF-8 strings aren't prematurely split in half).
pub fn chunk_supertonic_text(text: &str, lang: &str) -> Vec<String> {
    let max_chars: usize = match lang {
        "ko" | "ja" => 120,
        "ar" => 220,
        _ => 280,
    };

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut chunks = Vec::new();
    for para in trimmed.split("\n\n") {
        let para = para.trim();
        if para.is_empty() {
            continue;
        }
        if para.chars().count() <= max_chars {
            chunks.push(para.to_string());
            continue;
        }

        // Split paragraph into sentences keeping delimiters (. ! ? ؟ \n)
        let mut sentences: Vec<String> = Vec::new();
        let mut cur = String::new();
        for ch in para.chars() {
            cur.push(ch);
            if matches!(ch, '.' | '!' | '?' | '؟' | '\n') {
                let s = cur.trim().to_string();
                if !s.is_empty() {
                    sentences.push(s);
                }
                cur.clear();
            }
        }
        let rem = cur.trim().to_string();
        if !rem.is_empty() {
            sentences.push(rem);
        }

        let mut acc = String::new();
        for sent in sentences {
            if sent.chars().count() > max_chars {
                if !acc.is_empty() {
                    chunks.push(acc.trim().to_string());
                    acc.clear();
                }
                // Split long sentence on commas / Arabic commas or words
                let mut word_acc = String::new();
                for word in sent.split_whitespace() {
                    if !word_acc.is_empty()
                        && word_acc.chars().count() + word.chars().count() + 1 > max_chars
                    {
                        chunks.push(word_acc.trim().to_string());
                        word_acc.clear();
                    }
                    if !word_acc.is_empty() {
                        word_acc.push(' ');
                    }
                    word_acc.push_str(word);
                }
                if !word_acc.is_empty() {
                    chunks.push(word_acc.trim().to_string());
                }
                continue;
            }

            if !acc.is_empty() && acc.chars().count() + sent.chars().count() + 1 > max_chars {
                chunks.push(acc.trim().to_string());
                acc.clear();
            }
            if !acc.is_empty() {
                acc.push(' ');
            }
            acc.push_str(&sent);
        }
        if !acc.is_empty() {
            chunks.push(acc.trim().to_string());
        }
    }

    chunks
}

// Deterministic fast xorshift64 + Box-Muller standard normal sampler (zero extra crates).
struct NormalRng {
    state: u64,
    spare: Option<f32>,
}

impl NormalRng {
    fn from_clock() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self {
            state: nanos.max(1) ^ 0xA076_1D64_78BD_642F,
            spare: None,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_uniform(&mut self) -> f64 {
        // Uniform in (1e-12, 1.0)
        let u = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
        u.max(1e-12)
    }

    fn sample_normal(&mut self) -> f32 {
        if let Some(z) = self.spare.take() {
            return z;
        }
        let u1 = self.next_uniform();
        let u2 = self.next_uniform();
        let r = (-2.0 * u1.ln()).sqrt();
        let theta = 2.0 * std::f64::consts::PI * u2;
        self.spare = Some((r * theta.sin()) as f32);
        (r * theta.cos()) as f32
    }
}

// -----------------------------------------------------------------------------
// Cached ONNX Runtime Engine
// -----------------------------------------------------------------------------

static ORT_ENV: OnceLock<Environment> = OnceLock::new();

pub(crate) fn ort_environment() -> Result<&'static Environment, String> {
    if let Some(env) = ORT_ENV.get() {
        return Ok(env);
    }
    let env = ort::init()
        .with_name("subcraft-tts")
        .build()
        .map_err(|e| format!("فشل تهيئة بيئة ONNX Runtime: {e}"))?;
    let _ = ORT_ENV.set(env);
    ORT_ENV
        .get()
        .ok_or_else(|| "فشل حفظ بيئة ONNX Runtime".to_string())
}

struct LoadedSupertonic {
    onnx_dir: PathBuf,
    cfg: SupertonicConfig,
    indexer: Vec<i64>,
    dp: Session,
    text_enc: Session,
    vector_est: Session,
    vocoder: Session,
}

impl LoadedSupertonic {
    fn load(onnx_dir: &Path) -> Result<Self, String> {
        let env = ort_environment()?;
        let cfg_file = File::open(onnx_dir.join("tts.json"))
            .map_err(|e| format!("تعذر فتح tts.json: {e}"))?;
        let cfg: SupertonicConfig = serde_json::from_reader(BufReader::new(cfg_file))
            .map_err(|e| format!("ملف tts.json غير صالح: {e}"))?;

        let idx_file = File::open(onnx_dir.join("unicode_indexer.json"))
            .map_err(|e| format!("تعذر فتح unicode_indexer.json: {e}"))?;
        let indexer: Vec<i64> = serde_json::from_reader(BufReader::new(idx_file))
            .map_err(|e| format!("ملف unicode_indexer.json غير صالح: {e}"))?;

        let threads = num_cpus::get_physical().clamp(1, 6);
        let load_session = |filename: &str| -> Result<Session, String> {
            let p = onnx_dir.join(filename);
            Session::builder(env)
                .map_err(|e| format!("فشل تهيئة ONNX Runtime: {e}"))?
                .with_intra_threads(threads)
                .map_err(|e| format!("فشل ضبط خيوط ONNX Runtime: {e}"))?
                .commit_from_file(&p)
                .map_err(|e| format!("فشل تحميل النموذج {filename}: {e}"))
        };

        let dp = load_session("duration_predictor.onnx")?;
        let text_enc = load_session("text_encoder.onnx")?;
        let vector_est = load_session("vector_estimator.onnx")?;
        let vocoder = load_session("vocoder.onnx")?;

        Ok(Self {
            onnx_dir: onnx_dir.to_path_buf(),
            cfg,
            indexer,
            dp,
            text_enc,
            vector_est,
            vocoder,
        })
    }

    fn infer_chunk(
        &mut self,
        chunk: &str,
        lang: &str,
        style: &LoadedStyle,
        total_step: usize,
        effective_speed: f32,
        rng: &mut NormalRng,
    ) -> Result<Vec<f32>, String> {
        let processed = preprocess_supertonic_text(chunk, lang)?;
        let text_ids: Vec<i64> = processed
            .chars()
            .filter_map(|c| {
                self.indexer
                    .get(c as usize)
                    .copied()
                    .filter(|&id| id >= 0)
            })
            .collect();
        if text_ids.is_empty() {
            return Ok(Vec::new());
        }
        let seq_len = text_ids.len();
        let text_mask = vec![1.0f32; seq_len];

        let text_ids_t = Tensor::from_array(([1usize, seq_len], text_ids))
            .map_err(|e| format!("ORT tensor error (text_ids): {e}"))?;
        let text_mask_t = Tensor::from_array(([1usize, 1usize, seq_len], text_mask))
            .map_err(|e| format!("ORT tensor error (text_mask): {e}"))?;
        let style_dp_t = Tensor::from_array((style.dp_dims, style.dp_data.clone()))
            .map_err(|e| format!("ORT tensor error (style_dp): {e}"))?;
        let style_ttl_t = Tensor::from_array((style.ttl_dims, style.ttl_data.clone()))
            .map_err(|e| format!("ORT tensor error (style_ttl): {e}"))?;

        // 1. Duration predictor
        let duration_secs = {
            let dp_out = self
                .dp
                .run(ort::inputs! {
                    "text_ids" => &text_ids_t,
                    "style_dp" => &style_dp_t,
                    "text_mask" => &text_mask_t,
                })
                .map_err(|e| format!("Supertonic duration_predictor failed: {e}"))?;
            let (_, dur_slice) = dp_out["duration"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("Failed extracting duration: {e}"))?;
            let raw_dur = dur_slice.first().copied().unwrap_or(1.0).max(0.08);
            (raw_dur / effective_speed.clamp(0.35, 2.5)).max(0.08)
        };

        // 2. Text encoder
        let (emb_shape, emb_data) = {
            let enc_out = self
                .text_enc
                .run(ort::inputs! {
                    "text_ids" => &text_ids_t,
                    "style_ttl" => &style_ttl_t,
                    "text_mask" => &text_mask_t,
                })
                .map_err(|e| format!("Supertonic text_encoder failed: {e}"))?;
            let (shape, data) = enc_out["text_emb"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("Failed extracting text_emb: {e}"))?;
            if shape.len() != 3 {
                return Err("Unexpected text_emb tensor rank".into());
            }
            (
                [shape[0] as usize, shape[1] as usize, shape[2] as usize],
                data.to_vec(),
            )
        };

        let text_emb_t = Tensor::from_array((emb_shape, emb_data))
            .map_err(|e| format!("ORT tensor error (text_emb): {e}"))?;

        // 3. Flow-matching denoising loop
        let sr = self.cfg.ae.sample_rate;
        let chunk_size = self.cfg.ae.base_chunk_size * self.cfg.ttl.chunk_compress_factor;
        let wav_len = (duration_secs * sr as f32).round().max(chunk_size as f32) as usize;
        let latent_len = wav_len.div_ceil(chunk_size).max(1);
        let latent_channels = self.cfg.ttl.latent_dim * self.cfg.ttl.chunk_compress_factor;

        let mut xt_shape = [1usize, latent_channels, latent_len];
        let mut xt_data: Vec<f32> = (0..(latent_channels * latent_len))
            .map(|_| rng.sample_normal())
            .collect();

        let latent_mask_t = Tensor::from_array(([1usize, 1usize, latent_len], vec![1.0f32; latent_len]))
            .map_err(|e| format!("ORT tensor error (latent_mask): {e}"))?;
        let total_step_t = Tensor::from_array(([1usize], vec![total_step as f32]))
            .map_err(|e| format!("ORT tensor error (total_step): {e}"))?;

        for step in 0..total_step {
            let xt_t = Tensor::from_array((xt_shape, xt_data))
                .map_err(|e| format!("ORT tensor error (noisy_latent): {e}"))?;
            let cur_step_t = Tensor::from_array(([1usize], vec![step as f32]))
                .map_err(|e| format!("ORT tensor error (current_step): {e}"))?;

            let vec_out = self
                .vector_est
                .run(ort::inputs! {
                    "noisy_latent" => &xt_t,
                    "text_emb" => &text_emb_t,
                    "style_ttl" => &style_ttl_t,
                    "latent_mask" => &latent_mask_t,
                    "text_mask" => &text_mask_t,
                    "current_step" => &cur_step_t,
                    "total_step" => &total_step_t,
                })
                .map_err(|e| format!("Supertonic vector_estimator failed at step {step}: {e}"))?;

            let (d_shape, d_data) = vec_out["denoised_latent"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("Failed extracting denoised_latent: {e}"))?;
            xt_shape = [d_shape[0] as usize, d_shape[1] as usize, d_shape[2] as usize];
            xt_data = d_data.to_vec();
        }

        // 4. Vocoder → 44.1 kHz PCM f32
        let final_latent_t = Tensor::from_array((xt_shape, xt_data))
            .map_err(|e| format!("ORT tensor error (latent): {e}"))?;
        let voc_out = self
            .vocoder
            .run(ort::inputs! {
                "latent" => &final_latent_t,
            })
            .map_err(|e| format!("Supertonic vocoder failed: {e}"))?;
        let (_, wav_slice) = voc_out["wav_tts"]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed extracting wav_tts: {e}"))?;

        let target_len = ((duration_secs * sr as f32) as usize).min(wav_slice.len());
        Ok(wav_slice[..target_len].to_vec())
    }
}

pub struct SupertonicEngine {
    loaded: Mutex<Option<LoadedSupertonic>>,
}

impl Default for SupertonicEngine {
    fn default() -> Self {
        Self {
            loaded: Mutex::new(None),
        }
    }
}

impl SupertonicEngine {
    pub fn unload(&self) {
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = None;
        }
    }

    /// Synthesize text into mono 44.1 kHz f32 PCM using Supertonic 3 ONNX sessions.
    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_pcm(
        &self,
        tts_dir: &Path,
        text: &str,
        style_filename: &str,
        lang: &str,
        speed: f32,
        pitch_semitones: f32,
        quality_steps: usize,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_supertonic_installed(tts_dir) {
            return Err(
                "نموذج Supertonic 3 غير محمّل بعد — اضغط على «تحميل Supertonic 3» أولاً".into(),
            );
        }
        let style_path = supertonic_style_path(tts_dir, style_filename);
        if !style_path.is_file() {
            return Err(format!(
                "ملف الصوت «{style_filename}» غير موجود — أعد تحميل حزمة Supertonic 3"
            ));
        }

        let style = load_voice_style(&style_path)?;
        let safe_speed = if speed.is_finite() {
            speed.clamp(0.5, 2.0)
        } else {
            1.0
        };
        let safe_pitch = if pitch_semitones.is_finite() {
            pitch_semitones.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        let pitch_ratio = 2f64.powf(safe_pitch as f64 / 12.0);
        // Compensate duration so cubic pitch resampling restores exact target speed.
        let effective_speed = (safe_speed as f64 / pitch_ratio).clamp(0.35, 2.5) as f32;
        let steps = quality_steps.clamp(2, 20);
        let pause_secs = if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 2.0)
        } else {
            0.25
        };

        let cleaned_text = strip_known_emotion_tags(text);
        let chunks = chunk_supertonic_text(&cleaned_text, lang);
        if chunks.is_empty() {
            return Err("يرجى إدخال نص لتحويله إلى صوت".into());
        }

        let onnx_dir = supertonic_onnx_dir(tts_dir);
        let mut guard = self.loaded.lock().map_err(|e| e.to_string())?;
        let needs_load = match guard.as_ref() {
            Some(eng) => eng.onnx_dir != onnx_dir,
            None => true,
        };
        if needs_load {
            *guard = Some(LoadedSupertonic::load(&onnx_dir)?);
        }
        let engine = guard.as_mut().unwrap();
        let sample_rate = engine.cfg.ae.sample_rate as u32;

        let mut rng = NormalRng::from_clock();
        let mut full_pcm: Vec<f32> = Vec::new();
        let pause_samples = (pause_secs * sample_rate as f32) as usize;

        for (i, chunk) in chunks.iter().enumerate() {
            let wav = engine.infer_chunk(chunk, lang, &style, steps, effective_speed, &mut rng)?;
            if i > 0 && pause_samples > 0 {
                full_pcm.resize(full_pcm.len() + pause_samples, 0.0);
            }
            full_pcm.extend_from_slice(&wav);
        }

        if (pitch_ratio - 1.0).abs() > 1e-3 {
            full_pcm = crate::tts::resample_cubic(&full_pcm, 1, pitch_ratio);
        }

        Ok((full_pcm, sample_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preprocess_strips_emotion_tags_and_normalizes_unmapped_arabic_chars() {
        let out = preprocess_supertonic_text("[Whispering] مرحباً\u{200F}؛ كيف الحال… [Laughter]", "ar").unwrap();
        assert!(!out.contains("Whispering"));
        assert!(!out.contains("laugh"));
        assert!(!out.contains('\u{200F}'));
        assert!(!out.contains('؛'));
        assert!(!out.contains('…'));
        assert!(out.contains(';'));
        assert!(out.starts_with("<ar>") && out.ends_with("</ar>"));
    }

    #[test]
    fn preprocess_wraps_arabic_and_preserves_question_mark() {
        let out = preprocess_supertonic_text("مرحباً بكم في ساب كرافت؟", "ar").unwrap();
        assert!(out.starts_with("<ar>"));
        assert!(out.ends_with("</ar>"));
        assert!(!out.ends_with("؟.</ar>"));

        let no_punct = preprocess_supertonic_text("أهلاً بكم", "ar").unwrap();
        assert!(no_punct.ends_with(".</ar>"));
    }

    #[test]
    fn chunker_splits_long_arabic_paragraphs_cleanly() {
        let long = "الجملة الأولى العربية هنا طويلة نسبياً للتجربة. ".repeat(12);
        let chunks = chunk_supertonic_text(&long, "ar");
        assert!(chunks.len() >= 2);
        assert!(chunks.iter().all(|c| c.chars().count() <= 230));
    }

    #[test]
    fn voice_catalog_has_all_ten_supertonic_voices() {
        let voices = supertonic_voice_catalog();
        assert_eq!(voices.len(), 10);
        assert!(voices.iter().any(|v| v.id == "st3_M1" && v.sample_rate == 44_100));
        assert!(voices.iter().any(|v| v.id == "st3_F1" && v.engine_id == "supertonic"));
    }
}
