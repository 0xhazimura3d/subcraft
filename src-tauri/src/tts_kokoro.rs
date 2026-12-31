//! Pure-Rust offline Kokoro-82M v1.0 ONNX TTS engine
//! (`onnx-community/Kokoro-82M-v1.0-ONNX`).
//!
//! - 82M parameter StyleTTS2/ISTFTNet architecture (INT8 quantized ONNX, ~92 MB)
//! - Ultra-natural 24 kHz speech across English (US/UK), French, Spanish, Italian, Portuguese
//! - 12 curated studio voices bundled (~6 MB total for all 12 style `.bin` embeddings)
//! - Uses `espeak-ng` (or `espeak`) for accurate IPA phonemization with a pure-Rust fallback G2P
//! - Runs 100% locally on CPU via `ort` (ONNX Runtime).

use crate::media::find_binary;
use crate::tts::{
    resample_cubic, strip_known_emotion_tags, TtsDownloadEvent, TtsVoiceEntry,
};
use futures_util::StreamExt;
use ort::session::Session;
use ort::value::Tensor;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const KOKORO_ENGINE_ID: &str = "kokoro";
pub const KOKORO_SAMPLE_RATE: u32 = 24_000;
const KOKORO_STYLE_DIM: usize = 256;
const KOKORO_MAX_TOKENS: usize = 510;

pub const KOKORO_AVAILABLE_LANGS: &[&str] = &["en", "fr", "es", "it", "pt"];

const HF_BASE: &str = "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/main";

struct ModelAsset {
    rel_path: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        rel_path: "tokenizer.json",
        approx_bytes: 3_100,
        min_valid_bytes: 512,
    },
    ModelAsset {
        rel_path: "onnx/model_quantized.onnx",
        approx_bytes: 92_361_116,
        min_valid_bytes: 10_000_000,
    },
    ModelAsset {
        rel_path: "voices/af_heart.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/af_bella.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/af_nova.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/af_sky.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/am_michael.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/am_adam.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/bf_emma.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/bm_george.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/ff_siwis.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/ef_dora.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/if_sara.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "voices/pf_dora.bin",
        approx_bytes: 522_240,
        min_valid_bytes: 100_000,
    },
];

pub fn kokoro_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("kokoro")
}

pub fn kokoro_voice_path(tts_dir: &Path, rel_voice: &str) -> PathBuf {
    kokoro_dir(tts_dir).join(rel_voice)
}

pub fn is_kokoro_installed(tts_dir: &Path) -> bool {
    let base = kokoro_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.rel_path);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn is_kokoro_voice_ready(tts_dir: &Path, rel_voice: &str) -> bool {
    is_kokoro_installed(tts_dir)
        && std::fs::metadata(kokoro_voice_path(tts_dir, rel_voice))
            .map(|m| m.is_file() && m.len() >= 100_000)
            .unwrap_or(false)
}

pub fn delete_kokoro_files(tts_dir: &Path) -> Result<(), String> {
    let dir = kokoro_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات Kokoro-82M: {e}"))?;
    }
    Ok(())
}

type KokoroVoiceDef = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    bool,
);

