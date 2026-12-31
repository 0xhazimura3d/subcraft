//! Pure-Rust offline Qwen3-TTS 0.6B CustomVoice ONNX engine
//! (`iNdioNicarao/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX` CPU-native Q8 Talker +
//!  `danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU` Q4 embeds & CPU Q8 Code Predictor +
//!  `danyalmalik/Qwen3-TTS-Tokenizer-12Hz-ONNX-WebGPU` Q4 12 Hz Codec Decoder).
//!
//! - 100% CPU-native ONNX Runtime execution (no WebGPU/CUDA-only fused QK-Norm GQA ops)
//! - ~856 MB total download, 7 built-in studio speakers, 10 languages, 24 kHz output
//! - Pure-Rust Qwen2 byte-level BPE tokenizer + zero-copy `DynValue` KV-cache reuse.

use crate::tts::{
    apply_speed_and_pitch_wsola, strip_known_emotion_tags, TtsDownloadEvent, TtsVoiceEntry,
};
use futures_util::StreamExt;
use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

pub const QWEN3_ENGINE_ID: &str = "qwen3";
pub const QWEN3_SAMPLE_RATE: u32 = 24_000;

pub const QWEN3_AVAILABLE_LANGS: &[&str] = &[
    "en", "fr", "de", "es", "it", "pt", "ru", "zh", "ja", "ko",
];

const MODEL_HF_BASE: &str =
    "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main";
const DECODER_HF_BASE: &str =
    "https://huggingface.co/danyalmalik/Qwen3-TTS-Tokenizer-12Hz-ONNX-WebGPU/resolve/main";

const CP_LAYERS: usize = 5;
const NUM_KV_HEADS: usize = 8;
const HEAD_DIM: usize = 128;
const HIDDEN_SIZE: usize = 1024;
const TALKER_VOCAB: usize = 3072;
const CP_VOCAB: usize = 2048;
const NUM_CODE_GROUPS: usize = 16;

// Standard Qwen3-TTS special token IDs (also loaded/verified from config.json)
const IM_START_ID: i64 = 151644;
const ASSISTANT_ID: i64 = 77091;
const NEWLINE_ID: i64 = 198;
const TTS_PAD_ID: i64 = 151671;
const TTS_BOS_ID: i64 = 151672;
const TTS_EOS_ID: i64 = 151673;

const CODEC_PAD_ID: i64 = 2148;
const CODEC_BOS_ID: i64 = 2149;
const CODEC_EOS_ID: i64 = 2150;
const CODEC_THINK_ID: i64 = 2154;
const CODEC_THINK_BOS_ID: i64 = 2156;
const CODEC_THINK_EOS_ID: i64 = 2157;

const MAX_FRAMES_PER_CHUNK: usize = 420;
const DECODER_CHUNK_FRAMES: usize = 300;
const DECODER_LEFT_CTX: usize = 25;
const SAMPLES_PER_FRAME: usize = 1920;

struct ModelAsset {
    url: &'static str,
    rel_path: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main/config.json",
        rel_path: "config.json",
        approx_bytes: 4_908,
        min_valid_bytes: 512,
    },
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main/tokenizer.json",
        rel_path: "tokenizer.json",
        approx_bytes: 11_423_986,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main/text_embed_q4.onnx",
        rel_path: "text_embed_q4.onnx",
        approx_bytes: 97_239_399,
        min_valid_bytes: 10_000_000,
    },
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main/codec_embed_q4.onnx",
        rel_path: "codec_embed_q4.onnx",
        approx_bytes: 21_627_240,
        min_valid_bytes: 5_000_000,
    },
    ModelAsset {
        url: "https://huggingface.co/iNdioNicarao/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX/resolve/main/talker_q8.onnx",
        rel_path: "talker_q8.onnx",
        approx_bytes: 467_743_601,
        min_valid_bytes: 100_000_000,
    },
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main/code_predictor/model.onnx",
        rel_path: "code_predictor/model.onnx",
        approx_bytes: 56_354,
        min_valid_bytes: 10_000,
    },
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-12Hz-0.6B-CustomVoice-ONNX-WebGPU/resolve/main/code_predictor/model.onnx.data",
        rel_path: "code_predictor/model.onnx.data",
        approx_bytes: 157_483_008,
        min_valid_bytes: 20_000_000,
    },
    ModelAsset {
        url: "https://huggingface.co/danyalmalik/Qwen3-TTS-Tokenizer-12Hz-ONNX-WebGPU/resolve/main/tok_decoder_q4.onnx",
        rel_path: "tok_decoder_q4.onnx",
        approx_bytes: 100_611_208,
        min_valid_bytes: 20_000_000,
    },
];

pub fn qwen3_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("qwen3")
}

pub fn is_qwen3_installed(tts_dir: &Path) -> bool {
    let base = qwen3_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.rel_path);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn delete_qwen3_files(tts_dir: &Path) -> Result<(), String> {
    let dir = qwen3_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات Qwen3-TTS: {e}"))?;
    }
    Ok(())
}

type Qwen3VoiceDef = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    bool,
);

