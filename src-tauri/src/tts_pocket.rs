//! Pure-Rust offline Kyutai Pocket TTS ONNX engine
//! (`KevinAHM/pocket-tts-onnx`, `english_2026-04` INT8 bundle).
//!
//! - 100M parameter Continuous-Latent Flow-Matching LM + Mimi audio codec (~147 MB INT8 ONNX)
//! - Fast CPU zero-shot voice cloning from any reference audio (`.wav`, `.mp3`, `.m4a`, `.mp4`, etc.)
//! - 24 kHz studio speech with pure-Rust SentencePiece Unigram tokenizer & `.npy` loader
//! - Zero-copy `DynValue` state propagation across both `flow_lm_main` and `mimi_decoder`.

use crate::media::decode_to_native_pcm;
use crate::tts::{
    apply_speed_and_pitch_wsola, resample_cubic, strip_known_emotion_tags, TtsDownloadEvent,
    TtsVoiceEntry,
};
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

pub const POCKET_ENGINE_ID: &str = "pocket";
pub const POCKET_DEFAULT_VOICE_ID: &str = "pocket_default";
pub const POCKET_SAMPLE_RATE: u32 = 24_000;
pub const POCKET_AVAILABLE_LANGS: &[&str] = &["en"];

const HF_BASE: &str = "https://huggingface.co/KevinAHM/pocket-tts-onnx/resolve/main";
const BUNDLE_SUBPATH: &str = "onnx/english_2026-04";
const MAX_REF_AUDIO_SECS: f32 = 15.0;
const TOKENS_PER_SECOND_ESTIMATE: f64 = 3.0;
const GEN_SECONDS_PADDING: f64 = 2.0;

struct ModelAsset {
    remote_path: &'static str,
    local_name: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        remote_path: "onnx/english_2026-04/bundle.json",
        local_name: "bundle.json",
        approx_bytes: 24_381,
        min_valid_bytes: 512,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/bos_before_voice.npy",
        local_name: "bos_before_voice.npy",
        approx_bytes: 4_224,
        min_valid_bytes: 1_024,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/tokenizer.model",
        local_name: "tokenizer.model",
        approx_bytes: 59_339,
        min_valid_bytes: 4_096,
    },
    ModelAsset {
        remote_path: "reference_sample.wav",
        local_name: "reference_sample.wav",
        approx_bytes: 286_060,
        min_valid_bytes: 1_024,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/text_conditioner.onnx",
        local_name: "text_conditioner.onnx",
        approx_bytes: 16_388_344,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/mimi_encoder_int8.onnx",
        local_name: "mimi_encoder_int8.onnx",
        approx_bytes: 20_779_616,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/flow_lm_main_int8.onnx",
        local_name: "flow_lm_main_int8.onnx",
        approx_bytes: 76_341_079,
        min_valid_bytes: 5_000_000,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/flow_lm_flow_int8.onnx",
        local_name: "flow_lm_flow_int8.onnx",
        approx_bytes: 9_962_530,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        remote_path: "onnx/english_2026-04/mimi_decoder_int8.onnx",
        local_name: "mimi_decoder_int8.onnx",
        approx_bytes: 22_684_077,
        min_valid_bytes: 1_000_000,
    },
];

pub fn pocket_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("pocket")
}

pub fn is_pocket_installed(tts_dir: &Path) -> bool {
    let base = pocket_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.local_name);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn delete_pocket_files(tts_dir: &Path) -> Result<(), String> {
    let dir = pocket_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات Kyutai Pocket TTS: {e}"))?;
    }
    Ok(())
}

pub fn pocket_voice_catalog() -> Vec<TtsVoiceEntry> {
    vec![TtsVoiceEntry {
        id: POCKET_DEFAULT_VOICE_ID.into(),
        engine_id: POCKET_ENGINE_ID.into(),
        name_en: "Zero-Shot Voice (Default / Reference Clone)".into(),
        name_ar: "استنساخ صوتي (افتراضي أو من عينة صوتية)".into(),
        language_code: "en".into(),
        language_label_en: "English (CPU Voice Cloning)".into(),
        language_label_ar: "الإنجليزية (استنساخ صوتي خفيف)".into(),
        gender: "female".into(),
        quality: "studio".into(),
        onnx_filename: "reference_sample.wav".into(),
        config_filename: "bundle.json".into(),
        onnx_url: format!("{HF_BASE}/reference_sample.wav"),
        config_url: format!("{HF_BASE}/{BUNDLE_SUBPATH}/bundle.json"),
        estimated_mb: 147,
        sample_rate: POCKET_SAMPLE_RATE,
        recommended: true,
    }]
}

// -----------------------------------------------------------------------------
// Asset Downloader (Resumable HTTP Range)
// -----------------------------------------------------------------------------

