//! Pure-Rust offline Chatterbox Multilingual ONNX TTS engine
//! (`onnx-community/chatterbox-multilingual-ONNX`).
//!
//! - 0.5B Llama backbone (Q4 quantized ONNX) + S3Gen conditional flow-matching vocoder (24 kHz)
//! - 23 languages including native Arabic (`ar`) + zero-shot voice cloning from any reference audio
//! - Emotion exaggeration control + expression tags (`[laughter]`, `[sigh]`, `[whisper]`, `[gasp]`)
//! - Runs 100% locally on CPU via `ort` (ONNX Runtime) with zero-copy KV-cache reuse.

use crate::media::decode_to_native_pcm;
use crate::tts::{
    apply_speed_and_pitch_wsola, map_known_emotion_tags, resample_cubic, TtsDownloadEvent,
    TtsVoiceEntry,
};
use crate::tts_supertonic::{chunk_supertonic_text, ort_environment};
use futures_util::StreamExt;
use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

pub const CHATTERBOX_ENGINE_ID: &str = "chatterbox";
pub const CHATTERBOX_DEFAULT_VOICE_ID: &str = "cb_default";
pub const CHATTERBOX_SAMPLE_RATE: u32 = 24_000;

const HF_BASE: &str =
    "https://huggingface.co/onnx-community/chatterbox-multilingual-ONNX/resolve/main";

const START_SPEECH_TOKEN: i64 = 6561;
const STOP_SPEECH_TOKEN: i64 = 6562;
const EXAGGERATION_TOKEN: i64 = 6563;
const BOS_TOKEN: i64 = 255;
const EOS_TOKEN: i64 = 0;
const UNK_TOKEN_FALLBACK: i64 = 1;

const NUM_HIDDEN_LAYERS: usize = 30;
const NUM_KV_HEADS: usize = 16;
const HEAD_DIM: usize = 64;
const HIDDEN_DIM: usize = 1024;
const REPETITION_PENALTY: f32 = 1.2;
const MAX_NEW_TOKENS_PER_CHUNK: usize = 384;
const MAX_REF_AUDIO_SECS: f32 = 15.0;

pub const CHATTERBOX_AVAILABLE_LANGS: &[&str] = &[
    "ar", "en", "fr", "es", "de", "it", "pt", "tr", "ru", "ja", "ko", "zh", "hi", "nl", "pl",
    "sv", "da", "fi", "no", "el", "he", "ms", "sw",
];

struct ModelAsset {
    rel_path: &'static str,
    approx_bytes: u64,
    min_valid_bytes: u64,
}

const CORE_ASSETS: &[ModelAsset] = &[
    ModelAsset {
        rel_path: "tokenizer.json",
        approx_bytes: 69_000,
        min_valid_bytes: 1_024,
    },
    ModelAsset {
        rel_path: "default_voice.wav",
        approx_bytes: 700_000,
        min_valid_bytes: 1_024,
    },
    ModelAsset {
        rel_path: "onnx/embed_tokens.onnx",
        approx_bytes: 14_000,
        min_valid_bytes: 1_024,
    },
    ModelAsset {
        rel_path: "onnx/embed_tokens.onnx_data",
        approx_bytes: 68_400_000,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "onnx/speech_encoder.onnx",
        approx_bytes: 1_200_000,
        min_valid_bytes: 10_000,
    },
    ModelAsset {
        rel_path: "onnx/speech_encoder.onnx_data",
        approx_bytes: 591_300_000,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        rel_path: "onnx/language_model_q4.onnx",
        approx_bytes: 230_000,
        min_valid_bytes: 10_000,
    },
    ModelAsset {
        rel_path: "onnx/language_model_q4.onnx_data",
        approx_bytes: 353_600_000,
        min_valid_bytes: 1_000_000,
    },
    ModelAsset {
        rel_path: "onnx/conditional_decoder.onnx",
        approx_bytes: 6_400_000,
        min_valid_bytes: 100_000,
    },
    ModelAsset {
        rel_path: "onnx/conditional_decoder.onnx_data",
        approx_bytes: 534_000_000,
        min_valid_bytes: 1_000_000,
    },
];

pub fn chatterbox_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("chatterbox")
}

pub fn chatterbox_onnx_dir(tts_dir: &Path) -> PathBuf {
    chatterbox_dir(tts_dir).join("onnx")
}

pub fn is_chatterbox_installed(tts_dir: &Path) -> bool {
    let base = chatterbox_dir(tts_dir);
    CORE_ASSETS.iter().all(|a| {
        let p = base.join(a.rel_path);
        std::fs::metadata(&p)
            .map(|m| m.is_file() && m.len() >= a.min_valid_bytes)
            .unwrap_or(false)
    })
}