pub fn qwen3_voice_catalog() -> Vec<TtsVoiceEntry> {
    let defs: &[Qwen3VoiceDef] = &[
        (
            "ryan",
            "Ryan — English / Multilingual",
            "Ryan — إنجليزي / متعدد اللغات",
            "en",
            "English + 9 Languages",
            "الإنجليزية + 9 لغات",
            "male",
            true,
        ),
        (
            "aiden",
            "Aiden — English / Multilingual",
            "Aiden — إنجليزي / متعدد اللغات",
            "en",
            "English + 9 Languages",
            "الإنجليزية + 9 لغات",
            "male",
            false,
        ),
        (
            "serena",
            "Serena — Warm Female / Multilingual",
            "Serena — صوت أنثوي دافئ / متعدد اللغات",
            "en",
            "Multilingual (10 Languages)",
            "متعدد اللغات (10 لغات)",
            "female",
            false,
        ),
        (
            "vivian",
            "Vivian — Expressive Female / Multilingual",
            "Vivian — صوت أنثوي معبّر / متعدد اللغات",
            "en",
            "Multilingual (10 Languages)",
            "متعدد اللغات (10 لغات)",
            "female",
            false,
        ),
        (
            "uncle_fu",
            "Uncle Fu — Deep Male Narrator",
            "Uncle Fu — راوٍ ذكوري عميق",
            "zh",
            "Chinese / Multilingual",
            "صيني / متعدد اللغات",
            "male",
            false,
        ),
        (
            "ono_anna",
            "Ono Anna — Japanese / Multilingual",
            "Ono Anna — ياباني / متعدد اللغات",
            "ja",
            "Japanese / Multilingual",
            "ياباني / متعدد اللغات",
            "female",
            false,
        ),
        (
            "sohee",
            "Sohee — Korean / Multilingual",
            "Sohee — كوري / متعدد اللغات",
            "ko",
            "Korean / Multilingual",
            "كوري / متعدد اللغات",
            "female",
            false,
        ),
    ];

    defs.iter()
        .map(
            |(spk, name_en, name_ar, lang, lang_en, lang_ar, gender, recommended)| TtsVoiceEntry {
                id: format!("qwen3_{spk}"),
                engine_id: QWEN3_ENGINE_ID.into(),
                name_en: (*name_en).into(),
                name_ar: (*name_ar).into(),
                language_code: (*lang).into(),
                language_label_en: (*lang_en).into(),
                language_label_ar: (*lang_ar).into(),
                gender: (*gender).into(),
                quality: "studio".into(),
                onnx_filename: (*spk).into(),
                config_filename: "config.json".into(),
                onnx_url: format!("{MODEL_HF_BASE}/text_embed_q4.onnx"),
                config_url: format!("{DECODER_HF_BASE}/tok_decoder_q4.onnx"),
                estimated_mb: 856,
                sample_rate: QWEN3_SAMPLE_RATE,
                recommended: *recommended,
            },
        )
        .collect()
}

// -----------------------------------------------------------------------------
// Asset Downloader (Resumable HTTP Range)
// -----------------------------------------------------------------------------