pub async fn install_pocket_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<(), String> {
    let base = pocket_dir(tts_dir);
    std::fs::create_dir_all(&base)
        .map_err(|e| format!("تعذر إنشاء مجلد Kyutai Pocket TTS: {e}"))?;

    let total_approx: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let _ = on_event.send(TtsDownloadEvent {
        item_id: POCKET_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: total_approx,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("بدء تحميل محرك Kyutai Pocket TTS (147 MB)...".into()),
    });

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/0.1 (Kyutai Pocket TTS ONNX)")
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("فشل إنشاء عميل التحميل: {e}"))?;

    let mut completed_bytes: u64 = 0;
    let overall_start = Instant::now();

    for (idx, asset) in CORE_ASSETS.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: POCKET_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_approx,
                percent: (completed_bytes as f64 / total_approx.max(1) as f64) * 100.0,
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Kyutai Pocket TTS".into()),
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

        let url = format!("{HF_BASE}/{}", asset.remote_path);
        let label = format!(
            "Pocket TTS ({}/{}) — {}",
            idx + 1,
            CORE_ASSETS.len(),
            asset.local_name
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
        item_id: POCKET_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: completed_bytes.max(total_approx),
        total_bytes: completed_bytes.max(total_approx),
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت محرك Kyutai Pocket TTS بنجاح!".into()),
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
                item_id: POCKET_ENGINE_ID.into(),
                phase: "cancelled".into(),
                downloaded_bytes: base_offset.saturating_add(downloaded),
                total_bytes: grand_total,
                percent: ((base_offset.saturating_add(downloaded) as f64 / grand_total.max(1) as f64)
                    * 100.0)
                    .min(99.5),
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء تحميل Kyutai Pocket TTS".into()),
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
                item_id: POCKET_ENGINE_ID.into(),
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
// Bundle Metadata & Minimal `.npy` Reader
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct StateEntry {
    dtype: String,
    fill: String,
    input_name: String,
    output_name: String,
    shape: Vec<usize>,
}

#[derive(Debug, Clone, Deserialize)]
struct PocketBundle {
    conditioning_dim: usize,
    latent_dim: usize,
    frame_rate: f64,
    sample_rate: u32,
    #[serde(default = "default_max_tokens")]
    max_token_per_chunk: usize,
    #[serde(default)]
    insert_bos_before_voice: bool,
    #[serde(default)]
    pad_with_spaces_for_short_inputs: bool,
    #[serde(default)]
    remove_semicolons: bool,
    #[serde(default)]
    model_recommended_frames_after_eos: Option<usize>,
    flow_lm_state_manifest: Vec<StateEntry>,
    mimi_state_manifest: Vec<StateEntry>,
}

fn default_max_tokens() -> usize {
    50
}

fn load_npy_f32(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("تعذر قراءة ملف npy: {e}"))?;
    if bytes.len() < 12 || &bytes[0..6] != b"\x93NUMPY" {
        return Err("ترويسة ملف .npy غير صالحة".into());
    }
    let major = bytes[6];
    let (hdr_len, data_offset) = if major == 1 {
        let hl = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
        (hl, 10 + hl)
    } else {
        if bytes.len() < 14 {
            return Err("ملف .npy مبتور".into());
        }
        let hl = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        (hl, 12 + hl)
    };
    let _ = hdr_len;
    if data_offset > bytes.len() {
        return Err("حجم بيانات .npy غير متسق".into());
    }
    let raw = &bytes[data_offset..];
    let mut out = Vec::with_capacity(raw.len() / 4);
    for &ch in raw.as_chunks::<4>().0 {
        out.push(f32::from_le_bytes(ch));
    }
    Ok(out)
}

// -----------------------------------------------------------------------------
// Pure-Rust SentencePiece Unigram Tokenizer (Protobuf Parser + Viterbi DP)
// -----------------------------------------------------------------------------

struct SentencePieceUnigram {
    /// Normal vocab pieces -> (token_id, log_prob_score)
    pieces: HashMap<String, (i64, f32)>,
    /// Byte fallback table `<0x00>`..`<0xFF>` -> token_id
    byte_tokens: [Option<i64>; 256],
    max_piece_bytes: usize,
    unk_id: i64,
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;
    while *pos < buf.len() {
        let b = buf[*pos];
        *pos += 1;
        result |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift >= 64 {
            return Err("varint overflow in tokenizer.model".into());
        }
    }
    Err("unexpected EOF reading varint in tokenizer.model".into())
}

fn skip_proto_field(buf: &[u8], pos: &mut usize, wire_type: u64) -> Result<(), String> {
    match wire_type {
        0 => {
            let _ = read_varint(buf, pos)?;
            Ok(())
        }
        1 => {
            *pos = (*pos + 8).min(buf.len());
            Ok(())
        }
        2 => {
            let len = read_varint(buf, pos)? as usize;
            *pos = (*pos + len).min(buf.len());
            Ok(())
        }
        5 => {
            *pos = (*pos + 4).min(buf.len());
            Ok(())
        }
        _ => Err(format!("unsupported protobuf wire type {wire_type}")),
    }
}