pub fn kokoro_voice_catalog() -> Vec<TtsVoiceEntry> {
    let defs: &[KokoroVoiceDef] = &[
        (
            "af_heart",
            "Heart — American English (Studio)",
            "Heart — إنجليزي أمريكي (استوديو)",
            "en",
            "English (US)",
            "إنجليزي أمريكي",
            "female",
            true,
        ),
        (
            "af_bella",
            "Bella — American English",
            "Bella — إنجليزي أمريكي",
            "en",
            "English (US)",
            "إنجليزي أمريكي",
            "female",
            false,
        ),
        (
            "af_nova",
            "Nova — American English",
            "Nova — إنجليزي أمريكي",
            "en",
            "English (US)",
            "إنجليزي أمريكي",
            "female",
            false,
        ),
        (
            "af_sky",
            "Sky — American English",
            "Sky — إنجليزي أمريكي",
            "en",
            "English (US)",
            "إنجليزي أمريكي",
            "female",
            false,
        ),
        (
            "am_michael",
            "Michael — American English",
            "Michael — إنجليزي أمريكي",
            "en",
            "English (US)",
            "إنجليزي أمريكي",
            "male",
            false,
        ),
        (
            "am_adam",
            "Adam — American English",
            "Adam — إنجليزي أمريكي",
            "en",
            "English (US)",
            "إنجليزي أمريكي",
            "male",
            false,
        ),
        (
            "bf_emma",
            "Emma — British English",
            "Emma — إنجليزي بريطاني",
            "en",
            "English (UK)",
            "إنجليزي بريطاني",
            "female",
            false,
        ),
        (
            "bm_george",
            "George — British English",
            "George — إنجليزي بريطاني",
            "en",
            "English (UK)",
            "إنجليزي بريطاني",
            "male",
            false,
        ),
        (
            "ff_siwis",
            "Siwis — French",
            "Siwis — فرنسي",
            "fr",
            "French",
            "الفرنسية",
            "female",
            false,
        ),
        (
            "ef_dora",
            "Dora — Spanish",
            "Dora — إسباني",
            "es",
            "Spanish",
            "الإسبانية",
            "female",
            false,
        ),
        (
            "if_sara",
            "Sara — Italian",
            "Sara — إيطالي",
            "it",
            "Italian",
            "الإيطالية",
            "female",
            false,
        ),
        (
            "pf_dora",
            "Dora — Portuguese",
            "Dora — برتغالي",
            "pt",
            "Portuguese",
            "البرتغالية",
            "female",
            false,
        ),
    ];

    defs.iter()
        .map(
            |(code, name_en, name_ar, lang, lang_en, lang_ar, gender, recommended)| {
                let rel = format!("voices/{code}.bin");
                TtsVoiceEntry {
                    id: format!("kokoro_{code}"),
                    engine_id: KOKORO_ENGINE_ID.into(),
                    name_en: (*name_en).into(),
                    name_ar: (*name_ar).into(),
                    language_code: (*lang).into(),
                    language_label_en: (*lang_en).into(),
                    language_label_ar: (*lang_ar).into(),
                    gender: (*gender).into(),
                    quality: "studio".into(),
                    onnx_filename: rel.clone(),
                    config_filename: "tokenizer.json".into(),
                    onnx_url: format!("{HF_BASE}/{rel}"),
                    config_url: format!("{HF_BASE}/tokenizer.json"),
                    estimated_mb: 99,
                    sample_rate: KOKORO_SAMPLE_RATE,
                    recommended: *recommended,
                }
            },
        )
        .collect()
}

// -----------------------------------------------------------------------------
// Asset Downloader (Resumable HTTP Range)
// -----------------------------------------------------------------------------

pub async fn install_kokoro_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<(), String> {
    let base = kokoro_dir(tts_dir);
    std::fs::create_dir_all(base.join("onnx"))
        .map_err(|e| format!("تعذر إنشاء مجلد Kokoro ONNX: {e}"))?;
    std::fs::create_dir_all(base.join("voices"))
        .map_err(|e| format!("تعذر إنشاء مجلد أصوات Kokoro: {e}"))?;

    let total_approx: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let _ = on_event.send(TtsDownloadEvent {
        item_id: KOKORO_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: total_approx,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("بدء تحميل محرك Kokoro-82M (99 MB)...".into()),
    });

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/0.1 (Kokoro-82M ONNX)")
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("فشل إنشاء عميل التحميل: {e}"))?;

    let mut completed_bytes: u64 = 0;
    let overall_start = Instant::now();

    for (idx, asset) in CORE_ASSETS.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: KOKORO_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_approx,
                percent: (completed_bytes as f64 / total_approx.max(1) as f64) * 100.0,
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Kokoro-82M".into()),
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
            "Kokoro-82M ({}/{}) — {}",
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
        item_id: KOKORO_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes.max(total_approx),
        total_bytes: completed_bytes.max(total_approx),
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت Kokoro-82M مع 12 صوتاً بنجاح!".into()),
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
                item_id: KOKORO_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: base_offset.saturating_add(downloaded),
                total_bytes: grand_total,
                percent: ((base_offset.saturating_add(downloaded) as f64 / grand_total.max(1) as f64)
                    * 100.0)
                    .min(99.5),
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Kokoro-82M".into()),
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
                item_id: KOKORO_ENGINE_ID.into(),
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
// Tokenizer & IPA Phonemizer (`espeak-ng` + Pure-Rust Fallback G2P)
// -----------------------------------------------------------------------------