pub async fn install_qwen3_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<(), String> {
    let base = qwen3_dir(tts_dir);
    std::fs::create_dir_all(base.join("code_predictor"))
        .map_err(|e| format!("تعذر إنشاء مجلد Qwen3 code_predictor: {e}"))?;
    // Remove legacy WebGPU-only talker directory if present to reclaim ~300 MB
    let legacy_talker = base.join("talker");
    if legacy_talker.is_dir() {
        let _ = std::fs::remove_dir_all(&legacy_talker);
    }

    let total_approx: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let _ = on_event.send(TtsDownloadEvent {
        item_id: QWEN3_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: total_approx,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("بدء تحميل محرك Qwen3-TTS 0.6B CPU Q8 (856 MB)...".into()),
    });

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/0.1 (Qwen3-TTS Q4 ONNX)")
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("فشل إنشاء عميل التحميل: {e}"))?;

    let mut completed_bytes: u64 = 0;
    let overall_start = Instant::now();

    for (idx, asset) in CORE_ASSETS.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: QWEN3_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_approx,
                percent: (completed_bytes as f64 / total_approx.max(1) as f64) * 100.0,
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Qwen3-TTS".into()),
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

        let label = format!(
            "Qwen3-TTS ({}/{}) — {}",
            idx + 1,
            CORE_ASSETS.len(),
            asset.rel_path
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
        item_id: QWEN3_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes.max(total_approx),
        total_bytes: completed_bytes.max(total_approx),
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت محرك Qwen3-TTS 0.6B بنجاح!".into()),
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
                item_id: QWEN3_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: base_offset.saturating_add(downloaded),
                total_bytes: grand_total,
                percent: ((base_offset.saturating_add(downloaded) as f64 / grand_total.max(1) as f64)
                    * 100.0)
                    .min(99.5),
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Qwen3-TTS".into()),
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
                item_id: QWEN3_ENGINE_ID.into(),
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
// Pure-Rust Qwen2 Byte-Level BPE Tokenizer (`tokenizer.json`)
// -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(untagged)]
enum MergeEntry {
    Pair(String, String),
    Joined(String),
}

#[derive(Deserialize)]
struct QwenTokenizerModel {
    vocab: HashMap<String, i64>,
    merges: Vec<MergeEntry>,
}

#[derive(Deserialize)]
struct QwenTokenizerFile {
    model: QwenTokenizerModel,
}

pub(crate) struct Qwen2BpeTokenizer {
    vocab: HashMap<String, i64>,
    merge_ranks: HashMap<(String, String), usize>,
    byte_to_char: [char; 256],
}

fn build_gpt2_byte_to_char() -> [char; 256] {
    let mut is_direct = [false; 256];
    for b in b'!'..=b'~' {
        is_direct[b as usize] = true;
    }
    for b in 0xA1u8..=0xACu8 {
        is_direct[b as usize] = true;
    }
    for b in 0xAEu8..=0xFFu8 {
        is_direct[b as usize] = true;
    }
    let mut table = ['\0'; 256];
    let mut extra: u32 = 256;
    for b in 0..=255u8 {
        if is_direct[b as usize] {
            table[b as usize] = char::from_u32(b as u32).unwrap_or('?');
        } else {
            table[b as usize] = char::from_u32(extra).unwrap_or('?');
            extra += 1;
        }
    }
    table
}

impl Qwen2BpeTokenizer {
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("تعذر قراءة tokenizer.json لـ Qwen3-TTS: {e}"))?;
        let parsed: QwenTokenizerFile = serde_json::from_str(&raw)
            .map_err(|e| format!("ملف tokenizer.json لـ Qwen3-TTS غير صالح: {e}"))?;

        let mut merge_ranks = HashMap::with_capacity(parsed.model.merges.len());
        for (rank, entry) in parsed.model.merges.into_iter().enumerate() {
            match entry {
                MergeEntry::Pair(a, b) => {
                    merge_ranks.insert((a, b), rank);
                }
                MergeEntry::Joined(s) => {
                    if let Some((a, b)) = s.split_once(' ') {
                        merge_ranks.insert((a.to_string(), b.to_string()), rank);
                    }
                }
            }
        }

        Ok(Self {
            vocab: parsed.model.vocab,
            merge_ranks,
            byte_to_char: build_gpt2_byte_to_char(),
        })
    }

    /// Match exact GPT-4 / Qwen2 English contractions (`'s`, `'t`, `'re`, `'ve`, `'m`, `'ll`, `'d`),
    /// case-insensitive, returning the consumed char count (2 or 3).
    fn match_contraction(chars: &[char], i: usize) -> Option<usize> {
        if chars.get(i).copied() != Some('\'') {
            return None;
        }
        let c1 = chars.get(i + 1)?.to_ascii_lowercase();
        let c2 = chars.get(i + 2).map(|c| c.to_ascii_lowercase());
        match (c1, c2) {
            ('r', Some('e')) | ('v', Some('e')) | ('l', Some('l')) => Some(3),
            ('s', _) | ('t', _) | ('m', _) | ('d', _) => {
                // Only match 1-letter contraction if not followed by another ASCII letter
                if c2.is_some_and(|ch| ch.is_ascii_alphabetic()) {
                    None
                } else {
                    Some(2)
                }
            }
            _ => None,
        }
    }

    /// Qwen2 / GPT-4 compatible pre-tokenizer: exact contractions, words with optional
    /// leading space, single digits, optional leading-space punctuation runs, and whitespace.
    fn pretokenize(text: &str) -> Vec<String> {
        let mut pieces = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if let Some(len) = Self::match_contraction(&chars, i) {
                let s: String = chars[i..i + len].iter().collect();
                pieces.push(s);
                i += len;
                continue;
            }
            let c = chars[i];
            if c == '\r' || c == '\n' {
                let mut s = String::new();
                while i < chars.len() && (chars[i] == '\r' || chars[i] == '\n') {
                    s.push(chars[i]);
                    i += 1;
                }
                pieces.push(s);
            } else if c == ' ' && i + 1 < chars.len() && chars[i + 1].is_alphabetic() {
                let mut s = String::from(' ');
                i += 1;
                while i < chars.len() && chars[i].is_alphabetic() {
                    s.push(chars[i]);
                    i += 1;
                }
                pieces.push(s);
            } else if c.is_alphabetic() {
                let mut s = String::new();
                while i < chars.len() && chars[i].is_alphabetic() {
                    s.push(chars[i]);
                    i += 1;
                }
                pieces.push(s);
            } else if c.is_numeric() {
                // Qwen2 splits numbers into single digits
                pieces.push(c.to_string());
                i += 1;
            } else if c == ' '
                && i + 1 < chars.len()
                && !chars[i + 1].is_alphanumeric()
                && !chars[i + 1].is_whitespace()
            {
                let mut s = String::from(' ');
                i += 1;
                while i < chars.len()
                    && !chars[i].is_alphanumeric()
                    && !chars[i].is_whitespace()
                {
                    s.push(chars[i]);
                    i += 1;
                }
                pieces.push(s);
            } else if c.is_whitespace() {
                let mut s = String::new();
                while i < chars.len()
                    && chars[i].is_whitespace()
                    && chars[i] != '\n'
                    && chars[i] != '\r'
                {
                    s.push(chars[i]);
                    i += 1;
                }
                pieces.push(s);
            } else {
                let mut s = String::new();
                while i < chars.len()
                    && !chars[i].is_alphanumeric()
                    && !chars[i].is_whitespace()
                {
                    s.push(chars[i]);
                    i += 1;
                }
                if !s.is_empty() {
                    pieces.push(s);
                }
            }
        }
        pieces
    }

    fn bpe_word(&self, raw_piece: &str) -> Vec<i64> {
        let mut symbols: Vec<String> = raw_piece
            .as_bytes()
            .iter()
            .map(|&b| self.byte_to_char[b as usize].to_string())
            .collect();
        if symbols.is_empty() {
            return Vec::new();
        }

        while symbols.len() >= 2 {
            let mut best_rank = usize::MAX;
            let mut best_idx = None;
            for i in 0..symbols.len() - 1 {
                if let Some(&rank) = self
                    .merge_ranks
                    .get(&(symbols[i].clone(), symbols[i + 1].clone()))
                {
                    if rank < best_rank {
                        best_rank = rank;
                        best_idx = Some(i);
                    }
                }
            }
            let Some(idx) = best_idx else {
                break;
            };
            let merged = format!("{}{}", symbols[idx], symbols[idx + 1]);
            symbols[idx] = merged;
            symbols.remove(idx + 1);
        }

        symbols
            .into_iter()
            .filter_map(|sym| self.vocab.get(&sym).copied())
            .collect()
    }

    pub(crate) fn encode(&self, text: &str) -> Vec<i64> {
        let mut out = Vec::new();
        for piece in Self::pretokenize(text) {
            out.extend(self.bpe_word(&piece));
        }
        out
    }
}