impl SentencePieceUnigram {
    fn from_model_bytes(data: &[u8]) -> Result<Self, String> {
        let mut pieces: HashMap<String, (i64, f32)> = HashMap::with_capacity(4096);
        let mut byte_tokens = [None; 256];
        let mut max_piece_bytes = 1usize;
        let mut unk_id: i64 = 0;

        let mut pos = 0usize;
        let mut piece_idx: i64 = 0;

        while pos < data.len() {
            let tag = read_varint(data, &mut pos)?;
            let field = tag >> 3;
            let wt = tag & 7;
            if field == 1 && wt == 2 {
                let len = read_varint(data, &mut pos)? as usize;
                let end = (pos + len).min(data.len());
                let sub = &data[pos..end];
                pos = end;

                let mut spos = 0usize;
                let mut text = String::new();
                let mut score: f32 = 0.0;
                let mut ptype: u64 = 1; // NORMAL = 1, UNKNOWN = 2, CONTROL = 3, BYTE = 6

                while spos < sub.len() {
                    let ptag = read_varint(sub, &mut spos)?;
                    let pf = ptag >> 3;
                    let pwt = ptag & 7;
                    match (pf, pwt) {
                        (1, 2) => {
                            let plen = read_varint(sub, &mut spos)? as usize;
                            let pend = (spos + plen).min(sub.len());
                            text = String::from_utf8_lossy(&sub[spos..pend]).into_owned();
                            spos = pend;
                        }
                        (2, 5) => {
                            if spos + 4 <= sub.len() {
                                score = f32::from_le_bytes([
                                    sub[spos],
                                    sub[spos + 1],
                                    sub[spos + 2],
                                    sub[spos + 3],
                                ]);
                                spos += 4;
                            }
                        }
                        (3, 0) => {
                            ptype = read_varint(sub, &mut spos)?;
                        }
                        _ => skip_proto_field(sub, &mut spos, pwt)?,
                    }
                }

                if ptype == 1 && !text.is_empty() {
                    max_piece_bytes = max_piece_bytes.max(text.len());
                    pieces.insert(text, (piece_idx, score));
                } else if ptype == 6 && text.starts_with("<0x") && text.ends_with('>') {
                    if let Ok(b) = u8::from_str_radix(&text[3..text.len() - 1], 16) {
                        byte_tokens[b as usize] = Some(piece_idx);
                    }
                } else if ptype == 2 {
                    unk_id = piece_idx;
                }
                piece_idx += 1;
            } else {
                skip_proto_field(data, &mut pos, wt)?;
            }
        }

        if pieces.is_empty() {
            return Err("ملف tokenizer.model لـ Pocket TTS فارغ أو غير صالح".into());
        }

        Ok(Self {
            pieces,
            byte_tokens,
            max_piece_bytes,
            unk_id,
        })
    }

    fn load(path: &Path) -> Result<Self, String> {
        let data = std::fs::read(path)
            .map_err(|e| format!("تعذر قراءة tokenizer.model لـ Pocket TTS: {e}"))?;
        Self::from_model_bytes(&data)
    }

    fn normalize_for_sp(text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 8);
        let mut prev_space = false;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return out;
        }
        out.push('▁');
        for ch in trimmed.chars() {
            if ch.is_whitespace() {
                if !prev_space {
                    out.push('▁');
                    prev_space = true;
                }
            } else {
                out.push(ch);
                prev_space = false;
            }
        }
        out
    }

    fn encode(&self, text: &str) -> Vec<i64> {
        let norm = Self::normalize_for_sp(text);
        let n = norm.len();
        if n == 0 {
            return Vec::new();
        }

        // Collect valid UTF-8 byte boundary offsets
        let mut boundaries: Vec<usize> = norm.char_indices().map(|(idx, _)| idx).collect();
        boundaries.push(n);

        let mut best_score = vec![f64::NEG_INFINITY; n + 1];
        // backptr[end_byte] = (start_byte, Option<token_id>); None means byte-fallback the single char
        let mut backptr: Vec<(usize, Option<i64>)> = vec![(0, None); n + 1];
        best_score[0] = 0.0;

        for bi in 0..boundaries.len() - 1 {
            let start = boundaries[bi];
            if !best_score[start].is_finite() {
                continue;
            }
            let base = best_score[start];

            // Try matching normal pieces starting at `start`
            for &end in &boundaries[bi + 1..] {
                let slice_len = end - start;
                if slice_len > self.max_piece_bytes {
                    break;
                }
                if let Some(&(tid, score)) = self.pieces.get(&norm[start..end]) {
                    let cand = base + score as f64;
                    if cand > best_score[end] {
                        best_score[end] = cand;
                        backptr[end] = (start, Some(tid));
                    }
                }
            }

            // Always allow single-char byte fallback (penalized so real pieces win)
            let next = boundaries[bi + 1];
            let fallback_score = base - 100.0 * (next - start) as f64;
            if fallback_score > best_score[next] {
                best_score[next] = fallback_score;
                backptr[next] = (start, None);
            }
        }

        let mut rev_tokens: Vec<i64> = Vec::new();
        let mut cur = n;
        while cur > 0 {
            let (prev, opt_id) = backptr[cur];
            match opt_id {
                Some(tid) => rev_tokens.push(tid),
                None => {
                    // Emit byte fallback tokens in reverse so final reverse restores order
                    let slice = &norm.as_bytes()[prev..cur];
                    for &b in slice.iter().rev() {
                        rev_tokens.push(self.byte_tokens[b as usize].unwrap_or(self.unk_id));
                    }
                }
            }
            cur = prev;
        }
        rev_tokens.reverse();
        rev_tokens
    }
}