pub fn chatterbox_voice_catalog() -> Vec<TtsVoiceEntry> {
    vec![TtsVoiceEntry {
        id: CHATTERBOX_DEFAULT_VOICE_ID.into(),
        engine_id: CHATTERBOX_ENGINE_ID.into(),
        name_en: "Zero-Shot Voice (Default / Reference Clone)".into(),
        name_ar: "استنساخ صوتي (افتراضي أو من عينة صوتية)".into(),
        language_code: "ar".into(),
        language_label_en: "Arabic + 22 Languages".into(),
        language_label_ar: "العربية + 22 لغة".into(),
        gender: "female".into(),
        quality: "studio".into(),
        onnx_filename: "default_voice.wav".into(),
        config_filename: "tokenizer.json".into(),
        onnx_url: format!("{HF_BASE}/default_voice.wav"),
        config_url: format!("{HF_BASE}/tokenizer.json"),
        estimated_mb: 1556,
        sample_rate: CHATTERBOX_SAMPLE_RATE,
        recommended: true,
    }]
}

pub fn delete_chatterbox_files(tts_dir: &Path) -> Result<(), String> {
    let dir = chatterbox_dir(tts_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("تعذر حذف ملفات Chatterbox Multilingual: {e}"))?;
    }
    Ok(())
}

/// Download all Chatterbox Multilingual Q4 ONNX weights, tokenizer, and default voice (~1.56 GB)
/// with streaming progress, HTTP Range resume, and clean cancellation.
pub async fn install_chatterbox_assets(
    tts_dir: &Path,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<PathBuf, String> {
    let base = chatterbox_dir(tts_dir);
    tokio::fs::create_dir_all(chatterbox_onnx_dir(tts_dir))
        .await
        .map_err(|e| e.to_string())?;

    let grand_total: u64 = CORE_ASSETS.iter().map(|a| a.approx_bytes).sum();
    let mut completed_bytes: u64 = 0;

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/1.2")
        .build()
        .map_err(|e| e.to_string())?;

    let _ = on_event.send(TtsDownloadEvent {
        item_id: CHATTERBOX_ENGINE_ID.into(),
        phase: "starting".into(),
        downloaded_bytes: 0,
        total_bytes: grand_total,
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        message: Some("جاري الاتصال لتحميل Chatterbox Multilingual (ONNX Q4)...".into()),
    });

    let started_at = Instant::now();
    let mut session_downloaded: u64 = 0;
    let mut last_emit = Instant::now();

    for asset in CORE_ASSETS {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }

        let dest = base.join(asset.rel_path);
        let url = format!("{HF_BASE}/{}", asset.rel_path);

        if let Ok(meta) = tokio::fs::metadata(&dest).await {
            if meta.is_file() && meta.len() >= asset.min_valid_bytes {
                completed_bytes += meta.len();
                continue;
            }
        }

        // Append `.part` to the full filename so `.onnx` and `.onnx_data` never collide.
        let mut part_os = dest.as_os_str().to_os_string();
        part_os.push(".part");
        let part_path = PathBuf::from(part_os);

        let existing_part = tokio::fs::metadata(&part_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        let mut req = client.get(&url);
        if existing_part > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={existing_part}-"));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("فشل الاتصال بـ Hugging Face لتحميل Chatterbox: {e}"))?;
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
                    "فشل تحميل {} (HTTP {})",
                    asset.rel_path,
                    status.as_u16()
                ));
            };

        let mut stream = resp.bytes_stream();
        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::Relaxed) {
                drop(file);
                let _ = on_event.send(TtsDownloadEvent {
                    item_id: CHATTERBOX_ENGINE_ID.into(),
                    phase: "cancelled".into(),
                    downloaded_bytes: completed_bytes + file_done,
                    total_bytes: grand_total,
                    percent: ((completed_bytes + file_done) as f64 / grand_total.max(1) as f64
                        * 100.0)
                        .min(99.0),
                    speed_bps: 0.0,
                    eta_secs: None,
                    message: Some("تم إلغاء التحميل".into()),
                });
                return Err("cancelled".into());
            }

            let chunk = chunk_res.map_err(|e| format!("انقطع تحميل Chatterbox: {e}"))?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            let n = chunk.len() as u64;
            file_done += n;
            session_downloaded += n;

            if last_emit.elapsed().as_millis() >= 140 {
                last_emit = Instant::now();
                let overall = (completed_bytes + file_done).min(grand_total);
                let elapsed = started_at.elapsed().as_secs_f64().max(0.05);
                let speed = session_downloaded as f64 / elapsed;
                let rem = grand_total.saturating_sub(overall) as f64;
                let eta = if speed > 1.0 { Some(rem / speed) } else { None };
                let pct = (overall as f64 / grand_total.max(1) as f64 * 100.0).min(99.5);
                let _ = on_event.send(TtsDownloadEvent {
                    item_id: CHATTERBOX_ENGINE_ID.into(),
                    phase: "downloading".into(),
                    downloaded_bytes: overall,
                    total_bytes: grand_total,
                    percent: pct,
                    speed_bps: speed,
                    eta_secs: eta,
                    message: Some(format!("تحميل {}", asset.rel_path)),
                });
            }
        }

        file.flush().await.map_err(|e| e.to_string())?;
        drop(file);

        #[cfg(windows)]
        if dest.exists() {
            let _ = tokio::fs::remove_file(&dest).await;
        }
        tokio::fs::rename(&part_path, &dest)
            .await
            .map_err(|e| format!("تعذر حفظ {}: {e}", asset.rel_path))?;

        completed_bytes += file_done.max(asset.approx_bytes);
    }

    if !is_chatterbox_installed(tts_dir) {
        return Err("اكتمل التحميل لكن بعض ملفات Chatterbox غير مكتملة".into());
    }

    let _ = on_event.send(TtsDownloadEvent {
        item_id: CHATTERBOX_ENGINE_ID.into(),
        phase: "completed".into(),
        downloaded_bytes: grand_total,
        total_bytes: grand_total,
        percent: 100.0,
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        message: Some("تم تثبيت Chatterbox Multilingual بنجاح".into()),
    });

    Ok(base)
}