// -----------------------------------------------------------------------------
// Config, Sampling & Chunking Helpers
// -----------------------------------------------------------------------------

#[derive(Deserialize)]
struct Qwen3ConfigFile {
    talker_config: Qwen3TalkerConfig,
}

#[derive(Deserialize)]
struct Qwen3TalkerConfig {
    #[serde(default)]
    codec_language_id: HashMap<String, i64>,
    #[serde(default)]
    spk_id: HashMap<String, i64>,
}

fn resolve_qwen3_language(lang_code: &str) -> &'static str {
    match lang_code.trim().to_ascii_lowercase().as_str() {
        "zh" | "chinese" => "chinese",
        "fr" | "french" => "french",
        "de" | "german" => "german",
        "es" | "spanish" => "spanish",
        "it" | "italian" => "italian",
        "pt" | "portuguese" => "portuguese",
        "ja" | "japanese" => "japanese",
        "ko" | "korean" => "korean",
        "ru" | "russian" => "russian",
        _ => "english",
    }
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

fn sample_top_k(logits: &[f32], temperature: f32, top_k: usize, rng: &mut XorShift64) -> usize {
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

    let max_l = pairs
        .iter()
        .map(|(_, v)| *v)
        .fold(f32::NEG_INFINITY, f32::max);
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
    let target = rng.next_f64() * sum;
    let mut acc = 0.0;
    for (idx, p) in &probs {
        acc += *p;
        if acc >= target {
            return *idx;
        }
    }
    probs.last().map(|(idx, _)| *idx).unwrap_or(0)
}