// -----------------------------------------------------------------------------
// Deterministic Box-Muller Gaussian PRNG (No external rand crate needed)
// -----------------------------------------------------------------------------

struct BoxMullerRng {
    state: u64,
    spare: Option<f32>,
}

impl BoxMullerRng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.max(0x9E37_79B9_7F4A_7C15),
            spare: None,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_uniform_open(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        ((bits as f64) + 0.5) / ((1u64 << 53) as f64)
    }

    fn next_normal(&mut self, std_dev: f32) -> f32 {
        if let Some(s) = self.spare.take() {
            return s * std_dev;
        }
        let u1 = self.next_uniform_open().max(1e-12);
        let u2 = self.next_uniform_open();
        let mag = (-2.0 * u1.ln()).sqrt();
        let angle = 2.0 * std::f64::consts::PI * u2;
        let z0 = (mag * angle.cos()) as f32;
        let z1 = (mag * angle.sin()) as f32;
        self.spare = Some(z1);
        z0 * std_dev
    }
}

// -----------------------------------------------------------------------------
// Text Prompt Normalization & Chunking
// -----------------------------------------------------------------------------

fn prepare_text_prompt(text: &str, bundle: &PocketBundle) -> (String, usize) {
    let mut s = text.trim().replace(['\n', '\r'], " ");
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    if bundle.remove_semicolons {
        s = s.replace(';', ",");
    }
    let word_count = s.split_whitespace().count();
    let frames_after_eos_guess = if word_count <= 4 { 3 } else { 1 };

    let mut chars = s.chars();
    if let Some(first) = chars.next() {
        if first.is_lowercase() {
            s = format!("{}{}", first.to_uppercase(), chars.as_str());
        }
    }
    if s.chars().last().is_some_and(|c| c.is_alphanumeric()) {
        s.push('.');
    }
    if bundle.pad_with_spaces_for_short_inputs && word_count < 5 {
        s = format!("        {s}");
    }
    (s, frames_after_eos_guess)
}