// -----------------------------------------------------------------------------
// Pure-Rust Exact HuggingFace BPE Tokenizer for Chatterbox Multilingual
// -----------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct HfTokenizerJson {
    #[serde(default)]
    added_tokens: Vec<HfAddedToken>,
    model: HfBpeModel,
}

#[derive(Debug, Deserialize)]
struct HfAddedToken {
    id: i64,
    content: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum MergeEntry {
    SpaceJoined(String),
    Pair(String, String),
}

#[derive(Debug, Deserialize)]
struct HfBpeModel {
    #[serde(default)]
    unk_token: Option<String>,
    vocab: HashMap<String, i64>,
    #[serde(default)]
    merges: Vec<MergeEntry>,
}

pub struct ChatterboxTokenizer {
    vocab: HashMap<String, i64>,
    merge_ranks: HashMap<(String, String), usize>,
    /// Added tokens sorted longest-first for exact verbatim matching.
    added_tokens: Vec<(String, i64)>,
    unk_id: i64,
}

impl ChatterboxTokenizer {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let f = File::open(path).map_err(|e| format!("تعذر فتح tokenizer.json: {e}"))?;
        let parsed: HfTokenizerJson = serde_json::from_reader(BufReader::new(f))
            .map_err(|e| format!("ملف tokenizer.json غير صالح: {e}"))?;
        Ok(Self::from_parsed(parsed))
    }