pub(crate) fn split_qwen3_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for para in text.split('\n') {
        let p = para.trim();
        if p.is_empty() {
            continue;
        }
        let mut sent = String::new();
        for ch in p.chars() {
            sent.push(ch);
            if matches!(ch, '.' | '!' | '?' | '…' | '。' | '！' | '？')
                && sent.chars().count() >= 15
            {
                let s = sent.trim().to_string();
                if !current.is_empty() && current.chars().count() + s.chars().count() + 1 > max_chars
                {
                    chunks.push(std::mem::take(&mut current));
                }
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(&s);
                sent.clear();
            }
        }
        let rem = sent.trim();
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
    // Hard-split any unpunctuated oversized chunks on word (or char for CJK) boundaries
    let mut final_chunks = Vec::new();
    for ch in chunks {
        if ch.chars().count() <= max_chars {
            final_chunks.push(ch);
            continue;
        }
        let mut acc = String::new();
        for word in ch.split_whitespace() {
            if word.chars().count() > max_chars {
                if !acc.is_empty() {
                    final_chunks.push(std::mem::take(&mut acc));
                }
                let chars: Vec<char> = word.chars().collect();
                for slice in chars.chunks(max_chars.max(1)) {
                    final_chunks.push(slice.iter().collect());
                }
                continue;
            }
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
    final_chunks
}

fn empty_kv_cache(layers: usize) -> Result<Vec<(String, DynValue)>, String> {
    let mut kv = Vec::with_capacity(layers * 2);
    for l in 0..layers {
        let k = Tensor::from_array(([1usize, NUM_KV_HEADS, 0, HEAD_DIM], Vec::<f32>::new()))
            .map_err(|e| format!("فشل تهيئة KV key #{l}: {e}"))?
            .into_dyn();
        let v = Tensor::from_array(([1usize, NUM_KV_HEADS, 0, HEAD_DIM], Vec::<f32>::new()))
            .map_err(|e| format!("فشل تهيئة KV value #{l}: {e}"))?
            .into_dyn();
        kv.push((format!("past_key_values.{l}.key"), k));
        kv.push((format!("past_key_values.{l}.value"), v));
    }
    Ok(kv)
}

fn add_vecs(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b.iter()).map(|(x, y)| x + y).collect()
}

// -----------------------------------------------------------------------------
// Cached 5-Session ONNX Runtime Engine
// -----------------------------------------------------------------------------

struct LoadedQwen3 {
    base_dir: PathBuf,
    tokenizer: Qwen2BpeTokenizer,
    lang_ids: HashMap<String, i64>,
    spk_ids: HashMap<String, i64>,
    text_embed: Session,
    codec_embed: Session,
    talker: Session,
    talker_in_names: Vec<String>,
    talker_out_names: Vec<String>,
    code_predictor: Session,
    decoder: Session,
}

pub struct Qwen3Engine {
    inner: Mutex<Option<LoadedQwen3>>,
}

impl Default for Qwen3Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Qwen3Engine {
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

    fn lookup_embeds(session: &mut Session, ids: &[i64]) -> Result<Vec<Vec<f32>>, String> {
        let tensor = Tensor::from_array(([1usize, ids.len()], ids.to_vec()))
            .map_err(|e| format!("فشل تجهيز ids للتضمين: {e}"))?;
        let out = session
            .run(ort::inputs!["ids" => tensor])
            .map_err(|e| format!("فشل تشغيل نموذج التضمين: {e}"))?;
        let (_, data) = out["embeds"]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("فشل قراءة مصفوفة التضمين: {e}"))?;
        let width = data.len() / ids.len().max(1);
        Ok((0..ids.len())
            .map(|i| data[i * width..(i + 1) * width].to_vec())
            .collect())
    }

    fn empty_talker_kv(talker_in_names: &[String]) -> Result<Vec<(String, DynValue)>, String> {
        let kv_names = talker_in_names.get(3..).unwrap_or(&[]);
        let mut kv = Vec::with_capacity(kv_names.len());
        for (idx, name) in kv_names.iter().enumerate() {
            let t = Tensor::from_array(([1usize, NUM_KV_HEADS, 0, HEAD_DIM], Vec::<f32>::new()))
                .map_err(|e| format!("فشل تهيئة Talker KV #{idx}: {e}"))?
                .into_dyn();
            kv.push((name.clone(), t));
        }
        Ok(kv)
    }

    /// Run a prefill or decode step on the CPU-native Q8 `talker_q8.onnx`
    /// (`[inputs_embeds, attention_mask, position_ids, ...past_kv]` ->
    ///  `[logits, past_hidden, ...present_kv]`).
    fn run_talker_step(
        session: &mut Session,
        in_names: &[String],
        out_names: &[String],
        rows: &[Vec<f32>],
        pos_start: usize,
        kv: &mut [(String, DynValue)],
    ) -> Result<(Vec<f32>, Vec<f32>), String> {
        if in_names.len() < 3 + kv.len() || out_names.len() < 2 + kv.len() {
            return Err("أبعاد مدخلات أو مخرجات talker_q8.onnx غير متوقعة".into());
        }
        let seq_len = rows.len();
        let total_seq_len = pos_start + seq_len;
        let mut flat = Vec::with_capacity(seq_len * HIDDEN_SIZE);
        for r in rows {
            flat.extend_from_slice(r);
        }
        let embeds_t = Tensor::from_array(([1usize, seq_len, HIDDEN_SIZE], flat))
            .map_err(|e| e.to_string())?
            .into_dyn();
        let mask_t = Tensor::from_array(([1usize, total_seq_len], vec![1i64; total_seq_len]))
            .map_err(|e| e.to_string())?
            .into_dyn();
        let pos_ids: Vec<i64> = (pos_start..total_seq_len).map(|p| p as i64).collect();
        let pos_t = Tensor::from_array(([1usize, seq_len], pos_ids))
            .map_err(|e| e.to_string())?
            .into_dyn();

        let mut inputs: Vec<(String, SessionInputValue<'_>)> = Vec::with_capacity(kv.len() + 3);
        inputs.push((in_names[0].clone(), SessionInputValue::from(embeds_t)));
        inputs.push((in_names[1].clone(), SessionInputValue::from(mask_t)));
        inputs.push((in_names[2].clone(), SessionInputValue::from(pos_t)));
        for (name, val) in kv.iter() {
            inputs.push((name.clone(), SessionInputValue::from(val)));
        }

        let mut out = session
            .run(inputs)
            .map_err(|e| format!("فشل تشغيل Qwen3 talker step: {e}"))?;

        let last_logits = {
            let (shape, data) = out[out_names[0].as_str()]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة logits من Qwen3 talker: {e}"))?;
            let vocab = *shape.last().unwrap_or(&0) as usize;
            let start = data.len().saturating_sub(vocab);
            data[start..].to_vec()
        };
        let last_hidden = {
            let (shape, data) = out[out_names[1].as_str()]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة hidden_states من Qwen3 talker: {e}"))?;
            let width = *shape.last().unwrap_or(&0) as usize;
            let start = data.len().saturating_sub(width);
            data[start..].to_vec()
        };

        for (idx, (_, slot)) in kv.iter_mut().enumerate() {
            let out_name = &out_names[2 + idx];
            let next_val = out
                .remove(out_name.as_str())
                .ok_or_else(|| format!("KV مفقود من Qwen3 talker: {out_name}"))?;
            *slot = next_val;
        }

        Ok((last_logits, last_hidden))
    }

    fn run_decoder_step(
        session: &mut Session,
        layers: usize,
        rows: &[Vec<f32>],
        total_seq_len: usize,
        kv: &mut [(String, DynValue)],
    ) -> Result<(Vec<f32>, Vec<f32>), String> {
        let seq_len = rows.len();
        let mut flat = Vec::with_capacity(seq_len * HIDDEN_SIZE);
        for r in rows {
            flat.extend_from_slice(r);
        }
        let embeds_t = Tensor::from_array(([1usize, seq_len, HIDDEN_SIZE], flat))
            .map_err(|e| e.to_string())?
            .into_dyn();
        let mask_t = Tensor::from_array(([1usize, total_seq_len], vec![1i64; total_seq_len]))
            .map_err(|e| e.to_string())?
            .into_dyn();

        let mut inputs: Vec<(String, SessionInputValue<'_>)> = Vec::with_capacity(kv.len() + 2);
        inputs.push(("inputs_embeds".into(), SessionInputValue::from(embeds_t)));
        inputs.push(("attention_mask".into(), SessionInputValue::from(mask_t)));
        for (name, val) in kv.iter() {
            inputs.push((name.clone(), SessionInputValue::from(val)));
        }

        let mut out = session
            .run(inputs)
            .map_err(|e| format!("فشل تشغيل Qwen3 decoder step: {e}"))?;

        let last_logits = {
            let (shape, data) = out["logits"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة logits: {e}"))?;
            let vocab = *shape.last().unwrap_or(&0) as usize;
            let start = data.len().saturating_sub(vocab);
            data[start..].to_vec()
        };
        let last_hidden = {
            let (shape, data) = out["hidden_states"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة hidden_states: {e}"))?;
            let width = *shape.last().unwrap_or(&0) as usize;
            let start = data.len().saturating_sub(width);
            data[start..].to_vec()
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

        Ok((last_logits, last_hidden))
    }

    fn decode_frames(decoder: &mut Session, frames: &[[i64; NUM_CODE_GROUPS]]) -> Result<Vec<f32>, String> {
        let total_t = frames.len();
        if total_t == 0 {
            return Ok(Vec::new());
        }

        let run_window = |dec: &mut Session, slice: &[[i64; NUM_CODE_GROUPS]]| -> Result<Vec<f32>, String> {
            let t = slice.len();
            let mut codes = vec![0i64; NUM_CODE_GROUPS * t];
            for (fi, frame) in slice.iter().enumerate() {
                for g in 0..NUM_CODE_GROUPS {
                    codes[g * t + fi] = frame[g];
                }
            }
            let tensor = Tensor::from_array(([1usize, NUM_CODE_GROUPS, t], codes))
                .map_err(|e| e.to_string())?;
            let out = dec
                .run(ort::inputs!["codes" => tensor])
                .map_err(|e| format!("فشل فك ترميز Qwen3 tok_decoder: {e}"))?;
            let (_, audio) = out["audio"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("فشل قراءة الصوت من Qwen3 tok_decoder: {e}"))?;
            Ok(audio.iter().map(|&x| x.clamp(-1.0, 1.0)).collect())
        };

        if total_t <= DECODER_CHUNK_FRAMES {
            return run_window(decoder, frames);
        }

        let mut parts: Vec<f32> = Vec::with_capacity(total_t * SAMPLES_PER_FRAME);
        let mut start = 0usize;
        while start < total_t {
            let end = (start + DECODER_CHUNK_FRAMES).min(total_t);
            let ctx = start.min(DECODER_LEFT_CTX);
            let wav = run_window(decoder, &frames[start - ctx..end])?;
            let skip = (ctx * SAMPLES_PER_FRAME).min(wav.len());
            parts.extend_from_slice(&wav[skip..]);
            start = end;
        }
        Ok(parts)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_pcm(
        &self,
        tts_dir: &Path,
        text: &str,
        speaker: &str,
        language: &str,
        speed: f32,
        pitch_semitones: f32,
        temperature: f32,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_qwen3_installed(tts_dir) {
            return Err("محرك Qwen3-TTS غير مثبت بعد — يرجى تحميله أولاً".into());
        }

        let base = qwen3_dir(tts_dir);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "تعذر قفل جلسة Qwen3-TTS".to_string())?;

        let needs_load = guard
            .as_ref()
            .map(|l| l.base_dir != base)
            .unwrap_or(true);
        if needs_load {
            let env = crate::tts_supertonic::ort_environment()?;
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 6))
                .unwrap_or(4);

            let cfg_raw = std::fs::read_to_string(base.join("config.json"))
                .map_err(|e| format!("تعذر قراءة config.json لـ Qwen3-TTS: {e}"))?;
            let cfg: Qwen3ConfigFile = serde_json::from_str(&cfg_raw)
                .map_err(|e| format!("ملف config.json لـ Qwen3-TTS غير صالح: {e}"))?;
            let tokenizer = Qwen2BpeTokenizer::load(&base.join("tokenizer.json"))?;

            let make_session = |rel: &str, t: usize| -> Result<Session, String> {
                Session::builder(env)
                    .map_err(|e| format!("فشل إنشاء جلسة Qwen3 ({rel}): {e}"))?
                    .with_intra_threads(t)
                    .map_err(|e| format!("فشل ضبط خيوط Qwen3 ({rel}): {e}"))?
                    .commit_from_file(base.join(rel))
                    .map_err(|e| format!("فشل تحميل {rel}: {e}"))
            };

            let text_embed = make_session("text_embed_q4.onnx", 2)?;
            let codec_embed = make_session("codec_embed_q4.onnx", 2)?;
            let talker = make_session("talker_q8.onnx", threads)?;
            let talker_in_names: Vec<String> = talker
                .inputs()
                .iter()
                .map(|i| i.name().to_string())
                .collect();
            let talker_out_names: Vec<String> = talker
                .outputs()
                .iter()
                .map(|o| o.name().to_string())
                .collect();
            let code_predictor = make_session("code_predictor/model.onnx", threads.min(4))?;
            let decoder = make_session("tok_decoder_q4.onnx", threads)?;

            let lang_ids = cfg
                .talker_config
                .codec_language_id
                .into_iter()
                .map(|(k, v)| (k.to_lowercase(), v))
                .collect();
            let spk_ids = cfg
                .talker_config
                .spk_id
                .into_iter()
                .map(|(k, v)| (k.to_lowercase(), v))
                .collect();

            *guard = Some(LoadedQwen3 {
                base_dir: base,
                tokenizer,
                lang_ids,
                spk_ids,
                text_embed,
                codec_embed,
                talker,
                talker_in_names,
                talker_out_names,
                code_predictor,
                decoder,
            });
        }

        let loaded = guard.as_mut().ok_or("جلسة Qwen3-TTS غير جاهزة")?;

        let lang_name = resolve_qwen3_language(language);
        let lang_id = loaded
            .lang_ids
            .get(lang_name)
            .copied()
            .or_else(|| loaded.lang_ids.get("english").copied())
            .unwrap_or(2050);
        let spk_key = speaker.trim().to_ascii_lowercase();
        let spk_id = loaded
            .spk_ids
            .get(&spk_key)
            .copied()
            .or_else(|| loaded.spk_ids.get("ryan").copied());

        let special_text = Self::lookup_embeds(
            &mut loaded.text_embed,
            &[TTS_BOS_ID, TTS_EOS_ID, TTS_PAD_ID],
        )?;
        let bos_e = &special_text[0];
        let eos_e = &special_text[1];
        let pad_e = &special_text[2];

        let role_embeds = Self::lookup_embeds(
            &mut loaded.text_embed,
            &[IM_START_ID, ASSISTANT_ID, NEWLINE_ID],
        )?;

        let mut codec_prefix_ids = vec![CODEC_THINK_ID, CODEC_THINK_BOS_ID, lang_id, CODEC_THINK_EOS_ID];
        if let Some(sid) = spk_id {
            codec_prefix_ids.push(sid);
        }
        codec_prefix_ids.push(CODEC_PAD_ID);
        codec_prefix_ids.push(CODEC_BOS_ID);
        let codec_prefix = Self::lookup_embeds(&mut loaded.codec_embed, &codec_prefix_ids)?;
        let codec_pad_e = &codec_prefix[codec_prefix.len() - 2];
        let codec_bos_e = &codec_prefix[codec_prefix.len() - 1];

        let safe_temp = if temperature.is_finite() {
            temperature.clamp(0.2, 1.2)
        } else {
            0.85
        };
        let silence_samples = ((if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 1.5)
        } else {
            0.25
        }) * QWEN3_SAMPLE_RATE as f32) as usize;

        let clean_text = strip_known_emotion_tags(text);
        let chunks = split_qwen3_chunks(&clean_text, 180);
        if chunks.is_empty() {
            return Err("النص فارغ بعد المعالجة".into());
        }

        let mut rng = XorShift64::new(0x5157_454E_3354_5453);
        let mut all_audio: Vec<f32> = Vec::new();

        for (chunk_idx, chunk) in chunks.iter().enumerate() {
            let body_ids = loaded.tokenizer.encode(chunk);
            if body_ids.is_empty() {
                continue;
            }
            let body_embeds = Self::lookup_embeds(&mut loaded.text_embed, &body_ids)?;

            // Assemble Qwen3-TTS prefill embedding sequence
            let mut rows: Vec<Vec<f32>> =
                Vec::with_capacity(role_embeds.len() + codec_prefix.len() + body_embeds.len() + 2);
            rows.extend(role_embeds.iter().cloned());
            for (i, c) in codec_prefix[..codec_prefix.len() - 1].iter().enumerate() {
                let txt = if i < codec_prefix.len() - 2 {
                    pad_e
                } else {
                    bos_e
                };
                rows.push(add_vecs(txt, c));
            }
            for t_e in &body_embeds {
                rows.push(add_vecs(t_e, codec_pad_e));
            }
            rows.push(add_vecs(eos_e, codec_pad_e));
            rows.push(add_vecs(pad_e, codec_bos_e));

            let mut talker_kv = Self::empty_talker_kv(&loaded.talker_in_names)?;
            let (mut logits, mut hidden) = Self::run_talker_step(
                &mut loaded.talker,
                &loaded.talker_in_names,
                &loaded.talker_out_names,
                &rows,
                0,
                &mut talker_kv,
            )?;

            let max_frames = MAX_FRAMES_PER_CHUNK.min(25 + 9 * body_ids.len());
            let mut seen_c0: HashSet<usize> = HashSet::new();
            let mut frames: Vec<[i64; NUM_CODE_GROUPS]> = Vec::with_capacity(max_frames.min(256));

            for (cur_pos, step) in (rows.len()..).zip(0..max_frames) {
                for &prev in &seen_c0 {
                    if prev < logits.len() {
                        logits[prev] = if logits[prev] < 0.0 {
                            logits[prev] * 1.05
                        } else {
                            logits[prev] / 1.05
                        };
                    }
                }
                for t in (TALKER_VOCAB - 1024)..TALKER_VOCAB.min(logits.len()) {
                    if t != CODEC_EOS_ID as usize {
                        logits[t] = f32::NEG_INFINITY;
                    }
                }
                if step < 2 && (CODEC_EOS_ID as usize) < logits.len() {
                    logits[CODEC_EOS_ID as usize] = f32::NEG_INFINITY;
                }

                let c0 = sample_top_k(&logits, safe_temp, 50, &mut rng);
                if c0 == CODEC_EOS_ID as usize {
                    break;
                }
                seen_c0.insert(c0);

                let mut frame = [0i64; NUM_CODE_GROUPS];
                frame[0] = c0 as i64;

                // Predict remaining 15 codebooks with fresh 5-layer KV cache
                let mut cp_kv = empty_kv_cache(CP_LAYERS)?;
                let c0_embed = Self::lookup_embeds(&mut loaded.codec_embed, &[c0 as i64])?;
                let mut cp_rows = vec![hidden.clone(), c0_embed[0].clone()];
                let mut cp_total_seq = 2usize;

                for j in 0..(NUM_CODE_GROUPS - 1) {
                    let (cp_logits, _) = Self::run_decoder_step(
                        &mut loaded.code_predictor,
                        CP_LAYERS,
                        &cp_rows,
                        cp_total_seq,
                        &mut cp_kv,
                    )?;
                    let slice_start = j * CP_VOCAB;
                    let slice_end = (slice_start + CP_VOCAB).min(cp_logits.len());
                    let cj = sample_top_k(&cp_logits[slice_start..slice_end], safe_temp, 50, &mut rng);
                    frame[j + 1] = cj as i64;
                    if j < NUM_CODE_GROUPS - 2 {
                        let stacked_id = (TALKER_VOCAB + j * CP_VOCAB + cj) as i64;
                        cp_rows = Self::lookup_embeds(&mut loaded.codec_embed, &[stacked_id])?;
                        cp_total_seq += 1;
                    }
                }

                frames.push(frame);
                if step + 1 >= max_frames {
                    break;
                }

                // Sum all 16 codebook embeddings + tts_pad for the next talker step
                let mut stacked_ids = [0i64; NUM_CODE_GROUPS];
                stacked_ids[0] = frame[0];
                for g in 1..NUM_CODE_GROUPS {
                    stacked_ids[g] = (TALKER_VOCAB + (g - 1) * CP_VOCAB) as i64 + frame[g];
                }
                let frame_embeds = Self::lookup_embeds(&mut loaded.codec_embed, &stacked_ids)?;
                let mut next_row = pad_e.clone();
                for emb in &frame_embeds {
                    for (dst, &src) in next_row.iter_mut().zip(emb.iter()) {
                        *dst += src;
                    }
                }

                let (next_logits, next_hidden) = Self::run_talker_step(
                    &mut loaded.talker,
                    &loaded.talker_in_names,
                    &loaded.talker_out_names,
                    &[next_row],
                    cur_pos,
                    &mut talker_kv,
                )?;
                logits = next_logits;
                hidden = next_hidden;
            }

            if frames.is_empty() {
                continue;
            }
            let wav = Self::decode_frames(&mut loaded.decoder, &frames)?;
            if chunk_idx > 0 && !all_audio.is_empty() && silence_samples > 0 {
                all_audio.resize(all_audio.len() + silence_samples, 0.0);
            }
            all_audio.extend_from_slice(&wav);
        }

        if all_audio.is_empty() {
            return Err("أنتج Qwen3-TTS ملفاً صوتياً فارغاً".into());
        }

        all_audio =
            apply_speed_and_pitch_wsola(&all_audio, QWEN3_SAMPLE_RATE, speed, pitch_semitones);

        Ok((all_audio, QWEN3_SAMPLE_RATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpt2_byte_to_char_is_bijective_and_maps_space_to_g_dot() {
        let tbl = build_gpt2_byte_to_char();
        assert_eq!(tbl[b' ' as usize], 'Ġ');
        assert_eq!(tbl[b'A' as usize], 'A');
        let uniq: HashSet<char> = tbl.iter().copied().collect();
        assert_eq!(uniq.len(), 256);
    }

    #[test]
    fn qwen2_bpe_merges_and_pretokenizes() {
        let mut vocab = HashMap::new();
        vocab.insert("H".into(), 1);
        vocab.insert("i".into(), 2);
        vocab.insert("Hi".into(), 3);
        vocab.insert("!".into(), 4);
        let mut merge_ranks = HashMap::new();
        merge_ranks.insert(("H".into(), "i".into()), 0);

        let tok = Qwen2BpeTokenizer {
            vocab,
            merge_ranks,
            byte_to_char: build_gpt2_byte_to_char(),
        };
        assert_eq!(tok.encode("Hi!"), vec![3, 4]);
    }

    #[test]
    fn qwen2_pretokenizer_handles_contractions_and_quotes_cleanly() {
        assert_eq!(
            Qwen2BpeTokenizer::pretokenize("don't say 'hello'!"),
            vec!["don", "'t", " say", " '", "hello", "'!"]
        );
        assert_eq!(
            Qwen2BpeTokenizer::pretokenize("I've 2026"),
            vec!["I", "'ve", " ", "2", "0", "2", "6"]
        );
    }

    #[test]
    fn split_qwen3_chunks_splits_unpunctuated_long_paragraphs() {
        let long_text = "word ".repeat(100);
        let chunks = split_qwen3_chunks(&long_text, 60);
        assert!(chunks.len() >= 8);
        assert!(chunks.iter().all(|c| c.chars().count() <= 60));
    }
}