fn split_pocket_chunks(text: &str, tok: &SentencePieceUnigram, max_tokens: usize) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?' | '…' | '\n') {
            let trimmed = cur.trim();
            if !trimmed.is_empty() {
                sentences.push(trimmed.to_string());
            }
            cur.clear();
        }
    }
    let rem = cur.trim();
    if !rem.is_empty() {
        sentences.push(rem.to_string());
    }

    // Refine any single sentence exceeding max_tokens on commas/clauses/words
    let mut refined = Vec::new();
    for sent in sentences {
        if tok.encode(&sent).len() <= max_tokens {
            refined.push(sent);
            continue;
        }
        let mut acc = String::new();
        for word in sent.split_whitespace() {
            let cand = if acc.is_empty() {
                word.to_string()
            } else {
                format!("{acc} {word}")
            };
            if !acc.is_empty() && tok.encode(&cand).len() > max_tokens {
                refined.push(std::mem::take(&mut acc));
                acc.push_str(word);
            } else {
                acc = cand;
            }
        }
        if !acc.is_empty() {
            refined.push(acc);
        }
    }

    // Pack consecutive short sentences up to max_tokens
    let mut chunks = Vec::new();
    let mut current = String::new();
    for seg in refined {
        if current.is_empty() {
            current = seg;
        } else {
            let cand = format!("{current} {seg}");
            if tok.encode(&cand).len() <= max_tokens {
                current = cand;
            } else {
                chunks.push(std::mem::take(&mut current));
                current = seg;
            }
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

// -----------------------------------------------------------------------------
// Zero-Copy ONNX State Helpers
// -----------------------------------------------------------------------------

fn init_state_tensors(manifest: &[StateEntry]) -> Result<Vec<(String, DynValue)>, String> {
    let mut out = Vec::with_capacity(manifest.len());
    for entry in manifest {
        let numel: usize = entry.shape.iter().product();
        let val: DynValue = match entry.dtype.as_str() {
            "float32" => {
                let fill_val = match entry.fill.as_str() {
                    "nan" => f32::NAN,
                    "ones" => 1.0,
                    _ => 0.0,
                };
                Tensor::from_array((entry.shape.clone(), vec![fill_val; numel]))
                    .map_err(|e| format!("فشل تهيئة حالة Pocket f32 ({}): {e}", entry.input_name))?
                    .into_dyn()
            }
            "int64" => {
                let fill_val = if entry.fill == "ones" { 1i64 } else { 0i64 };
                Tensor::from_array((entry.shape.clone(), vec![fill_val; numel]))
                    .map_err(|e| format!("فشل تهيئة حالة Pocket i64 ({}): {e}", entry.input_name))?
                    .into_dyn()
            }
            "bool" => {
                let fill_val = entry.fill == "ones";
                Tensor::from_array((entry.shape.clone(), vec![fill_val; numel]))
                    .map_err(|e| format!("فشل تهيئة حالة Pocket bool ({}): {e}", entry.input_name))?
                    .into_dyn()
            }
            other => {
                return Err(format!("نوع حالة غير مدعوم في Pocket TTS: {other}"));
            }
        };
        out.push((entry.input_name.clone(), val));
    }
    Ok(out)
}

fn load_reference_audio_24k(path: &Path) -> Result<Vec<f32>, String> {
    let decoded = decode_to_native_pcm(path)?;
    if decoded.samples.is_empty() {
        return Err("ملف الصوت المرجعي فارغ".into());
    }
    let ch = decoded.channels.max(1) as usize;
    let frames = decoded.samples.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    if ch == 1 {
        mono.extend_from_slice(&decoded.samples);
    } else {
        let inv = 1.0 / ch as f32;
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..ch {
                sum += decoded.samples[f * ch + c];
            }
            mono.push(sum * inv);
        }
    }
    let mut pcm = if decoded.sample_rate != POCKET_SAMPLE_RATE {
        let ratio = decoded.sample_rate as f64 / POCKET_SAMPLE_RATE as f64;
        resample_cubic(&mono, 1, ratio)
    } else {
        mono
    };
    let max_samples = (MAX_REF_AUDIO_SECS * POCKET_SAMPLE_RATE as f32) as usize;
    if pcm.len() > max_samples {
        pcm.truncate(max_samples);
    }
    // Pad very short clips (< 0.5s) to avoid Mimi encoder edge errors.
    let min_samples = (POCKET_SAMPLE_RATE / 2) as usize;
    if pcm.len() < min_samples {
        pcm.resize(min_samples, 0.0);
    }
    Ok(pcm)
}

// -----------------------------------------------------------------------------
// Cached 5-Session ONNX Engine
// -----------------------------------------------------------------------------

struct LoadedPocket {
    base_dir: PathBuf,
    bundle: PocketBundle,
    tokenizer: SentencePieceUnigram,
    bos_before_voice: Vec<f32>,
    mimi_encoder: Session,
    text_conditioner: Session,
    flow_lm_main: Session,
    flow_lm_flow: Session,
    mimi_decoder: Session,
}

pub struct PocketEngine {
    inner: Mutex<Option<LoadedPocket>>,
}

impl Default for PocketEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PocketEngine {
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
        reference_audio_path: Option<&str>,
        speed: f32,
        pitch_semitones: f32,
        temperature: f32,
        lsd_steps: usize,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_pocket_installed(tts_dir) {
            return Err("محرك Kyutai Pocket TTS غير مثبت بعد — يرجى تحميله أولاً".into());
        }

        let base = pocket_dir(tts_dir);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "تعذر قفل جلسة Kyutai Pocket TTS".to_string())?;

        let needs_load = guard
            .as_ref()
            .map(|l| l.base_dir != base)
            .unwrap_or(true);
        if needs_load {
            let env = crate::tts_supertonic::ort_environment()?;
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 6))
                .unwrap_or(4);

            let bundle_raw = std::fs::read_to_string(base.join("bundle.json"))
                .map_err(|e| format!("تعذر قراءة bundle.json لـ Pocket TTS: {e}"))?;
            let bundle: PocketBundle = serde_json::from_str(&bundle_raw)
                .map_err(|e| format!("ملف bundle.json لـ Pocket TTS غير صالح: {e}"))?;
            let tokenizer = SentencePieceUnigram::load(&base.join("tokenizer.model"))?;
            let bos_before_voice = load_npy_f32(&base.join("bos_before_voice.npy"))?;

            let make_session = |filename: &str| -> Result<Session, String> {
                Session::builder(env)
                    .map_err(|e| format!("فشل إنشاء جلسة Pocket ({filename}): {e}"))?
                    .with_intra_threads(threads)
                    .map_err(|e| format!("فشل ضبط خيوط Pocket ({filename}): {e}"))?
                    .commit_from_file(base.join(filename))
                    .map_err(|e| format!("فشل تحميل {filename}: {e}"))
            };

            let mimi_encoder = make_session("mimi_encoder_int8.onnx")?;
            let text_conditioner = make_session("text_conditioner.onnx")?;
            let flow_lm_main = make_session("flow_lm_main_int8.onnx")?;
            let flow_lm_flow = make_session("flow_lm_flow_int8.onnx")?;
            let mimi_decoder = make_session("mimi_decoder_int8.onnx")?;

            *guard = Some(LoadedPocket {
                base_dir: base.clone(),
                bundle,
                tokenizer,
                bos_before_voice,
                mimi_encoder,
                text_conditioner,
                flow_lm_main,
                flow_lm_flow,
                mimi_decoder,
            });
        }

        let loaded = guard.as_mut().ok_or("جلسة Pocket TTS غير جاهزة")?;

        // 1. Load & encode reference voice audio once (reused across chunks)
        let ref_path = match reference_audio_path.map(str::trim).filter(|s| !s.is_empty()) {
            Some(p) => {
                let candidate = PathBuf::from(p);
                if !candidate.is_file() {
                    return Err(format!("ملف الصوت المرجعي غير موجود: {}", candidate.display()));
                }
                candidate
            }
            None => loaded.base_dir.join("reference_sample.wav"),
        };

        let ref_pcm = load_reference_audio_24k(&ref_path)?;
        let ref_tensor = Tensor::from_array(([1usize, 1, ref_pcm.len()], ref_pcm))
            .map_err(|e| format!("فشل تجهيز صوت المرجع لـ Pocket: {e}"))?;
        let enc_out = loaded
            .mimi_encoder
            .run(ort::inputs!["audio" => ref_tensor])
            .map_err(|e| format!("فشل ترميز الصوت المرجعي (mimi_encoder): {e}"))?;
        let (enc_shape, enc_data) = enc_out[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("فشل قراءة مخرجات mimi_encoder: {e}"))?;
        let cond_dim = loaded.bundle.conditioning_dim;
        let voice_frames = enc_data.len() / cond_dim.max(1);
        let _ = enc_shape;

        let mut voice_embeddings = Vec::with_capacity(
            (voice_frames + usize::from(loaded.bundle.insert_bos_before_voice)) * cond_dim,
        );
        if loaded.bundle.insert_bos_before_voice
            && loaded.bos_before_voice.len() == cond_dim
        {
            voice_embeddings.extend_from_slice(&loaded.bos_before_voice);
        }
        voice_embeddings.extend_from_slice(enc_data);
        let total_voice_frames = voice_embeddings.len() / cond_dim.max(1);

        // 2. Strip unsupported emotion tags and chunk text cleanly below max_token_per_chunk
        let clean_text = strip_known_emotion_tags(text);
        let chunks = split_pocket_chunks(
            &clean_text,
            &loaded.tokenizer,
            loaded.bundle.max_token_per_chunk.max(16),
        );
        if chunks.is_empty() {
            return Err("النص فارغ بعد المعالجة".into());
        }

        let latent_dim = loaded.bundle.latent_dim;
        let safe_temp = if temperature.is_finite() {
            temperature.clamp(0.0, 1.2)
        } else {
            0.7
        };
        let steps = lsd_steps.clamp(1, 6);
        let dt = 1.0f32 / steps as f32;
        let silence_samples = ((if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 1.5)
        } else {
            0.22
        }) * loaded.bundle.sample_rate as f32) as usize;

        let mut rng = BoxMullerRng::new(0x504F_434B_4554_2026);
        let mut all_audio: Vec<f32> = Vec::new();

        for (chunk_idx, raw_chunk) in chunks.iter().enumerate() {
            let (prepared, guess_frames) = prepare_text_prompt(raw_chunk, &loaded.bundle);
            let token_ids = loaded.tokenizer.encode(&prepared);
            if token_ids.is_empty() {
                continue;
            }
            let frames_after_eos = loaded
                .bundle
                .model_recommended_frames_after_eos
                .unwrap_or(guess_frames + 2);
            let gen_len_sec =
                (token_ids.len() as f64) / TOKENS_PER_SECOND_ESTIMATE + GEN_SECONDS_PADDING;
            let frame_limit = ((gen_len_sec * loaded.bundle.frame_rate).ceil() as usize).clamp(16, 480);

            // 2a. Condition flow_lm state with voice embeddings
            let mut flow_state = init_state_tensors(&loaded.bundle.flow_lm_state_manifest)?;
            {
                let empty_seq = Tensor::from_array(([1usize, 0, latent_dim], Vec::<f32>::new()))
                    .map_err(|e| format!("فشل تهيئة sequence الفارغة: {e}"))?
                    .into_dyn();
                let v_emb = Tensor::from_array((
                    [1usize, total_voice_frames, cond_dim],
                    voice_embeddings.clone(),
                ))
                .map_err(|e| format!("فشل تجهيز voice_embeddings: {e}"))?
                .into_dyn();

                let mut inputs: Vec<(String, SessionInputValue<'_>)> =
                    Vec::with_capacity(flow_state.len() + 2);
                inputs.push(("sequence".into(), SessionInputValue::from(empty_seq)));
                inputs.push(("text_embeddings".into(), SessionInputValue::from(v_emb)));
                for (name, val) in &flow_state {
                    inputs.push((name.clone(), SessionInputValue::from(val)));
                }
                let mut out = loaded
                    .flow_lm_main
                    .run(inputs)
                    .map_err(|e| format!("فشل تهيئة صوت المرجع في flow_lm_main: {e}"))?;
                for (idx, entry) in loaded.bundle.flow_lm_state_manifest.iter().enumerate() {
                    let next_val = out
                        .remove(&entry.output_name)
                        .ok_or_else(|| format!("حالة مفقودة من flow_lm_main: {}", entry.output_name))?;
                    flow_state[idx].1 = next_val;
                }
            }

            // 2b. Condition flow_lm state with text embeddings
            {
                let ids_tensor =
                    Tensor::from_array(([1usize, token_ids.len()], token_ids.clone()))
                        .map_err(|e| format!("فشل تجهيز token_ids لـ Pocket: {e}"))?;
                let txt_out = loaded
                    .text_conditioner
                    .run(ort::inputs!["token_ids" => ids_tensor])
                    .map_err(|e| format!("فشل تشغيل text_conditioner: {e}"))?;
                let (_, txt_data) = txt_out[0]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("فشل قراءة مخرجات text_conditioner: {e}"))?;
                let txt_frames = txt_data.len() / cond_dim.max(1);

                let empty_seq = Tensor::from_array(([1usize, 0, latent_dim], Vec::<f32>::new()))
                    .map_err(|e| e.to_string())?
                    .into_dyn();
                let t_emb =
                    Tensor::from_array(([1usize, txt_frames, cond_dim], txt_data.to_vec()))
                        .map_err(|e| e.to_string())?
                        .into_dyn();

                let mut inputs: Vec<(String, SessionInputValue<'_>)> =
                    Vec::with_capacity(flow_state.len() + 2);
                inputs.push(("sequence".into(), SessionInputValue::from(empty_seq)));
                inputs.push(("text_embeddings".into(), SessionInputValue::from(t_emb)));
                for (name, val) in &flow_state {
                    inputs.push((name.clone(), SessionInputValue::from(val)));
                }
                let mut out = loaded
                    .flow_lm_main
                    .run(inputs)
                    .map_err(|e| format!("فشل ترميز النص في flow_lm_main: {e}"))?;
                for (idx, entry) in loaded.bundle.flow_lm_state_manifest.iter().enumerate() {
                    let next_val = out
                        .remove(&entry.output_name)
                        .ok_or_else(|| format!("حالة مفقودة من flow_lm_main: {}", entry.output_name))?;
                    flow_state[idx].1 = next_val;
                }
            }

            // 2c. Autoregressive continuous latent generation
            let mut curr_latent = vec![f32::NAN; latent_dim];
            let mut generated_latents: Vec<f32> = Vec::with_capacity(frame_limit * latent_dim);
            let mut eos_step: Option<usize> = None;

            for step in 0..frame_limit {
                let seq_tensor =
                    Tensor::from_array(([1usize, 1, latent_dim], curr_latent.clone()))
                        .map_err(|e| e.to_string())?
                        .into_dyn();
                let empty_txt = Tensor::from_array(([1usize, 0, cond_dim], Vec::<f32>::new()))
                    .map_err(|e| e.to_string())?
                    .into_dyn();

                let mut inputs: Vec<(String, SessionInputValue<'_>)> =
                    Vec::with_capacity(flow_state.len() + 2);
                inputs.push(("sequence".into(), SessionInputValue::from(seq_tensor)));
                inputs.push(("text_embeddings".into(), SessionInputValue::from(empty_txt)));
                for (name, val) in &flow_state {
                    inputs.push((name.clone(), SessionInputValue::from(val)));
                }

                let mut out = loaded
                    .flow_lm_main
                    .run(inputs)
                    .map_err(|e| format!("فشل خطوة flow_lm_main #{step}: {e}"))?;

                let conditioning: Vec<f32> = {
                    let (_, c_slice) = out[0]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| format!("فشل قراءة conditioning: {e}"))?;
                    c_slice.to_vec()
                };
                let eos_logit: f32 = {
                    let (_, e_slice) = out[1]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| format!("فشل قراءة eos_logit: {e}"))?;
                    e_slice.first().copied().unwrap_or(-10.0)
                };

                for (idx, entry) in loaded.bundle.flow_lm_state_manifest.iter().enumerate() {
                    let next_val = out
                        .remove(&entry.output_name)
                        .ok_or_else(|| format!("حالة مفقودة: {}", entry.output_name))?;
                    flow_state[idx].1 = next_val;
                }

                if eos_logit > -4.0 && eos_step.is_none() {
                    eos_step = Some(step);
                }
                if let Some(es) = eos_step {
                    if step >= es + frames_after_eos {
                        break;
                    }
                }

                // Sample initial flow state x ~ N(0, sqrt(temp))
                let std_dev = safe_temp.sqrt();
                let mut x: Vec<f32> = if safe_temp > 1e-4 {
                    (0..latent_dim).map(|_| rng.next_normal(std_dev)).collect()
                } else {
                    vec![0.0f32; latent_dim]
                };

                for j in 0..steps {
                    let s_val = j as f32 / steps as f32;
                    let t_val = s_val + dt;
                    let c_tensor =
                        Tensor::from_array(([1usize, conditioning.len()], conditioning.clone()))
                            .map_err(|e| e.to_string())?;
                    let s_tensor =
                        Tensor::from_array(([1usize, 1], vec![s_val])).map_err(|e| e.to_string())?;
                    let t_tensor =
                        Tensor::from_array(([1usize, 1], vec![t_val])).map_err(|e| e.to_string())?;
                    let x_tensor = Tensor::from_array(([1usize, latent_dim], x.clone()))
                        .map_err(|e| e.to_string())?;

                    let flow_out = loaded
                        .flow_lm_flow
                        .run(ort::inputs![
                            "c" => c_tensor,
                            "s" => s_tensor,
                            "t" => t_tensor,
                            "x" => x_tensor,
                        ])
                        .map_err(|e| format!("فشل تشغيل flow_lm_flow: {e}"))?;
                    let (_, flow_vec) = flow_out[0]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| format!("فشل قراءة مخرجات flow_lm_flow: {e}"))?;
                    for (xi, &fi) in x.iter_mut().zip(flow_vec.iter()) {
                        *xi += fi * dt;
                    }
                }

                generated_latents.extend_from_slice(&x);
                curr_latent = x;
            }

            // 2d. Decode chunk latents in 15-frame windows through mimi_decoder
            let total_frames = generated_latents.len() / latent_dim;
            if total_frames == 0 {
                continue;
            }

            if chunk_idx > 0 && !all_audio.is_empty() && silence_samples > 0 {
                all_audio.resize(all_audio.len() + silence_samples, 0.0);
            }

            let mut mimi_state = init_state_tensors(&loaded.bundle.mimi_state_manifest)?;
            const DECODE_WINDOW: usize = 15;
            let mut frame_off = 0usize;
            while frame_off < total_frames {
                let take = (total_frames - frame_off).min(DECODE_WINDOW);
                let slice =
                    generated_latents[frame_off * latent_dim..(frame_off + take) * latent_dim]
                        .to_vec();
                let lat_tensor = Tensor::from_array(([1usize, take, latent_dim], slice))
                    .map_err(|e| e.to_string())?
                    .into_dyn();

                let mut inputs: Vec<(String, SessionInputValue<'_>)> =
                    Vec::with_capacity(mimi_state.len() + 1);
                inputs.push(("latent".into(), SessionInputValue::from(lat_tensor)));
                for (name, val) in &mimi_state {
                    inputs.push((name.clone(), SessionInputValue::from(val)));
                }

                let mut out = loaded
                    .mimi_decoder
                    .run(inputs)
                    .map_err(|e| format!("فشل فك ترميز الصوت (mimi_decoder): {e}"))?;
                {
                    let (_, pcm) = out[0]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| format!("فشل قراءة عينات mimi_decoder: {e}"))?;
                    all_audio.extend_from_slice(pcm);
                }

                for (idx, entry) in loaded.bundle.mimi_state_manifest.iter().enumerate() {
                    let next_val = out
                        .remove(&entry.output_name)
                        .ok_or_else(|| format!("حالة مفقودة من mimi_decoder: {}", entry.output_name))?;
                    mimi_state[idx].1 = next_val;
                }
                frame_off += take;
            }
        }

        if all_audio.is_empty() {
            return Err("أنتج Kyutai Pocket TTS ملفاً صوتياً فارغاً".into());
        }

        // Apply optional independent speaking rate & pitch shift via WSOLA + cubic resampling
        all_audio =
            apply_speed_and_pitch_wsola(&all_audio, loaded.bundle.sample_rate, speed, pitch_semitones);

        Ok((all_audio, loaded.bundle.sample_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentencepiece_unigram_viterbi_and_byte_fallback() {
        let mut pieces = HashMap::new();
        pieces.insert("▁".into(), (10, -2.5));
        pieces.insert("▁hello".into(), (11, -3.0));
        pieces.insert("▁world".into(), (12, -3.2));
        pieces.insert("!".into(), (13, -1.5));
        let mut byte_tokens = [None; 256];
        for b in 0..=255u8 {
            byte_tokens[b as usize] = Some(4 + b as i64);
        }
        let sp = SentencePieceUnigram {
            pieces,
            byte_tokens,
            max_piece_bytes: 16,
            unk_id: 0,
        };
        assert_eq!(sp.encode("hello world!"), vec![11, 12, 13]);
        // Unknown character triggers byte fallback cleanly without panicking
        let ids = sp.encode("hello @");
        assert_eq!(ids[0], 11);
        assert!(ids.contains(&(4 + b'@' as i64)));
    }

    #[test]
    fn box_muller_rng_produces_finite_zero_mean_samples() {
        let mut rng = BoxMullerRng::new(42);
        let samples: Vec<f32> = (0..2000).map(|_| rng.next_normal(1.0)).collect();
        assert!(samples.iter().all(|x| x.is_finite()));
        let mean: f32 = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(mean.abs() < 0.15, "mean={mean}");
    }
}