    fn from_parsed(parsed: HfTokenizerJson) -> Self {
        let mut vocab = parsed.model.vocab;
        let mut added_tokens: Vec<(String, i64)> = Vec::with_capacity(parsed.added_tokens.len());
        for at in parsed.added_tokens {
            vocab.entry(at.content.clone()).or_insert(at.id);
            added_tokens.push((at.content, at.id));
        }
        // Longest-first so e.g. `[clear_throat]` or `[SPACE]` matches before shorter prefixes.
        added_tokens.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));

        let mut merge_ranks = HashMap::with_capacity(parsed.model.merges.len());
        for (rank, entry) in parsed.model.merges.into_iter().enumerate() {
            match entry {
                MergeEntry::SpaceJoined(s) => {
                    if let Some((a, b)) = s.split_once(' ') {
                        merge_ranks.insert((a.to_string(), b.to_string()), rank);
                    }
                }
                MergeEntry::Pair(a, b) => {
                    merge_ranks.insert((a, b), rank);
                }
            }
        }

        let unk_id = parsed
            .model
            .unk_token
            .as_deref()
            .and_then(|u| vocab.get(u).copied())
            .unwrap_or(UNK_TOKEN_FALLBACK);

        Self {
            vocab,
            merge_ranks,
            added_tokens,
            unk_id,
        }
    }

    /// Encode text for Chatterbox Multilingual matching HuggingFace's exact pipeline:
    /// language tag prefix -> `" "` to `"[SPACE]"` -> added token split -> Whitespace + BPE ->
    /// TemplateProcessing `[EXAGGERATION(6563), BOS(255), ...ids..., EOS(0), START_SPEECH(6561), START_SPEECH(6561)]`.
    pub fn encode(&self, text: &str, language_id: &str) -> Vec<i64> {
        let lang = language_id.trim().to_lowercase();
        let lang = if CHATTERBOX_AVAILABLE_LANGS.contains(&lang.as_str()) {
            lang.as_str()
        } else {
            "ar"
        };

        let has_added = |tok: &str| self.added_tokens.iter().any(|(s, _)| s == tok);
        let normalized_tags = map_known_emotion_tags(text.trim(), |tag| {
            let mapped = match tag {
                "[whispering]" | "[whisper]" => Some("[whisper]"),
                "[laughter]" | "[laugh]" | "[chuckle]" => Some("[laughter]"),
                "[sigh]" => Some("[sigh]"),
                "[gasp]" => Some("[gasp]"),
                "[cough]" => Some("[cough]"),
                _ => None,
            };
            mapped.filter(|t| has_added(t))
        });

        let body_text = if lang == "ko" {
            decompose_korean_hangul(&normalized_tags)
        } else {
            normalized_tags
        };

        // Prepend language token and apply normalizer (`" "` -> `"[SPACE]"`)
        let prepared = format!("[{lang}]{body_text}").replace(' ', "[SPACE]");

        let mut ids = Vec::with_capacity(prepared.chars().count() + 8);
        ids.push(EXAGGERATION_TOKEN);
        ids.push(BOS_TOKEN);

        let bytes = prepared.as_bytes();
        let mut i = 0usize;
        let mut plain_start = 0usize;

        while i < bytes.len() {
            // Only attempt added-token match at UTF-8 char boundaries
            let slice = &prepared[i..];
            let mut matched: Option<(usize, i64)> = None;
            for (tok_str, tok_id) in &self.added_tokens {
                if slice.starts_with(tok_str.as_str()) {
                    matched = Some((tok_str.len(), *tok_id));
                    break;
                }
            }

            if let Some((mlen, tid)) = matched {
                if i > plain_start {
                    self.encode_plain_segment(&prepared[plain_start..i], &mut ids);
                }
                ids.push(tid);
                i += mlen;
                plain_start = i;
            } else {
                let ch_len = slice.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                i += ch_len;
            }
        }
        if plain_start < bytes.len() {
            self.encode_plain_segment(&prepared[plain_start..], &mut ids);
        }

        ids.push(EOS_TOKEN);
        ids.push(START_SPEECH_TOKEN);
        ids.push(START_SPEECH_TOKEN);
        ids
    }

    fn encode_plain_segment(&self, seg: &str, out: &mut Vec<i64>) {
        for pre in whitespace_pre_tokenize(seg) {
            self.bpe_word(pre, out);
        }
    }

    fn bpe_word(&self, word: &str, out: &mut Vec<i64>) {
        let mut symbols: Vec<String> = word.chars().map(|c| c.to_string()).collect();
        if symbols.is_empty() {
            return;
        }

        while symbols.len() >= 2 {
            let mut best_rank = usize::MAX;
            let mut best_idx: Option<usize> = None;
            for idx in 0..(symbols.len() - 1) {
                if let Some(&rank) = self
                    .merge_ranks
                    .get(&(symbols[idx].clone(), symbols[idx + 1].clone()))
                {
                    if rank < best_rank {
                        best_rank = rank;
                        best_idx = Some(idx);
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

        for sym in symbols {
            let id = self.vocab.get(&sym).copied().unwrap_or(self.unk_id);
            out.push(id);
        }
    }
}

/// Mimics HuggingFace `pre_tokenizer: {"type": "Whitespace"}` (`\w+|[^\w\s]+`).
fn whitespace_pre_tokenize(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut iter = s.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if ch.is_whitespace() {
            continue;
        }
        let is_word = is_hf_word_char(ch);
        let mut end = start + ch.len_utf8();
        while let Some(&(next_i, next_c)) = iter.peek() {
            if next_c.is_whitespace() || is_hf_word_char(next_c) != is_word {
                break;
            }
            end = next_i + next_c.len_utf8();
            iter.next();
        }
        out.push(&s[start..end]);
    }
    out
}

#[inline]
fn is_hf_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn decompose_korean_hangul(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for ch in text.chars() {
        let cp = ch as u32;
        if (0xAC00..=0xD7AF).contains(&cp) {
            let base = cp - 0xAC00;
            let initial = char::from_u32(0x1100 + base / (21 * 28)).unwrap_or(ch);
            let medial = char::from_u32(0x1161 + (base % (21 * 28)) / 28).unwrap_or(ch);
            out.push(initial);
            out.push(medial);
            if !base.is_multiple_of(28) {
                if let Some(final_jamo) = char::from_u32(0x11A7 + base % 28) {
                    out.push(final_jamo);
                }
            }
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

// -----------------------------------------------------------------------------
// Reference Voice Audio Loader (24 kHz Mono f32 for Zero-Shot Cloning)
// -----------------------------------------------------------------------------

fn load_reference_audio_24k(path: &Path) -> Result<Vec<f32>, String> {
    let pcm = decode_to_native_pcm(path)
        .map_err(|e| format!("تعذر قراءة ملف الصوت المرجعي ({}): {e}", path.display()))?;
    if pcm.samples.is_empty() || pcm.sample_rate == 0 {
        return Err("ملف الصوت المرجعي فارغ أو غير صالح".into());
    }

    let ch = pcm.channels.max(1) as usize;
    let frames = pcm.samples.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    if ch == 1 {
        mono.extend_from_slice(&pcm.samples);
    } else {
        let inv = 1.0 / ch as f32;
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..ch {
                sum += pcm.samples[f * ch + c];
            }
            mono.push(sum * inv);
        }
    }

    let mut audio_24k = if pcm.sample_rate != CHATTERBOX_SAMPLE_RATE {
        let ratio = pcm.sample_rate as f64 / CHATTERBOX_SAMPLE_RATE as f64;
        resample_cubic(&mono, 1, ratio)
    } else {
        mono
    };

    // Trim silence/limit duration to 15s max so speech_encoder runs quickly and stably.
    let max_samples = (CHATTERBOX_SAMPLE_RATE as f32 * MAX_REF_AUDIO_SECS) as usize;
    if audio_24k.len() > max_samples {
        audio_24k.truncate(max_samples);
    }
    // Pad very short clips (<0.5s) to prevent encoder edge errors.
    let min_samples = (CHATTERBOX_SAMPLE_RATE / 2) as usize;
    if audio_24k.len() < min_samples {
        audio_24k.resize(min_samples, 0.0);
    }
    Ok(audio_24k)
}

// -----------------------------------------------------------------------------
// Cached ONNX Runtime Engine (4 Sessions + Tokenizer)
// -----------------------------------------------------------------------------

struct EncodedVoicePrompt {
    cond_emb_shape: [usize; 3],
    cond_emb_data: Vec<f32>,
    prompt_token: Vec<i64>,
    speaker_emb: Vec<f32>,
    speaker_feat_shape: [usize; 3],
    speaker_feat_data: Vec<f32>,
}

struct LoadedChatterbox {
    base_dir: PathBuf,
    tokenizer: ChatterboxTokenizer,
    speech_encoder: Session,
    embed_tokens: Session,
    language_model: Session,
    conditional_decoder: Session,
}

impl LoadedChatterbox {
    fn load(base_dir: &Path) -> Result<Self, String> {
        let env = ort_environment()?;
        let tokenizer = ChatterboxTokenizer::from_file(&base_dir.join("tokenizer.json"))?;
        let onnx_dir = base_dir.join("onnx");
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

        let speech_encoder = load_session("speech_encoder.onnx")?;
        let embed_tokens = load_session("embed_tokens.onnx")?;
        let language_model = load_session("language_model_q4.onnx")?;
        let conditional_decoder = load_session("conditional_decoder.onnx")?;

        Ok(Self {
            base_dir: base_dir.to_path_buf(),
            tokenizer,
            speech_encoder,
            embed_tokens,
            language_model,
            conditional_decoder,
        })
    }

    fn encode_reference_voice(&mut self, audio_24k: &[f32]) -> Result<EncodedVoicePrompt, String> {
        let audio_t = Tensor::from_array(([1usize, audio_24k.len()], audio_24k.to_vec()))
            .map_err(|e| format!("ORT tensor error (audio_values): {e}"))?;
        let outs = self
            .speech_encoder
            .run(ort::inputs! { "audio_values" => &audio_t })
            .map_err(|e| format!("Chatterbox speech_encoder failed: {e}"))?;

        let (ce_shape, ce_data) = outs["audio_features"]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed extracting audio_features: {e}"))?;
        if ce_shape.len() != 3 {
            return Err("Unexpected audio_features rank".into());
        }
        let cond_emb_shape = [
            ce_shape[0] as usize,
            ce_shape[1] as usize,
            ce_shape[2] as usize,
        ];

        let (_, pt_data) = outs["audio_tokens"]
            .try_extract_tensor::<i64>()
            .map_err(|e| format!("Failed extracting audio_tokens: {e}"))?;

        let (_, spk_emb_data) = outs["speaker_embeddings"]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed extracting speaker_embeddings: {e}"))?;

        let (sf_shape, sf_data) = outs["speaker_features"]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed extracting speaker_features: {e}"))?;
        if sf_shape.len() != 3 {
            return Err("Unexpected speaker_features rank".into());
        }
        let speaker_feat_shape = [
            sf_shape[0] as usize,
            sf_shape[1] as usize,
            sf_shape[2] as usize,
        ];

        Ok(EncodedVoicePrompt {
            cond_emb_shape,
            cond_emb_data: ce_data.to_vec(),
            prompt_token: pt_data.to_vec(),
            speaker_emb: spk_emb_data.to_vec(),
            speaker_feat_shape,
            speaker_feat_data: sf_data.to_vec(),
        })
    }

    fn infer_chunk(
        &mut self,
        chunk: &str,
        lang: &str,
        voice: &EncodedVoicePrompt,
        exaggeration: f32,
    ) -> Result<Vec<f32>, String> {
        let input_ids = self.tokenizer.encode(chunk, lang);
        let seq_len = input_ids.len();
        if seq_len == 0 {
            return Ok(Vec::new());
        }

        let position_ids: Vec<i64> = input_ids
            .iter()
            .enumerate()
            .map(|(idx, &tid)| {
                if tid >= START_SPEECH_TOKEN {
                    0
                } else {
                    (idx as i64) - 1
                }
            })
            .collect();

        let exag = exaggeration.clamp(0.15, 1.25);

        // Step 0: embed text tokens and concatenate reference conditioning embeddings
        let mut cur_embeds_shape: [usize; 3];
        let mut cur_embeds_data: Vec<f32>;
        {
            let ids_t = Tensor::from_array(([1usize, seq_len], input_ids))
                .map_err(|e| format!("ORT tensor error (input_ids): {e}"))?;
            let pos_t = Tensor::from_array(([1usize, seq_len], position_ids))
                .map_err(|e| format!("ORT tensor error (position_ids): {e}"))?;
            let exag_t = Tensor::from_array(([1usize], vec![exag]))
                .map_err(|e| format!("ORT tensor error (exaggeration): {e}"))?;

            let emb_out = self
                .embed_tokens
                .run(ort::inputs! {
                    "input_ids" => &ids_t,
                    "position_ids" => &pos_t,
                    "exaggeration" => &exag_t,
                })
                .map_err(|e| format!("Chatterbox embed_tokens failed: {e}"))?;

            let (e_shape, e_data) = emb_out["inputs_embeds"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("Failed extracting inputs_embeds: {e}"))?;
            if e_shape.len() != 3 {
                return Err("Unexpected inputs_embeds rank".into());
            }
            let text_len = e_shape[1] as usize;
            let dim = e_shape[2] as usize;
            if dim != HIDDEN_DIM || voice.cond_emb_shape[2] != dim {
                return Err(format!("Unexpected hidden dimension {dim}"));
            }

            let cond_len = voice.cond_emb_shape[1];
            let mut merged = Vec::with_capacity((cond_len + text_len) * dim);
            merged.extend_from_slice(&voice.cond_emb_data);
            merged.extend_from_slice(e_data);
            cur_embeds_shape = [1, cond_len + text_len, dim];
            cur_embeds_data = merged;
        }

        // Initialize 30-layer empty KV cache (zero-copy DynValue handoff across steps)
        let mut past_kv: Vec<(String, DynValue)> = Vec::with_capacity(NUM_HIDDEN_LAYERS * 2);
        for layer in 0..NUM_HIDDEN_LAYERS {
            let empty_k = Tensor::from_array(([1usize, NUM_KV_HEADS, 0usize, HEAD_DIM], Vec::<f32>::new()))
                .map_err(|e| format!("ORT KV init error: {e}"))?
                .into_dyn();
            let empty_v = Tensor::from_array(([1usize, NUM_KV_HEADS, 0usize, HEAD_DIM], Vec::<f32>::new()))
                .map_err(|e| format!("ORT KV init error: {e}"))?
                .into_dyn();
            past_kv.push((format!("past_key_values.{layer}.key"), empty_k));
            past_kv.push((format!("past_key_values.{layer}.value"), empty_v));
        }

        let mut attention_mask: Vec<i64> = vec![1i64; cur_embeds_shape[1]];
        let mut generated: Vec<i64> = Vec::with_capacity(128);
        generated.push(START_SPEECH_TOKEN);
        let mut seen_tokens: HashSet<i64> = HashSet::with_capacity(128);
        seen_tokens.insert(START_SPEECH_TOKEN);

        for step in 0..MAX_NEW_TOKENS_PER_CHUNK {
            let embeds_t = Tensor::from_array((cur_embeds_shape, cur_embeds_data))
                .map_err(|e| format!("ORT tensor error (inputs_embeds): {e}"))?;
            let mask_t = Tensor::from_array(([1usize, attention_mask.len()], attention_mask.clone()))
                .map_err(|e| format!("ORT tensor error (attention_mask): {e}"))?;

            let mut lm_inputs: Vec<(String, SessionInputValue<'_>)> =
                Vec::with_capacity(2 + past_kv.len());
            lm_inputs.push(("inputs_embeds".into(), SessionInputValue::from(&embeds_t)));
            lm_inputs.push(("attention_mask".into(), SessionInputValue::from(&mask_t)));
            for (name, val) in &past_kv {
                lm_inputs.push((name.clone(), SessionInputValue::from(val)));
            }

            let mut lm_out = self
                .language_model
                .run(lm_inputs)
                .map_err(|e| format!("Chatterbox language_model failed at step {step}: {e}"))?;

            // Extract last-step logits and pick next speech token with repetition penalty
            let next_token = {
                let (l_shape, l_data) = lm_out["logits"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("Failed extracting logits: {e}"))?;
                let vocab_size = *l_shape.last().unwrap_or(&0) as usize;
                if vocab_size == 0 || l_data.len() < vocab_size {
                    return Err("Unexpected logits tensor shape".into());
                }
                let last_logits = &l_data[(l_data.len() - vocab_size)..];

                let mut best_id = STOP_SPEECH_TOKEN;
                let mut best_score = f32::NEG_INFINITY;
                for (tok_idx, &raw_score) in last_logits.iter().enumerate() {
                    let tid = tok_idx as i64;
                    let score = if seen_tokens.contains(&tid) {
                        if raw_score < 0.0 {
                            raw_score * REPETITION_PENALTY
                        } else {
                            raw_score / REPETITION_PENALTY
                        }
                    } else {
                        raw_score
                    };
                    if score > best_score {
                        best_score = score;
                        best_id = tid;
                    }
                }
                best_id
            };

            generated.push(next_token);
            seen_tokens.insert(next_token);

            if next_token == STOP_SPEECH_TOKEN {
                break;
            }

            // Zero-copy swap present.{layer}.{key,value} -> past_key_values.{layer}.{key,value}
            for layer in 0..NUM_HIDDEN_LAYERS {
                let k_out = lm_out
                    .remove(format!("present.{layer}.key"))
                    .ok_or_else(|| format!("Missing present.{layer}.key output"))?;
                let v_out = lm_out
                    .remove(format!("present.{layer}.value"))
                    .ok_or_else(|| format!("Missing present.{layer}.value output"))?;
                past_kv[layer * 2].1 = k_out;
                past_kv[layer * 2 + 1].1 = v_out;
            }
            drop(lm_out);

            attention_mask.push(1i64);

            // Embed next generated speech token
            let next_id_t = Tensor::from_array(([1usize, 1usize], vec![next_token]))
                .map_err(|e| format!("ORT tensor error (next_token): {e}"))?;
            let next_pos_t = Tensor::from_array(([1usize, 1usize], vec![(step + 1) as i64]))
                .map_err(|e| format!("ORT tensor error (next_pos): {e}"))?;
            let exag_t = Tensor::from_array(([1usize], vec![exag]))
                .map_err(|e| format!("ORT tensor error (exaggeration): {e}"))?;

            let emb_out = self
                .embed_tokens
                .run(ort::inputs! {
                    "input_ids" => &next_id_t,
                    "position_ids" => &next_pos_t,
                    "exaggeration" => &exag_t,
                })
                .map_err(|e| format!("Chatterbox embed_tokens step {step} failed: {e}"))?;

            let (e_shape, e_data) = emb_out["inputs_embeds"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("Failed extracting step inputs_embeds: {e}"))?;
            cur_embeds_shape = [
                e_shape[0] as usize,
                e_shape[1] as usize,
                e_shape[2] as usize,
            ];
            cur_embeds_data = e_data.to_vec();
        }

        // Strip leading START_SPEECH_TOKEN and optional trailing STOP_SPEECH_TOKEN
        let gen_end = if generated.last() == Some(&STOP_SPEECH_TOKEN) {
            generated.len().saturating_sub(1)
        } else {
            generated.len()
        };
        let gen_slice = if generated.len() > 1 && gen_end > 1 {
            &generated[1..gen_end]
        } else {
            &[]
        };

        let mut speech_tokens: Vec<i64> =
            Vec::with_capacity(voice.prompt_token.len() + gen_slice.len());
        speech_tokens.extend_from_slice(&voice.prompt_token);
        for &tok in gen_slice {
            if (0..START_SPEECH_TOKEN).contains(&tok) {
                speech_tokens.push(tok);
            }
        }

        // Run S3Gen conditional decoder -> 24 kHz waveform
        let st_t = Tensor::from_array(([1usize, speech_tokens.len()], speech_tokens))
            .map_err(|e| format!("ORT tensor error (speech_tokens): {e}"))?;
        let se_t = Tensor::from_array(([1usize, voice.speaker_emb.len()], voice.speaker_emb.clone()))
            .map_err(|e| format!("ORT tensor error (speaker_embeddings): {e}"))?;
        let sf_t = Tensor::from_array((voice.speaker_feat_shape, voice.speaker_feat_data.clone()))
            .map_err(|e| format!("ORT tensor error (speaker_features): {e}"))?;

        let dec_out = self
            .conditional_decoder
            .run(ort::inputs! {
                "speech_tokens" => &st_t,
                "speaker_embeddings" => &se_t,
                "speaker_features" => &sf_t,
            })
            .map_err(|e| format!("Chatterbox conditional_decoder failed: {e}"))?;

        let (_, wav_data) = dec_out["waveform"]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed extracting waveform: {e}"))?;

        Ok(wav_data.to_vec())
    }
}

pub struct ChatterboxEngine {
    loaded: Mutex<Option<LoadedChatterbox>>,
}

impl Default for ChatterboxEngine {
    fn default() -> Self {
        Self {
            loaded: Mutex::new(None),
        }
    }
}

impl ChatterboxEngine {
    pub fn unload(&self) {
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_pcm(
        &self,
        tts_dir: &Path,
        text: &str,
        language: &str,
        reference_audio_path: Option<&str>,
        exaggeration: f32,
        speed: f32,
        pitch_semitones: f32,
        sentence_silence: f32,
    ) -> Result<(Vec<f32>, u32), String> {
        if !is_chatterbox_installed(tts_dir) {
            return Err(
                "محرك Chatterbox Multilingual غير مثبّت بعد — اضغط «تحميل Chatterbox» أولاً"
                    .into(),
            );
        }

        let base_dir = chatterbox_dir(tts_dir);
        let ref_path = match reference_audio_path {
            Some(p) if !p.trim().is_empty() => {
                let candidate = PathBuf::from(p.trim());
                if !candidate.is_file() {
                    return Err(format!("ملف الصوت المرجعي غير موجود: {}", candidate.display()));
                }
                candidate
            }
            _ => base_dir.join("default_voice.wav"),
        };

        let audio_24k = load_reference_audio_24k(&ref_path)?;

        let lang = if CHATTERBOX_AVAILABLE_LANGS.contains(&language.trim()) {
            language.trim()
        } else {
            "ar"
        };
        let chunks = chunk_supertonic_text(text, lang);
        if chunks.is_empty() {
            return Err("يرجى إدخال نص صالح للتحويل إلى صوت".into());
        }

        let mut guard = self
            .loaded
            .lock()
            .map_err(|_| "تعذر قفل محرك Chatterbox".to_string())?;
        let needs_load = guard
            .as_ref()
            .map(|e| e.base_dir != base_dir)
            .unwrap_or(true);
        if needs_load {
            *guard = Some(LoadedChatterbox::load(&base_dir)?);
        }
        let engine = guard.as_mut().ok_or("تعذر تحميل محرك Chatterbox")?;

        // Encode the reference voice prompt ONCE and reuse it across all text chunks.
        let voice_prompt = engine.encode_reference_voice(&audio_24k)?;

        let silence_secs = if sentence_silence.is_finite() {
            sentence_silence.clamp(0.0, 2.0)
        } else {
            0.25
        };
        let silence_samples = (silence_secs * CHATTERBOX_SAMPLE_RATE as f32).round() as usize;

        let mut merged: Vec<f32> = Vec::new();
        for (idx, chunk) in chunks.iter().enumerate() {
            let wav = engine.infer_chunk(chunk, lang, &voice_prompt, exaggeration)?;
            if idx > 0 && silence_samples > 0 && !merged.is_empty() {
                merged.resize(merged.len() + silence_samples, 0.0);
            }
            merged.extend_from_slice(&wav);
        }

        // Apply optional independent speaking rate & pitch shift via WSOLA + cubic resampling.
        merged = apply_speed_and_pitch_wsola(&merged, CHATTERBOX_SAMPLE_RATE, speed, pitch_semitones);

        // Gentle peak guard to prevent clipping
        let peak = merged.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
        if peak > 0.98 {
            let g = 0.95 / peak;
            for x in &mut merged {
                *x *= g;
            }
        }

        Ok((merged, CHATTERBOX_SAMPLE_RATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chatterbox_tokenizer_handles_arabic_language_tag_and_bpe() {
        let json = r#"{
            "added_tokens": [
                {"id": 0, "content": "[STOP]"},
                {"id": 1, "content": "[UNK]"},
                {"id": 2, "content": "[SPACE]"},
                {"id": 255, "content": "[START]"},
                {"id": 607, "content": "[laughter]"},
                {"id": 708, "content": "[en]"},
                {"id": 721, "content": "[ar]"}
            ],
            "model": {
                "unk_token": "[UNK]",
                "vocab": {
                    "م": 100, "ر": 101, "ح": 102, "ب": 103, "ا": 104,
                    "t": 10, "h": 11, "e": 12, "th": 20, "the": 21
                },
                "merges": ["t h", "th e"]
            }
        }"#;
        let parsed: HfTokenizerJson = serde_json::from_str(json).unwrap();
        let tok = ChatterboxTokenizer::from_parsed(parsed);

        let ar_ids = tok.encode("[Scared] مرحبا [Chuckle]", "ar");
        assert_eq!(
            ar_ids,
            vec![
                EXAGGERATION_TOKEN,
                BOS_TOKEN,
                721, // [ar]
                100, 101, 102, 103, 104, // مرحبا
                2,   // [SPACE]
                607, // [laughter]
                EOS_TOKEN,
                START_SPEECH_TOKEN,
                START_SPEECH_TOKEN
            ]
        );

        let en_ids = tok.encode("the", "en");
        assert_eq!(
            en_ids,
            vec![
                EXAGGERATION_TOKEN,
                BOS_TOKEN,
                708, // [en]
                21,  // merged "the"
                EOS_TOKEN,
                START_SPEECH_TOKEN,
                START_SPEECH_TOKEN
            ]
        );
    }

    #[test]
    fn hangul_decomposition_splits_syllables_into_jamo() {
        let out = decompose_korean_hangul("한글");
        assert_eq!(out.chars().count(), 6);
    }
}