#[derive(Deserialize)]
struct KokoroTokenizerFile {
    model: KokoroTokenizerModel,
}

#[derive(Deserialize)]
struct KokoroTokenizerModel {
    vocab: HashMap<String, i64>,
}

fn load_kokoro_vocab(path: &Path) -> Result<HashMap<char, i64>, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("تعذر قراءة tokenizer.json لـ Kokoro: {e}"))?;
    let parsed: KokoroTokenizerFile = serde_json::from_str(&raw)
        .map_err(|e| format!("ملف tokenizer.json لـ Kokoro غير صالح: {e}"))?;
    let mut map = HashMap::with_capacity(parsed.model.vocab.len());
    for (k, v) in parsed.model.vocab {
        let mut chars = k.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            map.insert(ch, v);
        }
    }
    Ok(map)
}

fn find_espeak_binary() -> Option<PathBuf> {
    if let Some(p) = find_binary("espeak-ng").or_else(|| find_binary("espeak")) {
        return Some(p);
    }
    #[cfg(windows)]
    {
        for candidate in [
            r"C:\Program Files\eSpeak NG\espeak-ng.exe",
            r"C:\Program Files (x86)\eSpeak NG\espeak-ng.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn espeak_voice_for_kokoro_file(rel_voice: &str) -> &'static str {
    let stem = Path::new(rel_voice)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("af_heart");
    match stem.as_bytes().first().copied().unwrap_or(b'a') {
        b'b' => "en-gb",
        b'f' => "fr-fr",
        b'e' => "es",
        b'i' => "it",
        b'p' => "pt-br",
        b'h' => "hi",
        _ => "en-us",
    }
}

/// Normalize IPA output from `espeak-ng` into Kokoro's 115-symbol IPA vocabulary.
fn normalize_ipa_for_kokoro(ipa: &str) -> String {
    let mut s = ipa
        .replace(['\r', '\n'], " ")
        .replace("t\u{0361}ʃ", "ʧ")
        .replace("d\u{0361}ʒ", "ʤ")
        .replace("t\u{0361}s", "ʦ")
        .replace("d\u{0361}z", "ʣ")
        .replace("tʃ", "ʧ")
        .replace("dʒ", "ʤ")
        .replace(['\u{0361}', '\u{200d}'], "")
        .replace('g', "ɡ")
        .replace('ɝ', "ɜːɹ");

    // Collapse duplicate whitespace
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.drain(..) {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn run_espeak_ipa(espeak: &Path, lang: &str, text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let mut cmd = Command::new(espeak);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = cmd
        .args(["-q", "--ipa", "-v", lang, "--", trimmed])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    Some(normalize_ipa_for_kokoro(&raw))
}

/// Lightweight pure-Rust fallback letter-to-IPA converter used only when
/// `espeak-ng` / `espeak` is not installed on the user's machine.
fn fallback_latin_g2p(text: &str) -> String {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match (c, next) {
            ('t', Some('h')) => {
                out.push('θ');
                i += 2;
            }
            ('s', Some('h')) => {
                out.push('ʃ');
                i += 2;
            }
            ('c', Some('h')) => {
                out.push('ʧ');
                i += 2;
            }
            ('p', Some('h')) => {
                out.push('f');
                i += 2;
            }
            ('n', Some('g')) => {
                out.push('ŋ');
                i += 2;
            }
            ('o', Some('o')) => {
                out.push_str("uː");
                i += 2;
            }
            ('e', Some('e')) | ('e', Some('a')) => {
                out.push_str("iː");
                i += 2;
            }
            ('a', Some('i')) | ('a', Some('y')) => {
                out.push_str("eɪ");
                i += 2;
            }
            ('o', Some('u')) | ('o', Some('w')) => {
                out.push_str("aʊ");
                i += 2;
            }
            ('q', Some('u')) => {
                out.push_str("kw");
                i += 2;
            }
            _ => {
                match c {
                    'a' => out.push('æ'),
                    'e' => out.push('ɛ'),
                    'i' => out.push('ɪ'),
                    'o' => out.push('ɑ'),
                    'u' => out.push('ʌ'),
                    'c' => out.push('k'),
                    'g' => out.push('ɡ'),
                    'j' => out.push('ʤ'),
                    'r' => out.push('ɹ'),
                    'x' => out.push_str("ks"),
                    'y' => out.push('j'),
                    'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 'm' | 'n' | 'p' | 's' | 't' | 'v' | 'w'
                    | 'z' | ' ' | '.' | ',' | '!' | '?' | ';' | ':' | '—' | '…' | '(' | ')' => {
                        out.push(c)
                    }
                    '\'' | '’' => {}
                    _ => out.push(' '),
                }
                i += 1;
            }
        }
    }
    normalize_ipa_for_kokoro(&out)
}

/// Convert input text into Kokoro IPA while preserving clause punctuation
/// (`,`, `.`, `!`, `?`, `;`, `:`, `—`, `…`) so prosody and pauses sound natural.
fn phonemize_text(text: &str, espeak_lang: &str) -> String {
    let espeak = find_espeak_binary();
    let mut result = String::with_capacity(text.len() * 2);
    let mut buf = String::new();

    let flush_buf = |buf: &mut String, out: &mut String| {
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            let ipa = espeak
                .as_deref()
                .and_then(|bin| run_espeak_ipa(bin, espeak_lang, trimmed))
                .unwrap_or_else(|| fallback_latin_g2p(trimmed));
            if !ipa.is_empty() {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(&ipa);
            }
        }
        buf.clear();
    };

    for ch in text.chars() {
        let mapped_punct = match ch {
            ',' | '،' => Some(','),
            '.' => Some('.'),
            '!' => Some('!'),
            '?' | '؟' => Some('?'),
            ';' | '؛' => Some(';'),
            ':' => Some(':'),
            '—' | '–' => Some('—'),
            '…' => Some('…'),
            _ => None,
        };
        if let Some(p) = mapped_punct {
            flush_buf(&mut buf, &mut result);
            result.push(p);
            result.push(' ');
        } else {
            buf.push(ch);
        }
    }
    flush_buf(&mut buf, &mut result);
    result.trim().to_string()
}

fn tokenize_phonemes(ipa: &str, vocab: &HashMap<char, i64>) -> Vec<i64> {
    ipa.chars().filter_map(|ch| vocab.get(&ch).copied()).collect()
}

/// Split long text into natural sentence chunks before phonemization.
fn split_kokoro_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();

    for paragraph in text.split('\n') {
        let p = paragraph.trim();
        if p.is_empty() {
            continue;
        }
        let mut sentence = String::new();
        for ch in p.chars() {
            sentence.push(ch);
            if matches!(ch, '.' | '!' | '?' | '…' | ';') && sentence.chars().count() >= 18 {
                let s = sentence.trim().to_string();
                if !current.is_empty() && current.chars().count() + s.chars().count() + 1 > max_chars
                {
                    chunks.push(std::mem::take(&mut current));
                }
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(&s);
                sentence.clear();
            }
        }
        let rem = sentence.trim();
        if !rem.is_empty() {
            if !current.is_empty() && current.chars().count() + rem.chars().count() + 1 > max_chars
            {
                chunks.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(rem);
        }
        if !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
        }
    }

    // Hard-split any still-oversized chunk on word boundaries
    let mut final_chunks = Vec::new();
    for ch in chunks {
        if ch.chars().count() <= max_chars {
            final_chunks.push(ch);
        } else {
            let mut acc = String::new();
            for word in ch.split_whitespace() {
                if !acc.is_empty() && acc.chars().count() + word.chars().count() + 1 > max_chars {
                    final_chunks.push(std::mem::take(&mut acc));
                }
                if !acc.is_empty() {
                    acc.push(' ');
                }
                acc.push_str(word);
            }
            if !acc.is_empty() {
                final_chunks.push(acc);
            }
        }
    }
    final_chunks
}

/// Split an oversized phoneme token vector safely below Kokoro's 510-token limit.
fn split_token_windows(tokens: &[i64], space_id: i64, max_len: usize) -> Vec<Vec<i64>> {
    if tokens.len() <= max_len {
        return vec![tokens.to_vec()];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < tokens.len() {
        let hard_end = (start + max_len).min(tokens.len());
        if hard_end == tokens.len() {
            out.push(tokens[start..hard_end].to_vec());
            break;
        }
        // Prefer splitting on a space token inside the second half of the window
        let mut split_at = hard_end;
        for i in (start + max_len / 2..hard_end).rev() {
            if tokens[i] == space_id {
                split_at = i;
                break;
            }
        }
        let slice = &tokens[start..split_at];
        if !slice.is_empty() {
            out.push(slice.to_vec());
        }
        start = if split_at < tokens.len() && tokens[split_at] == space_id {
            split_at + 1
        } else {
            split_at
        };
    }
    out
}

fn load_voice_style_vector(voice_path: &Path, token_len: usize) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(voice_path)
        .map_err(|e| format!("تعذر قراءة ملف صوت Kokoro: {e}"))?;
    let total_floats = bytes.len() / 4;
    let total_rows = total_floats / KOKORO_STYLE_DIM;
    if total_rows == 0 {
        return Err("ملف صوت Kokoro تالف أو فارغ".into());
    }
    let row_idx = token_len.min(total_rows - 1);
    let byte_start = row_idx * KOKORO_STYLE_DIM * 4;
    let byte_end = byte_start + KOKORO_STYLE_DIM * 4;
    let mut style = Vec::with_capacity(KOKORO_STYLE_DIM);
    for &chunk in bytes[byte_start..byte_end].as_chunks::<4>().0 {
        style.push(f32::from_le_bytes(chunk));
    }
    Ok(style)
}

// -----------------------------------------------------------------------------
// Cached ONNX Runtime Engine
// -----------------------------------------------------------------------------

struct LoadedKokoro {
    base_dir: PathBuf,
    session: Session,
    vocab: HashMap<char, i64>,
}

pub struct KokoroEngine {
    inner: Mutex<Option<LoadedKokoro>>,
}

impl Default for KokoroEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl KokoroEngine {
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

    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_pcm(
        &self,
        tts_dir: &Path,
        text: &str,
        rel_voice: &str,
        speed: f32,
        pitch_semitones: f32,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_kokoro_installed(tts_dir) {
            return Err("محرك Kokoro-82M غير مثبت بعد — يرجى تحميله أولاً".into());
        }

        let voice_path = kokoro_voice_path(tts_dir, rel_voice);
        if !voice_path.is_file() {
            return Err(format!("ملف صوت Kokoro غير موجود: {rel_voice}"));
        }

        let base = kokoro_dir(tts_dir);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "تعذر قفل جلسة Kokoro-82M".to_string())?;

        let needs_load = guard
            .as_ref()
            .map(|l| l.base_dir != base)
            .unwrap_or(true);
        if needs_load {
            let env = crate::tts_supertonic::ort_environment()?;
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 8))
                .unwrap_or(4);
            let session = Session::builder(env)
                .map_err(|e| format!("فشل إنشاء جلسة Kokoro ONNX: {e}"))?
                .with_intra_threads(threads)
                .map_err(|e| format!("فشل ضبط خيوط Kokoro ONNX: {e}"))?
                .commit_from_file(base.join("onnx/model_quantized.onnx"))
                .map_err(|e| format!("فشل تحميل نموذج Kokoro-82M ONNX: {e}"))?;
            let vocab = load_kokoro_vocab(&base.join("tokenizer.json"))?;
            *guard = Some(LoadedKokoro {
                base_dir: base,
                session,
                vocab,
            });
        }

        let loaded = guard.as_mut().ok_or("جلسة Kokoro غير جاهزة")?;
        let espeak_lang = espeak_voice_for_kokoro_file(rel_voice);
        let space_id = loaded.vocab.get(&' ').copied().unwrap_or(16);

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
        // Compensate Kokoro's internal speed so post-resampling preserves exact duration
        let model_speed = (safe_speed as f64 / pitch_ratio).clamp(0.5, 2.0) as f32;

        let silence_samples = ((if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 1.5)
        } else {
            0.22
        }) * KOKORO_SAMPLE_RATE as f32) as usize;

        let clean_text = strip_known_emotion_tags(text);
        let text_chunks = split_kokoro_chunks(&clean_text, 240);
        if text_chunks.is_empty() {
            return Err("النص فارغ بعد المعالجة".into());
        }

        let mut all_samples: Vec<f32> = Vec::new();
        let mut first_window = true;

        for chunk in &text_chunks {
            let ipa = phonemize_text(chunk, espeak_lang);
            let raw_tokens = tokenize_phonemes(&ipa, &loaded.vocab);
            if raw_tokens.is_empty() {
                continue;
            }
            for window in split_token_windows(&raw_tokens, space_id, KOKORO_MAX_TOKENS.min(460)) {
                if window.is_empty() {
                    continue;
                }
                let style = load_voice_style_vector(&voice_path, window.len())?;

                let mut input_ids = Vec::with_capacity(window.len() + 2);
                input_ids.push(0i64);
                input_ids.extend_from_slice(&window);
                input_ids.push(0i64);

                let ids_tensor = Tensor::from_array(([1usize, input_ids.len()], input_ids))
                    .map_err(|e| format!("فشل إنشاء input_ids لـ Kokoro: {e}"))?;
                let style_tensor = Tensor::from_array(([1usize, KOKORO_STYLE_DIM], style))
                    .map_err(|e| format!("فشل إنشاء style لـ Kokoro: {e}"))?;
                let speed_tensor = Tensor::from_array(([1usize], vec![model_speed]))
                    .map_err(|e| format!("فشل إنشاء speed لـ Kokoro: {e}"))?;

                let outputs = loaded
                    .session
                    .run(ort::inputs![
                        "input_ids" => ids_tensor,
                        "style" => style_tensor,
                        "speed" => speed_tensor,
                    ])
                    .map_err(|e| format!("فشل تشغيل Kokoro-82M ONNX: {e}"))?;

                let (_, pcm) = outputs[0]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("فشل قراءة الصوت من Kokoro-82M: {e}"))?;

                if !first_window && silence_samples > 0 {
                    all_samples.resize(all_samples.len() + silence_samples, 0.0);
                }
                first_window = false;
                all_samples.extend_from_slice(pcm);
            }
        }

        if all_samples.is_empty() {
            return Err("لم ينتج Kokoro-82M أي عينات صوتية — تحقق من لغة النص (يدعم الإنجليزية/الفرنسية/الإسبانية/الإيطالية/البرتغالية)".into());
        }

        if (pitch_ratio - 1.0).abs() > 1e-3 {
            all_samples = resample_cubic(&all_samples, 1, pitch_ratio);
        }

        Ok((all_samples, KOKORO_SAMPLE_RATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_ipa_maps_affricates_and_ascii_g() {
        let ipa = normalize_ipa_for_kokoro("t\u{0361}ʃɪp  d\u{0361}ʒʌg\n");
        assert_eq!(ipa, "ʧɪp ʤʌɡ");
    }

    #[test]
    fn split_token_windows_respects_max_len_and_spaces() {
        let tokens = vec![50, 51, 16, 52, 53, 16, 54, 55, 56];
        let windows = split_token_windows(&tokens, 16, 6);
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0], vec![50, 51, 16, 52, 53]);
        assert_eq!(windows[1], vec![54, 55, 56]);
    }

    #[test]
    fn fallback_g2p_handles_english_cleanly() {
        let ipa = fallback_latin_g2p("Thank you, SubCraft!");
        assert!(ipa.contains('θ'));
        assert!(ipa.contains(','));
        assert!(ipa.contains('!'));
    }
}
