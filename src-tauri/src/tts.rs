//! Local offline neural Text-to-Speech powered by Piper (ONNX VITS).
//!
//! Manages:
//! - One-click download & safe extraction of the official Piper runtime into `<data_dir>/tts/piper`
//!   (with automatic fallback detection of a system `piper` binary on `PATH`)
//! - Curated offline voice catalog (Arabic, English, French) downloaded from `rhasspy/piper-voices`
//! - Local synthesis via Piper CLI (UTF-8 stdin → WAV), with duration-preserving cubic-resampled
//!   pitch shifting and optional post-synthesis Audio Enhancement DSP.

use crate::audio_dsp::{enhance_in_place, EnhanceParams};
use crate::db::TtsAudioVersion;
use crate::tts_berrah::{
    berrah_dir, berrah_voice_catalog, delete_berrah_files, install_berrah_assets,
    is_berrah_installed, BerrahEngine, BERRAH_AVAILABLE_LANGS, BERRAH_ENGINE_ID,
    BERRAH_SAMPLE_RATE,
};
use crate::tts_chatterbox::{
    chatterbox_dir, chatterbox_voice_catalog, delete_chatterbox_files, install_chatterbox_assets,
    is_chatterbox_installed, ChatterboxEngine, CHATTERBOX_AVAILABLE_LANGS, CHATTERBOX_ENGINE_ID,
    CHATTERBOX_SAMPLE_RATE,
};
use crate::tts_kokoro::{
    delete_kokoro_files, install_kokoro_assets, is_kokoro_installed, is_kokoro_voice_ready,
    kokoro_dir, kokoro_voice_catalog, kokoro_voice_path, KokoroEngine, KOKORO_AVAILABLE_LANGS,
    KOKORO_ENGINE_ID, KOKORO_SAMPLE_RATE,
};
use crate::tts_neutts::{
    delete_neutts_files, install_neutts_assets, is_neutts_installed, neutts_dir,
    neutts_voice_catalog, NeuTtsEngine, NEUTTS_AVAILABLE_LANGS, NEUTTS_ENGINE_ID,
    NEUTTS_SAMPLE_RATE,
};
use crate::tts_orpheus::{
    delete_orpheus_files, install_orpheus_assets, is_orpheus_installed, orpheus_dir,
    orpheus_voice_catalog, OrpheusEngine, ORPHEUS_AVAILABLE_LANGS, ORPHEUS_ENGINE_ID,
    ORPHEUS_SAMPLE_RATE,
};
use crate::tts_pocket::{
    delete_pocket_files, install_pocket_assets, is_pocket_installed, pocket_dir,
    pocket_voice_catalog, PocketEngine, POCKET_AVAILABLE_LANGS, POCKET_ENGINE_ID,
    POCKET_SAMPLE_RATE,
};
use crate::tts_qwen3::{
    delete_qwen3_files, install_qwen3_assets, is_qwen3_installed, qwen3_dir, qwen3_voice_catalog,
    Qwen3Engine, QWEN3_AVAILABLE_LANGS, QWEN3_ENGINE_ID, QWEN3_SAMPLE_RATE,
};
use crate::tts_supertonic::{
    delete_supertonic_files, install_supertonic3_assets, is_supertonic_installed,
    is_supertonic_voice_ready, supertonic_dir, supertonic_style_path, supertonic_voice_catalog,
    SupertonicEngine, SUPERTONIC_AVAILABLE_LANGS, SUPERTONIC_ENGINE_ID,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const PIPER_RUNTIME_ID: &str = "piper-runtime";
const PIPER_RELEASE_TAG: &str = "2023.11.14-2";
const MAX_TTS_TEXT_CHARS: usize = 50_000;

/// Known bracketed emotion/vocal-cue tags offered by the Voiceover Studio dropdown
/// (matched ASCII case-insensitively).
pub(crate) const KNOWN_EMOTION_TAGS: &[&str] = &[
    "[whispering]",
    "[whisper]",
    "[scared]",
    "[fearful]",
    "[happy]",
    "[sad]",
    "[angry]",
    "[excited]",
    "[calm]",
    "[neutral]",
    "[surprised]",
    "[disgusted]",
    "[sarcastic]",
    "[shouting]",
    "[laughter]",
    "[laugh]",
    "[chuckle]",
    "[sigh]",
    "[gasp]",
    "[breath]",
    "[cough]",
    "[yawn]",
];

/// Case-insensitively replace or remove known bracketed `[Tag]` directives while
/// collapsing duplicate horizontal spaces (preserving newlines).
pub(crate) fn map_known_emotion_tags<F>(text: &str, mut mapper: F) -> String
where
    F: FnMut(&str) -> Option<&str>,
{
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(rel_end) = text[i..].find(']') {
                let tag_end = i + rel_end + 1;
                let candidate = &text[i..tag_end];
                if candidate.is_ascii() {
                    let lower = candidate.to_ascii_lowercase();
                    if KNOWN_EMOTION_TAGS.contains(&lower.as_str()) {
                        if let Some(rep) = mapper(lower.as_str()) {
                            out.push_str(rep);
                        } else if out.ends_with(' ')
                            && text[tag_end..].starts_with(' ')
                        {
                            // Collapse double space left by a stripped tag
                            i = tag_end + 1;
                            continue;
                        }
                        i = tag_end;
                        continue;
                    }
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out.trim().to_string()
}

/// Remove all known UI emotion/vocal tags (`[Whispering]`, `[Scared]`, etc.)
/// for engines that do not support inline paralinguistic directives.
pub(crate) fn strip_known_emotion_tags(text: &str) -> String {
    map_known_emotion_tags(text, |_| None)
}

fn apply_hidden_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoiceEntry {
    pub id: String,
    pub engine_id: String, // supertonic | piper | chatterbox | qwen3 | kokoro | pocket
    pub name_en: String,
    pub name_ar: String,
    pub language_code: String, // ar | en | fr
    pub language_label_en: String,
    pub language_label_ar: String,
    pub gender: String, // male | female
    pub quality: String, // low | medium | studio
    pub onnx_filename: String,
    pub config_filename: String,
    pub onnx_url: String,
    pub config_url: String,
    pub estimated_mb: u64,
    pub sample_rate: u32,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoiceStatus {
    #[serde(flatten)]
    pub entry: TtsVoiceEntry,
    pub downloaded: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsEngineStatus {
    pub id: String,
    pub name_en: String,
    pub name_ar: String,
    pub tagline_en: String,
    pub tagline_ar: String,
    pub supports_arabic: bool,
    pub supports_dialects: bool,
    pub supports_voice_cloning: bool,
    pub available: bool,
    pub installed: bool,
    pub estimated_mb: u64,
    pub sample_rate: u32,
    pub languages: Vec<String>,
    pub status_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsRuntimeStatus {
    pub installed: bool,
    pub managed: bool,
    pub binary_path: Option<String>,
    pub version: String,
    pub supported_platform: bool,
    pub estimated_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsCatalogResponse {
    pub engines: Vec<TtsEngineStatus>,
    pub runtime: TtsRuntimeStatus,
    pub voices: Vec<TtsVoiceStatus>,
    pub has_any_voice: bool,
    pub tts_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsDownloadEvent {
    pub item_id: String,
    pub phase: String, // starting | downloading | extracting | completed | cancelled | error
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsSynthesizeOptions {
    pub text: String,
    #[serde(default)]
    pub engine_id: Option<String>,
    pub voice_id: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default)]
    pub pitch_semitones: f32,
    #[serde(default = "default_noise_scale")]
    pub noise_scale: f32,
    #[serde(default = "default_quality_steps")]
    pub quality_steps: usize,
    #[serde(default = "default_sentence_silence")]
    pub sentence_silence: f32,
    #[serde(default)]
    pub reference_audio_path: Option<String>,
    #[serde(default)]
    pub emotion: Option<String>,
    #[serde(default)]
    pub enhance: Option<EnhanceParams>,
}

fn default_language() -> String {
    "ar".to_string()
}
fn default_speed() -> f32 {
    1.0
}
fn default_noise_scale() -> f32 {
    0.667
}
fn default_quality_steps() -> usize {
    8
}
fn default_sentence_silence() -> f32 {
    0.25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsSynthesizeResult {
    pub output_path: String,
    pub media_url: Option<String>,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f64,
    pub elapsed_ms: u64,
    pub enhanced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<TtsAudioVersion>,
}

// -----------------------------------------------------------------------------
// Official Piper Runtime & Voice Catalog
// -----------------------------------------------------------------------------

struct RuntimeAssetInfo {
    url: String,
    is_zip: bool,
    estimated_mb: u64,
}

fn platform_runtime_asset() -> Option<RuntimeAssetInfo> {
    let base = format!(
        "https://github.com/rhasspy/piper/releases/download/{PIPER_RELEASE_TAG}"
    );
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return Some(RuntimeAssetInfo {
        url: format!("{base}/piper_linux_x86_64.tar.gz"),
        is_zip: false,
        estimated_mb: 24,
    });

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return Some(RuntimeAssetInfo {
        url: format!("{base}/piper_linux_aarch64.tar.gz"),
        is_zip: false,
        estimated_mb: 24,
    });

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    return Some(RuntimeAssetInfo {
        url: format!("{base}/piper_windows_amd64.zip"),
        is_zip: true,
        estimated_mb: 26,
    });

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return Some(RuntimeAssetInfo {
        url: format!("{base}/piper_macos_aarch64.tar.gz"),
        is_zip: false,
        estimated_mb: 20,
    });

    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return Some(RuntimeAssetInfo {
        url: format!("{base}/piper_macos_x64.tar.gz"),
        is_zip: false,
        estimated_mb: 20,
    });

    #[allow(unreachable_code)]
    None
}

pub fn voice_catalog() -> Vec<TtsVoiceEntry> {
    const BASE: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/main";
    let mut all = supertonic_voice_catalog();
    all.extend(berrah_voice_catalog());
    all.extend(chatterbox_voice_catalog());
    all.extend(qwen3_voice_catalog());
    all.extend(kokoro_voice_catalog());
    all.extend(pocket_voice_catalog());
    all.extend(orpheus_voice_catalog());
    all.extend(neutts_voice_catalog());
    all.extend([
        TtsVoiceEntry {
            id: "ar_JO-kareem-medium".into(),
            engine_id: "piper".into(),
            name_en: "Kareem — Arabic (Medium)".into(),
            name_ar: "كريم — عربي (جودة متوسطة)".into(),
            language_code: "ar".into(),
            language_label_en: "Arabic".into(),
            language_label_ar: "العربية".into(),
            gender: "male".into(),
            quality: "medium".into(),
            onnx_filename: "ar_JO-kareem-medium.onnx".into(),
            config_filename: "ar_JO-kareem-medium.onnx.json".into(),
            onnx_url: format!("{BASE}/ar/ar_JO/kareem/medium/ar_JO-kareem-medium.onnx"),
            config_url: format!("{BASE}/ar/ar_JO/kareem/medium/ar_JO-kareem-medium.onnx.json"),
            estimated_mb: 63,
            sample_rate: 22050,
            recommended: false,
        },
        TtsVoiceEntry {
            id: "ar_JO-kareem-low".into(),
            engine_id: "piper".into(),
            name_en: "Kareem — Arabic (Fast / Low)".into(),
            name_ar: "كريم — عربي (سريع / خفيف)".into(),
            language_code: "ar".into(),
            language_label_en: "Arabic".into(),
            language_label_ar: "العربية".into(),
            gender: "male".into(),
            quality: "low".into(),
            onnx_filename: "ar_JO-kareem-low.onnx".into(),
            config_filename: "ar_JO-kareem-low.onnx.json".into(),
            onnx_url: format!("{BASE}/ar/ar_JO/kareem/low/ar_JO-kareem-low.onnx"),
            config_url: format!("{BASE}/ar/ar_JO/kareem/low/ar_JO-kareem-low.onnx.json"),
            estimated_mb: 63,
            sample_rate: 16000,
            recommended: false,
        },
        TtsVoiceEntry {
            id: "en_US-lessac-medium".into(),
            engine_id: "piper".into(),
            name_en: "Lessac — English US (Female)".into(),
            name_ar: "ليساك — إنجليزي أمريكي (أنثى)".into(),
            language_code: "en".into(),
            language_label_en: "English (US)".into(),
            language_label_ar: "إنجليزي أمريكي".into(),
            gender: "female".into(),
            quality: "medium".into(),
            onnx_filename: "en_US-lessac-medium.onnx".into(),
            config_filename: "en_US-lessac-medium.onnx.json".into(),
            onnx_url: format!("{BASE}/en/en_US/lessac/medium/en_US-lessac-medium.onnx"),
            config_url: format!("{BASE}/en/en_US/lessac/medium/en_US-lessac-medium.onnx.json"),
            estimated_mb: 63,
            sample_rate: 22050,
            recommended: false,
        },
        TtsVoiceEntry {
            id: "en_US-ryan-medium".into(),
            engine_id: "piper".into(),
            name_en: "Ryan — English US (Male)".into(),
            name_ar: "رايان — إنجليزي أمريكي (ذكر)".into(),
            language_code: "en".into(),
            language_label_en: "English (US)".into(),
            language_label_ar: "إنجليزي أمريكي".into(),
            gender: "male".into(),
            quality: "medium".into(),
            onnx_filename: "en_US-ryan-medium.onnx".into(),
            config_filename: "en_US-ryan-medium.onnx.json".into(),
            onnx_url: format!("{BASE}/en/en_US/ryan/medium/en_US-ryan-medium.onnx"),
            config_url: format!("{BASE}/en/en_US/ryan/medium/en_US-ryan-medium.onnx.json"),
            estimated_mb: 63,
            sample_rate: 22050,
            recommended: false,
        },
        TtsVoiceEntry {
            id: "en_US-amy-medium".into(),
            engine_id: "piper".into(),
            name_en: "Amy — English US (Female)".into(),
            name_ar: "إيمي — إنجليزي أمريكي (أنثى)".into(),
            language_code: "en".into(),
            language_label_en: "English (US)".into(),
            language_label_ar: "إنجليزي أمريكي".into(),
            gender: "female".into(),
            quality: "medium".into(),
            onnx_filename: "en_US-amy-medium.onnx".into(),
            config_filename: "en_US-amy-medium.onnx.json".into(),
            onnx_url: format!("{BASE}/en/en_US/amy/medium/en_US-amy-medium.onnx"),
            config_url: format!("{BASE}/en/en_US/amy/medium/en_US-amy-medium.onnx.json"),
            estimated_mb: 63,
            sample_rate: 22050,
            recommended: false,
        },
        TtsVoiceEntry {
            id: "en_GB-alan-medium".into(),
            engine_id: "piper".into(),
            name_en: "Alan — English UK (Male)".into(),
            name_ar: "آلان — إنجليزي بريطاني (ذكر)".into(),
            language_code: "en".into(),
            language_label_en: "English (UK)".into(),
            language_label_ar: "إنجليزي بريطاني".into(),
            gender: "male".into(),
            quality: "medium".into(),
            onnx_filename: "en_GB-alan-medium.onnx".into(),
            config_filename: "en_GB-alan-medium.onnx.json".into(),
            onnx_url: format!("{BASE}/en/en_GB/alan/medium/en_GB-alan-medium.onnx"),
            config_url: format!("{BASE}/en/en_GB/alan/medium/en_GB-alan-medium.onnx.json"),
            estimated_mb: 63,
            sample_rate: 22050,
            recommended: false,
        },
        TtsVoiceEntry {
            id: "fr_FR-siwis-medium".into(),
            engine_id: "piper".into(),
            name_en: "Siwis — French (Female)".into(),
            name_ar: "سيويس — فرنسي (أنثى)".into(),
            language_code: "fr".into(),
            language_label_en: "French".into(),
            language_label_ar: "الفرنسية".into(),
            gender: "female".into(),
            quality: "medium".into(),
            onnx_filename: "fr_FR-siwis-medium.onnx".into(),
            config_filename: "fr_FR-siwis-medium.onnx.json".into(),
            onnx_url: format!("{BASE}/fr/fr_FR/siwis/medium/fr_FR-siwis-medium.onnx"),
            config_url: format!("{BASE}/fr/fr_FR/siwis/medium/fr_FR-siwis-medium.onnx.json"),
            estimated_mb: 63,
            sample_rate: 22050,
            recommended: false,
        },
    ]);
    all
}

pub fn find_voice_entry(voice_id: &str) -> Option<TtsVoiceEntry> {
    voice_catalog().into_iter().find(|v| v.id == voice_id)
}

pub fn piper_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("piper")
}

pub fn voices_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("voices")
}

pub fn previews_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("previews")
}

pub fn takes_root_dir(tts_dir: &Path) -> PathBuf {
    tts_dir.join("takes")
}

/// Safe persistent per-project directory for generated audio versions (takes).
pub fn takes_dir(tts_dir: &Path, project_id: &str) -> PathBuf {
    let safe_id: String = project_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let folder = if safe_id.is_empty() {
        "default".to_string()
    } else {
        safe_id
    };
    takes_root_dir(tts_dir).join(folder)
}

fn managed_piper_binary(tts_dir: &Path) -> PathBuf {
    #[cfg(windows)]
    let name = "piper.exe";
    #[cfg(not(windows))]
    let name = "piper";
    piper_dir(tts_dir).join(name)
}

fn find_system_piper() -> Option<PathBuf> {
    #[cfg(windows)]
    let name = "piper.exe";
    #[cfg(not(windows))]
    let name = "piper";

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn resolve_piper_binary(tts_dir: &Path) -> Option<(PathBuf, bool)> {
    let managed = managed_piper_binary(tts_dir);
    if managed.is_file() {
        return Some((managed, true));
    }
    find_system_piper().map(|p| (p, false))
}

pub fn voice_files(tts_dir: &Path, entry: &TtsVoiceEntry) -> (PathBuf, PathBuf) {
    let dir = voices_dir(tts_dir);
    (dir.join(&entry.onnx_filename), dir.join(&entry.config_filename))
}

pub fn inspect_tts_catalog(tts_dir: &Path) -> TtsCatalogResponse {
    let _ = std::fs::create_dir_all(voices_dir(tts_dir));
    let _ = std::fs::create_dir_all(previews_dir(tts_dir));

    let asset = platform_runtime_asset();
    let (piper_installed, piper_managed, piper_binary_path) = match resolve_piper_binary(tts_dir) {
        Some((p, is_managed)) => (true, is_managed, Some(p.to_string_lossy().to_string())),
        None => (false, false, None),
    };
    let supertonic_installed = is_supertonic_installed(tts_dir);
    let berrah_installed = is_berrah_installed(tts_dir);
    let chatterbox_installed = is_chatterbox_installed(tts_dir);
    let qwen3_installed = is_qwen3_installed(tts_dir);
    let kokoro_installed = is_kokoro_installed(tts_dir);
    let pocket_installed = is_pocket_installed(tts_dir);
    let orpheus_installed = is_orpheus_installed(tts_dir);
    let neutts_installed = is_neutts_installed(tts_dir);

    let engines = vec![
        TtsEngineStatus {
            id: SUPERTONIC_ENGINE_ID.into(),
            name_en: "Supertonic 3 (99M ONNX)".into(),
            name_ar: "Supertonic 3 (99M ONNX)".into(),
            tagline_en: "44.1 kHz studio quality · Native Arabic + 30 languages · 10 voices · Fast CPU".into(),
            tagline_ar: "جودة استوديو 44.1 kHz · عربي أصلي + 30 لغة · 10 أصوات · سريع على CPU".into(),
            supports_arabic: true,
            supports_dialects: false,
            supports_voice_cloning: false,
            available: true,
            installed: supertonic_installed,
            estimated_mb: 401,
            sample_rate: 44_100,
            languages: SUPERTONIC_AVAILABLE_LANGS
                .iter()
                .filter(|&&l| l != "na")
                .map(|s| s.to_string())
                .collect(),
            status_note: if supertonic_installed {
                Some(supertonic_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: BERRAH_ENGINE_ID.into(),
            name_en: "Berrah — Moroccan Darija (VoxCPM2 2B)".into(),
            name_ar: "برّاح — الدارجة المغربية (VoxCPM2 2B)".into(),
            tagline_en: "48 kHz Moroccan Darija + French code-switching · Zero-shot voice cloning & tone control".into(),
            tagline_ar: "جودة استوديو 48 kHz للدارجة المغربية مع الفرنسية · استنساخ صوتي وتحكم بالنبرة".into(),
            supports_arabic: true,
            supports_dialects: true,
            supports_voice_cloning: true,
            available: true,
            installed: berrah_installed,
            estimated_mb: 9099,
            sample_rate: BERRAH_SAMPLE_RATE,
            languages: BERRAH_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if berrah_installed {
                Some(berrah_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: CHATTERBOX_ENGINE_ID.into(),
            name_en: "Chatterbox Multilingual (0.5B Q4)".into(),
            name_ar: "Chatterbox متعدد اللغات (0.5B Q4)".into(),
            tagline_en: "24 kHz Arabic & dialect zero-shot voice cloning + emotion control".into(),
            tagline_ar: "عربي واستنساخ أي صوت أو لهجة من عينة صوتية + تحكم بالتعبير (24 kHz)".into(),
            supports_arabic: true,
            supports_dialects: true,
            supports_voice_cloning: true,
            available: true,
            installed: chatterbox_installed,
            estimated_mb: 1556,
            sample_rate: CHATTERBOX_SAMPLE_RATE,
            languages: CHATTERBOX_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if chatterbox_installed {
                Some(chatterbox_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: QWEN3_ENGINE_ID.into(),
            name_en: "Qwen3-TTS 0.6B (Q4 ONNX)".into(),
            name_ar: "Qwen3-TTS 0.6B (متعدد اللغات)".into(),
            tagline_en: "24 kHz 12Hz neural codec · 7 studio voices · 10 languages (EN/FR/DE/ES/ZH/JA/KO)".into(),
            tagline_ar: "جودة 24 kHz · 7 أصوات استوديو · 10 لغات عالمية (إنجليزي/فرنسي/إسباني/آسيوي)".into(),
            supports_arabic: false,
            supports_dialects: false,
            supports_voice_cloning: false,
            available: true,
            installed: qwen3_installed,
            estimated_mb: 856,
            sample_rate: QWEN3_SAMPLE_RATE,
            languages: QWEN3_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if qwen3_installed {
                Some(qwen3_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: KOKORO_ENGINE_ID.into(),
            name_en: "Kokoro-82M (Q8 ONNX)".into(),
            name_ar: "Kokoro-82M (إنجليزي/فرنسي/إسباني)".into(),
            tagline_en: "Ultra-natural 24 kHz StyleTTS2 · 12 voices · EN/FR/ES/IT/PT · Fast CPU".into(),
            tagline_ar: "طبيعي وسريع جداً (99 MB) · 12 صوتاً · إنجليزي/فرنسي/إسباني/إيطالي/برتغالي".into(),
            supports_arabic: false,
            supports_dialects: false,
            supports_voice_cloning: false,
            available: true,
            installed: kokoro_installed,
            estimated_mb: 99,
            sample_rate: KOKORO_SAMPLE_RATE,
            languages: KOKORO_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if kokoro_installed {
                Some(kokoro_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: POCKET_ENGINE_ID.into(),
            name_en: "Kyutai Pocket TTS (100M INT8)".into(),
            name_ar: "Kyutai Pocket TTS (استنساخ صوتي خفيف)".into(),
            tagline_en: "100M fast CPU zero-shot voice cloning · 24 kHz English (147 MB)".into(),
            tagline_ar: "استنساخ صوتي فوري وخفيف على CPU للإنجليزية (147 MB · 24 kHz)".into(),
            supports_arabic: false,
            supports_dialects: false,
            supports_voice_cloning: true,
            available: true,
            installed: pocket_installed,
            estimated_mb: 147,
            sample_rate: POCKET_SAMPLE_RATE,
            languages: POCKET_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if pocket_installed {
                Some(pocket_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: ORPHEUS_ENGINE_ID.into(),
            name_en: "Orpheus 3B (Q4 ONNX)".into(),
            name_ar: "Orpheus 3B (تعبيري فائق)".into(),
            tagline_en: "Llama 3.2 3B + SNAC 24 kHz · 8 expressive English voices · <laugh>/<sigh> tags".into(),
            tagline_ar: "Llama 3.2 3B مع SNAC 24 kHz · 8 أصوات إنجليزية تعبيرية ووسوم ضحك وتنهد".into(),
            supports_arabic: false,
            supports_dialects: false,
            supports_voice_cloning: false,
            available: true,
            installed: orpheus_installed,
            estimated_mb: 3076,
            sample_rate: ORPHEUS_SAMPLE_RATE,
            languages: ORPHEUS_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if orpheus_installed {
                Some(orpheus_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: NEUTTS_ENGINE_ID.into(),
            name_en: "NeuTTS-2E (Emotional INT8)".into(),
            name_ar: "NeuTTS-2E (مشاعر تفاعلية)".into(),
            tagline_en: "236M fast CPU emotional English · 4 voices · 7 emotions · NeuCodec 24 kHz (508 MB)".into(),
            tagline_ar: "سريع وخفيف على CPU · 4 أصوات إنجليزية مع 7 مشاعر (سعيد/حزين/غاضب...) · 508 MB".into(),
            supports_arabic: false,
            supports_dialects: false,
            supports_voice_cloning: false,
            available: true,
            installed: neutts_installed,
            estimated_mb: 508,
            sample_rate: NEUTTS_SAMPLE_RATE,
            languages: NEUTTS_AVAILABLE_LANGS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            status_note: if neutts_installed {
                Some(neutts_dir(tts_dir).to_string_lossy().to_string())
            } else {
                None
            },
        },
        TtsEngineStatus {
            id: "piper".into(),
            name_en: "Piper VITS (Legacy Lite)".into(),
            name_ar: "Piper VITS (خفيف / احتياطي)".into(),
            tagline_en: "Ultra-fast VITS ONNX · Basic Arabic + EN/FR".into(),
            tagline_ar: "سريع وخفيف جداً · عربي أساسي + إنجليزي وفرنسي".into(),
            supports_arabic: true,
            supports_dialects: false,
            supports_voice_cloning: false,
            available: true,
            installed: piper_installed,
            estimated_mb: asset.as_ref().map(|a| a.estimated_mb).unwrap_or(24),
            sample_rate: 22_050,
            languages: vec!["ar".into(), "en".into(), "fr".into()],
            status_note: piper_binary_path.clone(),
        },
    ];

    let runtime = TtsRuntimeStatus {
        installed: piper_installed,
        managed: piper_managed,
        binary_path: piper_binary_path,
        version: PIPER_RELEASE_TAG.to_string(),
        supported_platform: asset.is_some(),
        estimated_mb: asset.map(|a| a.estimated_mb).unwrap_or(25),
    };

    let voices: Vec<TtsVoiceStatus> = voice_catalog()
        .into_iter()
        .map(|entry| {
            if entry.engine_id == SUPERTONIC_ENGINE_ID {
                let downloaded = is_supertonic_voice_ready(tts_dir, &entry.onnx_filename);
                let size_bytes = std::fs::metadata(supertonic_style_path(tts_dir, &entry.onnx_filename))
                    .map(|m| m.len())
                    .unwrap_or(0);
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == BERRAH_ENGINE_ID {
                let downloaded = berrah_installed;
                let size_bytes = if downloaded {
                    std::fs::metadata(berrah_dir(tts_dir).join("model.safetensors"))
                        .map(|m| m.len())
                        .unwrap_or(0)
                } else {
                    0
                };
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == CHATTERBOX_ENGINE_ID {
                let downloaded = chatterbox_installed;
                let size_bytes = if downloaded {
                    std::fs::metadata(chatterbox_dir(tts_dir).join("default_voice.wav"))
                        .map(|m| m.len())
                        .unwrap_or(0)
                } else {
                    0
                };
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == KOKORO_ENGINE_ID {
                let downloaded = is_kokoro_voice_ready(tts_dir, &entry.onnx_filename);
                let size_bytes =
                    std::fs::metadata(kokoro_voice_path(tts_dir, &entry.onnx_filename))
                        .map(|m| m.len())
                        .unwrap_or(0);
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == POCKET_ENGINE_ID {
                let downloaded = pocket_installed;
                let size_bytes = if downloaded {
                    std::fs::metadata(pocket_dir(tts_dir).join("reference_sample.wav"))
                        .map(|m| m.len())
                        .unwrap_or(0)
                } else {
                    0
                };
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == QWEN3_ENGINE_ID {
                let downloaded = qwen3_installed;
                let size_bytes = if downloaded {
                    std::fs::metadata(qwen3_dir(tts_dir).join("talker_q8.onnx"))
                        .map(|m| m.len())
                        .unwrap_or(0)
                } else {
                    0
                };
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == ORPHEUS_ENGINE_ID {
                let downloaded = orpheus_installed;
                let size_bytes = if downloaded {
                    std::fs::metadata(orpheus_dir(tts_dir).join("onnx/model.onnx.data"))
                        .map(|m| m.len())
                        .unwrap_or(0)
                } else {
                    0
                };
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else if entry.engine_id == NEUTTS_ENGINE_ID {
                let downloaded = neutts_installed;
                let size_bytes = if downloaded {
                    std::fs::metadata(neutts_dir(tts_dir).join("model_int8.onnx"))
                        .map(|m| m.len())
                        .unwrap_or(0)
                } else {
                    0
                };
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            } else {
                let (onnx, cfg) = voice_files(tts_dir, &entry);
                let onnx_meta = std::fs::metadata(&onnx).ok();
                let cfg_meta = std::fs::metadata(&cfg).ok();
                let downloaded = onnx_meta.as_ref().is_some_and(|m| m.is_file() && m.len() > 1024)
                    && cfg_meta.as_ref().is_some_and(|m| m.is_file() && m.len() > 16);
                let size_bytes = onnx_meta.map(|m| m.len()).unwrap_or(0)
                    + cfg_meta.map(|m| m.len()).unwrap_or(0);
                TtsVoiceStatus {
                    entry,
                    downloaded,
                    size_bytes,
                }
            }
        })
        .collect();

    let has_any_voice = voices.iter().any(|v| v.downloaded);

    TtsCatalogResponse {
        engines,
        runtime,
        voices,
        has_any_voice,
        tts_dir: tts_dir.to_string_lossy().to_string(),
    }
}

pub fn cleanup_stale_previews(tts_dir: &Path, keep_latest: usize) {
    let dir = previews_dir(tts_dir);
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let modified = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((p, modified))
        })
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (old, _) in files.into_iter().skip(keep_latest) {
        let _ = std::fs::remove_file(old);
    }
}

// -----------------------------------------------------------------------------
// Safe Archive Extraction (tar.gz / zip)
// -----------------------------------------------------------------------------

fn sanitize_archive_rel_path(rel: &Path) -> Option<PathBuf> {
    let mut clean = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    Some(clean)
}

fn strip_leading_piper_component(rel: &Path, is_dir: bool) -> Option<PathBuf> {
    let mut comps = rel.components();
    if let Some(Component::Normal(first)) = comps.next() {
        if first == "piper" {
            let rest: PathBuf = comps.collect();
            if rest.as_os_str().is_empty() {
                // Skip top-level `piper/` directory wrapper, but keep a root-level `piper` file.
                return if is_dir { None } else { Some(rel.to_path_buf()) };
            }
            return Some(rest);
        }
    }
    Some(rel.to_path_buf())
}

fn extract_tar_gz(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let gz = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(gz);
    archive.set_preserve_permissions(true);

    for entry_res in archive.entries().map_err(|e| format!("فشل قراءة أرشيف Piper: {e}"))? {
        let mut entry = entry_res.map_err(|e| format!("ملف تالف في أرشيف Piper: {e}"))?;
        let etype = entry.header().entry_type();
        let raw_path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let Some(safe_rel) = sanitize_archive_rel_path(&raw_path) else {
            continue;
        };
        let Some(stripped) = strip_leading_piper_component(&safe_rel, etype.is_dir()) else {
            continue;
        };
        let out_path = dest_dir.join(&stripped);

        if etype.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else if etype.is_file() {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(mode) = entry.header().mode() {
                    let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(mode));
                }
            }
        } else if etype.is_symlink() {
            #[cfg(unix)]
            if let Ok(Some(target)) = entry.link_name() {
                let target_path = target.into_owned();
                if !target_path.is_absolute()
                    && !target_path
                        .components()
                        .any(|c| matches!(c, Component::ParentDir))
                {
                    if let Some(parent) = out_path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::remove_file(&out_path);
                    let _ = std::os::unix::fs::symlink(&target_path, &out_path);
                }
            }
        }
    }
    Ok(())
}

fn extract_zip(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("فشل فتح ملف ZIP لـ Piper: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(raw_rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let Some(safe_rel) = sanitize_archive_rel_path(&raw_rel) else {
            continue;
        };
        let Some(stripped) = strip_leading_piper_component(&safe_rel, entry.is_dir()) else {
            continue;
        };
        let out_path = dest_dir.join(&stripped);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// Download Manager (Piper Runtime + Voices)
// -----------------------------------------------------------------------------

pub struct TtsDownloadManager {
    active: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Default for TtsDownloadManager {
    fn default() -> Self {
        Self {
            active: Mutex::new(HashMap::new()),
        }
    }
}

impl TtsDownloadManager {
    pub fn cancel(&self, item_id: &str) -> bool {
        if let Ok(map) = self.active.lock() {
            if let Some(flag) = map.get(item_id) {
                flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub async fn install_engine(
        &self,
        engine_id: &str,
        tts_dir: &Path,
        on_event: Channel<TtsDownloadEvent>,
    ) -> Result<PathBuf, String> {
        match engine_id {
            SUPERTONIC_ENGINE_ID => {
                if is_supertonic_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: SUPERTONIC_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Supertonic 3 مثبت بالفعل".into()),
                    });
                    return Ok(supertonic_dir(tts_dir));
                }
                let cancel_flag = self.register_active(SUPERTONIC_ENGINE_ID)?;
                let res = install_supertonic3_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(SUPERTONIC_ENGINE_ID);
                res
            }
            BERRAH_ENGINE_ID => {
                if is_berrah_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: BERRAH_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Berrah مثبت بالفعل".into()),
                    });
                    return Ok(berrah_dir(tts_dir));
                }
                let cancel_flag = self.register_active(BERRAH_ENGINE_ID)?;
                let res = install_berrah_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(BERRAH_ENGINE_ID);
                res.map(|()| berrah_dir(tts_dir))
            }
            CHATTERBOX_ENGINE_ID => {
                if is_chatterbox_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: CHATTERBOX_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Chatterbox Multilingual مثبت بالفعل".into()),
                    });
                    return Ok(chatterbox_dir(tts_dir));
                }
                let cancel_flag = self.register_active(CHATTERBOX_ENGINE_ID)?;
                let res = install_chatterbox_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(CHATTERBOX_ENGINE_ID);
                res
            }
            KOKORO_ENGINE_ID => {
                if is_kokoro_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: KOKORO_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Kokoro-82M مثبت بالفعل".into()),
                    });
                    return Ok(kokoro_dir(tts_dir));
                }
                let cancel_flag = self.register_active(KOKORO_ENGINE_ID)?;
                let res = install_kokoro_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(KOKORO_ENGINE_ID);
                res.map(|()| kokoro_dir(tts_dir))
            }
            POCKET_ENGINE_ID => {
                if is_pocket_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: POCKET_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Kyutai Pocket TTS مثبت بالفعل".into()),
                    });
                    return Ok(pocket_dir(tts_dir));
                }
                let cancel_flag = self.register_active(POCKET_ENGINE_ID)?;
                let res = install_pocket_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(POCKET_ENGINE_ID);
                res.map(|()| pocket_dir(tts_dir))
            }
            QWEN3_ENGINE_ID => {
                if is_qwen3_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: QWEN3_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Qwen3-TTS مثبت بالفعل".into()),
                    });
                    return Ok(qwen3_dir(tts_dir));
                }
                let cancel_flag = self.register_active(QWEN3_ENGINE_ID)?;
                let res = install_qwen3_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(QWEN3_ENGINE_ID);
                res.map(|()| qwen3_dir(tts_dir))
            }
            ORPHEUS_ENGINE_ID => {
                if is_orpheus_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: ORPHEUS_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك Orpheus 3B مثبت بالفعل".into()),
                    });
                    return Ok(orpheus_dir(tts_dir));
                }
                let cancel_flag = self.register_active(ORPHEUS_ENGINE_ID)?;
                let res = install_orpheus_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(ORPHEUS_ENGINE_ID);
                res.map(|()| orpheus_dir(tts_dir))
            }
            NEUTTS_ENGINE_ID => {
                if is_neutts_installed(tts_dir) {
                    let _ = on_event.send(TtsDownloadEvent {
                        item_id: NEUTTS_ENGINE_ID.into(),
                        phase: "completed".into(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        percent: 100.0,
                        speed_bps: 0.0,
                        eta_secs: Some(0.0),
                        message: Some("محرك NeuTTS-2E مثبت بالفعل".into()),
                    });
                    return Ok(neutts_dir(tts_dir));
                }
                let cancel_flag = self.register_active(NEUTTS_ENGINE_ID)?;
                let res = install_neutts_assets(tts_dir, &cancel_flag, &on_event).await;
                self.unregister_active(NEUTTS_ENGINE_ID);
                res.map(|()| neutts_dir(tts_dir))
            }
            "piper" | PIPER_RUNTIME_ID => self.install_runtime(tts_dir, on_event).await,
            other => Err(format!("محرك غير معروف: «{other}»")),
        }
    }

    pub async fn install_runtime(
        &self,
        tts_dir: &Path,
        on_event: Channel<TtsDownloadEvent>,
    ) -> Result<PathBuf, String> {
        let managed_bin = managed_piper_binary(tts_dir);
        if managed_bin.is_file() {
            let _ = on_event.send(TtsDownloadEvent {
                item_id: PIPER_RUNTIME_ID.into(),
                phase: "completed".into(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percent: 100.0,
                speed_bps: 0.0,
                eta_secs: Some(0.0),
                message: Some("محرك Piper مثبت بالفعل".into()),
            });
            return Ok(managed_bin);
        }

        let asset = platform_runtime_asset()
            .ok_or_else(|| "هذه المنصة غير مدعومة لتثبيت Piper التلقائي؛ يرجى تثبيت piper يدوياً في PATH".to_string())?;

        let cancel_flag = self.register_active(PIPER_RUNTIME_ID)?;
        let res = self
            .install_runtime_inner(tts_dir, &asset, &cancel_flag, &on_event)
            .await;
        self.unregister_active(PIPER_RUNTIME_ID);
        res
    }

    pub async fn download_voice(
        &self,
        voice_id: &str,
        tts_dir: &Path,
        on_event: Channel<TtsDownloadEvent>,
    ) -> Result<PathBuf, String> {
        let entry =
            find_voice_entry(voice_id).ok_or_else(|| format!("صوت غير معروف: {voice_id}"))?;
        let vdir = voices_dir(tts_dir);
        let _ = std::fs::create_dir_all(&vdir);
        let (onnx_dest, cfg_dest) = voice_files(tts_dir, &entry);

        if onnx_dest.is_file()
            && cfg_dest.is_file()
            && std::fs::metadata(&onnx_dest).map(|m| m.len()).unwrap_or(0) > 1024
        {
            let size = std::fs::metadata(&onnx_dest).map(|m| m.len()).unwrap_or(0);
            let _ = on_event.send(TtsDownloadEvent {
                item_id: voice_id.into(),
                phase: "completed".into(),
                downloaded_bytes: size,
                total_bytes: size,
                percent: 100.0,
                speed_bps: 0.0,
                eta_secs: Some(0.0),
                message: Some("الصوت محمّل بالفعل".into()),
            });
            return Ok(onnx_dest);
        }

        let cancel_flag = self.register_active(voice_id)?;
        let res = self
            .download_voice_inner(&entry, &onnx_dest, &cfg_dest, &cancel_flag, &on_event)
            .await;
        self.unregister_active(voice_id);
        res
    }

    fn register_active(&self, item_id: &str) -> Result<Arc<AtomicBool>, String> {
        let flag = Arc::new(AtomicBool::new(false));
        let mut map = self.active.lock().map_err(|e| e.to_string())?;
        if map.contains_key(item_id) {
            return Err("جاري التحميل بالفعل".into());
        }
        map.insert(item_id.to_string(), Arc::clone(&flag));
        Ok(flag)
    }

    fn unregister_active(&self, item_id: &str) {
        if let Ok(mut map) = self.active.lock() {
            map.remove(item_id);
        }
    }

    async fn install_runtime_inner(
        &self,
        tts_dir: &Path,
        asset: &RuntimeAssetInfo,
        cancel_flag: &AtomicBool,
        on_event: &Channel<TtsDownloadEvent>,
    ) -> Result<PathBuf, String> {
        let _ = tokio::fs::create_dir_all(tts_dir).await;
        let archive_ext = if asset.is_zip { "zip" } else { "tar.gz" };
        let archive_path = tts_dir.join(format!("piper_runtime.{archive_ext}.part"));

        let downloaded = stream_download_file(
            PIPER_RUNTIME_ID,
            &asset.url,
            &archive_path,
            asset.estimated_mb * 1024 * 1024,
            true,
            cancel_flag,
            on_event,
        )
        .await?;

        let _ = on_event.send(TtsDownloadEvent {
            item_id: PIPER_RUNTIME_ID.into(),
            phase: "extracting".into(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 99.0,
            speed_bps: 0.0,
            eta_secs: None,
            message: Some("جاري فك ضغط وتجهيز محرك Piper...".into()),
        });

        let staging = tts_dir.join(format!("piper_staging_{}", uuid::Uuid::new_v4()));
        let target_dir = piper_dir(tts_dir);
        let archive_clone = archive_path.clone();
        let staging_clone = staging.clone();
        let is_zip = asset.is_zip;

        tokio::task::spawn_blocking(move || -> Result<(), String> {
            std::fs::create_dir_all(&staging_clone).map_err(|e| e.to_string())?;
            if is_zip {
                extract_zip(&archive_clone, &staging_clone)?;
            } else {
                extract_tar_gz(&archive_clone, &staging_clone)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())??;

        let _ = tokio::fs::remove_file(&archive_path).await;

        if target_dir.exists() {
            let _ = std::fs::remove_dir_all(&target_dir);
        }
        std::fs::rename(&staging, &target_dir)
            .map_err(|e| format!("فشل تثبيت مجلد Piper النهائي: {e}"))?;

        let bin = managed_piper_binary(tts_dir);
        if !bin.is_file() {
            let _ = std::fs::remove_dir_all(&target_dir);
            return Err("لم يتم العثور على الملف التنفيذي piper بعد فك الضغط".into());
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755));
        }

        let _ = on_event.send(TtsDownloadEvent {
            item_id: PIPER_RUNTIME_ID.into(),
            phase: "completed".into(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 100.0,
            speed_bps: 0.0,
            eta_secs: Some(0.0),
            message: Some("تم تثبيت محرك Piper المحلي بنجاح".into()),
        });

        Ok(bin)
    }

    async fn download_voice_inner(
        &self,
        entry: &TtsVoiceEntry,
        onnx_dest: &Path,
        cfg_dest: &Path,
        cancel_flag: &AtomicBool,
        on_event: &Channel<TtsDownloadEvent>,
    ) -> Result<PathBuf, String> {
        // 1. Download small JSON config first (a few KB)
        let cfg_part = cfg_dest.with_extension("json.part");
        stream_download_file(
            &entry.id,
            &entry.config_url,
            &cfg_part,
            8 * 1024,
            false,
            cancel_flag,
            on_event,
        )
        .await?;
        #[cfg(windows)]
        if cfg_dest.exists() {
            let _ = tokio::fs::remove_file(cfg_dest).await;
        }
        tokio::fs::rename(&cfg_part, cfg_dest)
            .await
            .map_err(|e| format!("فشل حفظ ملف إعدادات الصوت: {e}"))?;
        let _ = sanitize_voice_config_json(cfg_dest);

        // 2. Download main ONNX model with streaming progress + resume
        let onnx_part = onnx_dest.with_extension("onnx.part");
        let downloaded = stream_download_file(
            &entry.id,
            &entry.onnx_url,
            &onnx_part,
            entry.estimated_mb * 1024 * 1024,
            true,
            cancel_flag,
            on_event,
        )
        .await?;

        #[cfg(windows)]
        if onnx_dest.exists() {
            let _ = tokio::fs::remove_file(onnx_dest).await;
        }
        tokio::fs::rename(&onnx_part, onnx_dest)
            .await
            .map_err(|e| format!("فشل حفظ نموذج الصوت النهائي: {e}"))?;

        let _ = on_event.send(TtsDownloadEvent {
            item_id: entry.id.clone(),
            phase: "completed".into(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 100.0,
            speed_bps: 0.0,
            eta_secs: Some(0.0),
            message: Some("اكتمل تحميل الصوت المحلي بنجاح".into()),
        });

        Ok(onnx_dest.to_path_buf())
    }
}

async fn stream_download_file(
    item_id: &str,
    url: &str,
    part_path: &Path,
    fallback_total: u64,
    emit_progress: bool,
    cancel_flag: &AtomicBool,
    on_event: &Channel<TtsDownloadEvent>,
) -> Result<u64, String> {
    let existing_bytes = if emit_progress {
        tokio::fs::metadata(part_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0)
    } else {
        0
    };

    if emit_progress {
        let _ = on_event.send(TtsDownloadEvent {
            item_id: item_id.to_string(),
            phase: "starting".into(),
            downloaded_bytes: existing_bytes,
            total_bytes: fallback_total,
            percent: 0.0,
            speed_bps: 0.0,
            eta_secs: None,
            message: Some("جاري الاتصال للتحميل...".into()),
        });
    }

    let client = reqwest::Client::builder()
        .user_agent("SubCraft/1.2")
        .build()
        .map_err(|e| e.to_string())?;

    let mut req = client.get(url);
    if existing_bytes > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={existing_bytes}-"));
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("فشل الاتصال بالخادم للتحميل: {e}"))?;

    let status = resp.status();
    let (mut downloaded, total_bytes, mut file) =
        if status == reqwest::StatusCode::PARTIAL_CONTENT && existing_bytes > 0 {
            let content_len = resp.content_length().unwrap_or(0);
            let f = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(part_path)
                .await
                .map_err(|e| e.to_string())?;
            (existing_bytes, existing_bytes + content_len, f)
        } else if status.is_success() {
            let total = resp.content_length().unwrap_or(fallback_total);
            let f = tokio::fs::File::create(part_path)
                .await
                .map_err(|e| e.to_string())?;
            (0u64, total, f)
        } else {
            return Err(format!("HTTP error {} أثناء التحميل", status.as_u16()));
        };

    let started_bytes = downloaded;
    let started_at = Instant::now();
    let mut last_emit = Instant::now();
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = file.flush().await;
            let _ = on_event.send(TtsDownloadEvent {
                item_id: item_id.to_string(),
                phase: "cancelled".into(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: if total_bytes > 0 {
                    (downloaded as f64 / total_bytes as f64) * 100.0
                } else {
                    0.0
                },
                speed_bps: 0.0,
                eta_secs: None,
                message: Some("تم إلغاء التحميل".into()),
            });
            return Err("cancelled".into());
        }

        let chunk = chunk_res.map_err(|e| format!("انقطع التحميل: {e}"))?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;

        if emit_progress && last_emit.elapsed().as_millis() >= 250 {
            last_emit = Instant::now();
            let elapsed = started_at.elapsed().as_secs_f64().max(0.1);
            let speed_bps = (downloaded.saturating_sub(started_bytes)) as f64 / elapsed;
            let remaining = total_bytes.saturating_sub(downloaded) as f64;
            let eta = if speed_bps > 1024.0 {
                Some(remaining / speed_bps)
            } else {
                None
            };
            let pct = if total_bytes > 0 {
                ((downloaded as f64 / total_bytes as f64) * 100.0).min(98.5)
            } else {
                0.0
            };
            let _ = on_event.send(TtsDownloadEvent {
                item_id: item_id.to_string(),
                phase: "downloading".into(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: (pct * 10.0).round() / 10.0,
                speed_bps,
                eta_secs: eta,
                message: None,
            });
        }
    }

    file.flush().await.map_err(|e| e.to_string())?;
    Ok(downloaded)
}

pub fn delete_voice_files(tts_dir: &Path, voice_id: &str) -> Result<(), String> {
    let entry = find_voice_entry(voice_id).ok_or_else(|| format!("صوت غير معروف: {voice_id}"))?;
    let (onnx, cfg) = voice_files(tts_dir, &entry);
    for p in [
        onnx.clone(),
        cfg.clone(),
        onnx.with_extension("onnx.part"),
        cfg.with_extension("json.part"),
    ] {
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// Synthesis + Duration-Preserving Cubic Pitch Shift + Optional Audio DSP
// -----------------------------------------------------------------------------

/// Compute Piper `--length_scale` so that resampling by `pitch_ratio` afterward
/// produces the exact target `speed` AND pitch shift with zero vocoder artifacts.
fn compute_piper_length_scale(speed: f32, pitch_semitones: f32) -> (f64, f64) {
    let safe_speed = if speed.is_finite() {
        speed.clamp(0.5, 2.0) as f64
    } else {
        1.0
    };
    let safe_pitch = if pitch_semitones.is_finite() {
        pitch_semitones.clamp(-6.0, 6.0) as f64
    } else {
        0.0
    };
    let pitch_ratio = 2f64.powf(safe_pitch / 12.0);
    let length_scale = (pitch_ratio / safe_speed).clamp(0.35, 3.0);
    (length_scale, pitch_ratio)
}

#[allow(clippy::too_many_arguments)]
pub fn delete_engine_files(
    tts_dir: &Path,
    engine_id: &str,
    supertonic: &SupertonicEngine,
    berrah: &BerrahEngine,
    chatterbox: &ChatterboxEngine,
    kokoro: &KokoroEngine,
    pocket: &PocketEngine,
    qwen3: &Qwen3Engine,
    orpheus: &OrpheusEngine,
    neutts: &NeuTtsEngine,
) -> Result<(), String> {
    match engine_id {
        SUPERTONIC_ENGINE_ID => {
            supertonic.unload();
            delete_supertonic_files(tts_dir)
        }
        BERRAH_ENGINE_ID => {
            berrah.unload();
            delete_berrah_files(tts_dir)
        }
        CHATTERBOX_ENGINE_ID => {
            chatterbox.unload();
            delete_chatterbox_files(tts_dir)
        }
        KOKORO_ENGINE_ID => {
            kokoro.unload();
            delete_kokoro_files(tts_dir)
        }
        POCKET_ENGINE_ID => {
            pocket.unload();
            delete_pocket_files(tts_dir)
        }
        QWEN3_ENGINE_ID => {
            qwen3.unload();
            delete_qwen3_files(tts_dir)
        }
        ORPHEUS_ENGINE_ID => {
            orpheus.unload();
            delete_orpheus_files(tts_dir)
        }
        NEUTTS_ENGINE_ID => {
            neutts.unload();
            delete_neutts_files(tts_dir)
        }
        "piper" | PIPER_RUNTIME_ID => {
            let pdir = piper_dir(tts_dir);
            if pdir.exists() {
                std::fs::remove_dir_all(&pdir)
                    .map_err(|e| format!("تعذر حذف محرك Piper: {e}"))?;
            }
            Ok(())
        }
        other => Err(format!("محرك غير معروف: {other}")),
    }
}

/// Catmull-Rom cubic interpolation resampler for clean pitch shifting.
pub(crate) fn resample_cubic(samples: &[f32], channels: usize, ratio: f64) -> Vec<f32> {
    if samples.is_empty() || channels == 0 || (ratio - 1.0).abs() < 1e-4 {
        return samples.to_vec();
    }
    let in_frames = samples.len() / channels;
    if in_frames < 4 {
        return samples.to_vec();
    }
    let out_frames = ((in_frames as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_frames * channels);

    let sample_at = |frame: isize, c: usize| -> f32 {
        let clamped = frame.clamp(0, (in_frames - 1) as isize) as usize;
        samples[clamped * channels + c]
    };

    for i in 0..out_frames {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as isize;
        let t = (pos - idx as f64) as f32;
        let t2 = t * t;
        let t3 = t2 * t;

        for c in 0..channels {
            let p0 = sample_at(idx - 1, c);
            let p1 = sample_at(idx, c);
            let p2 = sample_at(idx + 1, c);
            let p3 = sample_at(idx + 2, c);
            let y = 0.5
                * ((2.0 * p1)
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            out.push(y.clamp(-1.0, 1.0));
        }
    }
    out
}

/// Pure-Rust Hann-windowed WSOLA (Waveform Similarity Overlap-Add) time-stretcher
/// for mono speech signals. `speed > 1.0` plays faster without raising pitch;
/// `speed < 1.0` plays slower without lowering pitch.
pub(crate) fn time_stretch_wsola(samples: &[f32], sample_rate: u32, speed: f64) -> Vec<f32> {
    if samples.is_empty() || !speed.is_finite() || (speed - 1.0).abs() < 1e-3 {
        return samples.to_vec();
    }
    let safe_speed = speed.clamp(0.4, 2.5);
    let sr = sample_rate.max(8_000) as usize;
    // 30 ms analysis/synthesis window, 15 ms synthesis hop (50% COLA Hann), ±10 ms search
    let win_len = ((sr * 30) / 1000).max(256) & !1;
    let syn_hop = win_len / 2;
    let search_rad = ((sr * 10) / 1000).max(32);

    if samples.len() < win_len + search_rad + 16 {
        return samples.to_vec();
    }

    let expected_len = ((samples.len() as f64) / safe_speed).round().max(1.0) as usize;
    let mut out = vec![0.0f32; expected_len + win_len];
    let mut weight = vec![0.0f32; expected_len + win_len];

    // Precompute periodic Hann window (sums to 1.0 at 50% overlap)
    let window: Vec<f32> = (0..win_len)
        .map(|i| {
            let phase = 2.0 * std::f32::consts::PI * (i as f32) / (win_len as f32);
            0.5 * (1.0 - phase.cos())
        })
        .collect();

    // Seed first frame directly
    for i in 0..win_len {
        let w = window[i];
        out[i] += samples[i] * w;
        weight[i] += w;
    }

    let mut out_pos = syn_hop;
    let mut prev_in_pos: usize = 0;
    let max_in_start = samples.len().saturating_sub(win_len);

    while out_pos < expected_len {
        let target_in = ((out_pos as f64) * safe_speed).round() as usize;
        if target_in > max_in_start {
            break;
        }

        // Ideal continuation of the previous analysis frame
        let nat_ref = (prev_in_pos + syn_hop).min(max_in_start);
        let search_lo = target_in.saturating_sub(search_rad);
        let search_hi = (target_in + search_rad).min(max_in_start);

        // Find offset in [search_lo..=search_hi] with highest normalized correlation
        // against the natural continuation over the overlap half-window (step 2 for speed).
        let mut best_pos = target_in;
        let mut best_score = f32::NEG_INFINITY;
        for cand in (search_lo..=search_hi).step_by(2) {
            let mut dot = 0.0f32;
            let mut norm_a = 1e-8f32;
            let mut norm_b = 1e-8f32;
            for k in (0..syn_hop).step_by(2) {
                let a = samples[nat_ref + k];
                let b = samples[cand + k];
                dot += a * b;
                norm_a += a * a;
                norm_b += b * b;
            }
            let score = dot / (norm_a * norm_b).sqrt();
            if score > best_score {
                best_score = score;
                best_pos = cand;
            }
        }

        for i in 0..win_len {
            let w = window[i];
            out[out_pos + i] += samples[best_pos + i] * w;
            weight[out_pos + i] += w;
        }

        prev_in_pos = best_pos;
        out_pos += syn_hop;
    }

    let final_len = expected_len.min(out.len());
    out.truncate(final_len);
    for i in 0..final_len {
        let w = weight[i];
        if w > 1e-4 {
            out[i] = (out[i] / w).clamp(-1.0, 1.0);
        } else {
            out[i] = 0.0;
        }
    }
    out
}

/// Independently adjust speaking `speed` and `pitch_semitones` for mono speech
/// without chipmunk pitch artifacts (WSOLA time-stretch + cubic pitch resampling).
pub(crate) fn apply_speed_and_pitch_wsola(
    samples: &[f32],
    sample_rate: u32,
    speed: f32,
    pitch_semitones: f32,
) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let safe_speed = if speed.is_finite() {
        speed.clamp(0.5, 2.0) as f64
    } else {
        1.0
    };
    let safe_pitch = if pitch_semitones.is_finite() {
        pitch_semitones.clamp(-6.0, 6.0) as f64
    } else {
        0.0
    };
    let pitch_ratio = 2.0_f64.powf(safe_pitch / 12.0);
    // Resampling by `pitch_ratio` multiplies speed by `pitch_ratio`, so pre-stretch
    // by `safe_speed / pitch_ratio` to hit the exact target tempo AND pitch.
    let stretch_speed = (safe_speed / pitch_ratio).clamp(0.4, 2.5);

    let stretched = if (stretch_speed - 1.0).abs() > 1e-3 {
        time_stretch_wsola(samples, sample_rate, stretch_speed)
    } else {
        samples.to_vec()
    };

    if (pitch_ratio - 1.0).abs() > 1e-3 {
        resample_cubic(&stretched, 1, pitch_ratio)
    } else {
        stretched
    }
}

fn read_wav_f32(path: &Path) -> Result<(Vec<f32>, u32, u16), String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("فشل قراءة ملف الصوت المولّد من Piper: {e}"))?;
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|r| r.unwrap_or(0.0))
            .collect(),
        hound::SampleFormat::Int => {
            let max_val = ((1i64 << (spec.bits_per_sample.saturating_sub(1).min(31))) as f32).max(1.0);
            reader
                .samples::<i32>()
                .map(|r| r.unwrap_or(0) as f32 / max_val)
                .collect()
        }
    };
    Ok((samples, spec.sample_rate, spec.channels.max(1)))
}

fn write_wav_pcm16_atomic(
    dst: &Path,
    samples: &[f32],
    sample_rate: u32,
    channels: u16,
) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("تعذر إنشاء مجلد الحفظ: {e}"))?;
        }
    }

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_name = format!(
        ".{}.{}.{}.tmp.wav",
        dst.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tts"),
        std::process::id(),
        nonce
    );
    let tmp_dst = dst.with_file_name(tmp_name);

    let write_res = (|| -> Result<(), String> {
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer =
            hound::WavWriter::create(&tmp_dst, spec).map_err(|e| format!("تعذر إنشاء WAV: {e}"))?;
        for &s in samples {
            let clamped = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
            let i16_val = (clamped * 32767.0).round() as i16;
            writer
                .write_sample(i16_val)
                .map_err(|e| format!("فشل كتابة عينة WAV: {e}"))?;
        }
        writer
            .finalize()
            .map_err(|e| format!("فشل إنهاء ملف WAV: {e}"))?;
        #[cfg(windows)]
        if dst.exists() {
            let _ = std::fs::remove_file(dst);
        }
        std::fs::rename(&tmp_dst, dst)
            .map_err(|e| format!("فشل حفظ ملف الصوت النهائي: {e}"))?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp_dst);
        return Err(e);
    }
    Ok(())
}

/// Some upstream HuggingFace Piper voice configs (notably `ar_JO-kareem-medium`)
/// contain multi-codepoint keys in `phoneme_id_map` (e.g. `"aɪ"`, `"aʊ"`), which
/// cause Piper's C++ loader to throw `Phonemes must be one codepoint`. Strip any
/// non-single-codepoint keys in place so the voice loads cleanly.
fn sanitize_voice_config_json(cfg_path: &Path) -> Result<bool, String> {
    let raw = std::fs::read_to_string(cfg_path)
        .map_err(|e| format!("فشل قراءة إعدادات الصوت: {e}"))?;
    let mut val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("ملف إعدادات الصوت JSON غير صالح: {e}"))?;

    let mut changed = false;
    if let Some(map) = val
        .get_mut("phoneme_id_map")
        .and_then(|v| v.as_object_mut())
    {
        let before = map.len();
        map.retain(|k, _| k.chars().count() == 1);
        changed = map.len() != before;
    }

    if changed {
        let updated = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?;
        let tmp = cfg_path.with_extension("json.sanitized.tmp");
        std::fs::write(&tmp, updated).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        if cfg_path.exists() {
            let _ = std::fs::remove_file(cfg_path);
        }
        std::fs::rename(&tmp, cfg_path).map_err(|e| e.to_string())?;
    }
    Ok(changed)
}

/// Unified multi-engine offline TTS synthesis (Supertonic 3 ONNX or Piper VITS),
/// with pitch shifting, optional Studio Audio Enhancement DSP, and atomic 16-bit WAV output.
#[allow(clippy::too_many_arguments)]
pub fn synthesize_to_wav_blocking(
    tts_dir: &Path,
    supertonic: &SupertonicEngine,
    berrah: &BerrahEngine,
    chatterbox: &ChatterboxEngine,
    kokoro: &KokoroEngine,
    pocket: &PocketEngine,
    qwen3: &Qwen3Engine,
    orpheus: &OrpheusEngine,
    neutts: &NeuTtsEngine,
    opts: &TtsSynthesizeOptions,
    output_path: &Path,
) -> Result<TtsSynthesizeResult, String> {
    let text = opts.text.trim();
    if text.is_empty() {
        return Err("يرجى إدخال نص لتحويله إلى صوت".into());
    }
    if text.chars().count() > MAX_TTS_TEXT_CHARS {
        return Err(format!(
            "النص طويل جداً (الحد الأقصى {MAX_TTS_TEXT_CHARS} حرف)"
        ));
    }

    let entry = find_voice_entry(&opts.voice_id)
        .ok_or_else(|| format!("صوت غير معروف: {}", opts.voice_id))?;
    let engine_id = opts
        .engine_id
        .as_deref()
        .unwrap_or(&entry.engine_id);

    if engine_id == SUPERTONIC_ENGINE_ID || entry.engine_id == SUPERTONIC_ENGINE_ID {
        let t0 = Instant::now();
        let (mut samples, sample_rate) = supertonic.synthesize_pcm(
            tts_dir,
            text,
            &entry.onnx_filename,
            &opts.language,
            opts.speed,
            opts.pitch_semitones,
            opts.quality_steps,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Supertonic 3 ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == BERRAH_ENGINE_ID || entry.engine_id == BERRAH_ENGINE_ID {
        let t0 = Instant::now();
        let cfg_value = if opts.noise_scale.is_finite() {
            (1.0 + opts.noise_scale * 2.0).clamp(1.0, 3.5)
        } else {
            2.0
        };
        let tone = opts.emotion.as_deref().unwrap_or("neutral");
        let (mut samples, sample_rate) = berrah.synthesize_pcm(
            tts_dir,
            text,
            opts.reference_audio_path.as_deref(),
            tone,
            cfg_value,
            opts.quality_steps,
            opts.speed,
            opts.pitch_semitones,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Berrah ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == CHATTERBOX_ENGINE_ID || entry.engine_id == CHATTERBOX_ENGINE_ID {
        let t0 = Instant::now();
        let exaggeration = if opts.noise_scale.is_finite() {
            opts.noise_scale.clamp(0.15, 1.25)
        } else {
            0.5
        };
        let (mut samples, sample_rate) = chatterbox.synthesize_pcm(
            tts_dir,
            text,
            &opts.language,
            opts.reference_audio_path.as_deref(),
            exaggeration,
            opts.speed,
            opts.pitch_semitones,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Chatterbox ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == KOKORO_ENGINE_ID || entry.engine_id == KOKORO_ENGINE_ID {
        let t0 = Instant::now();
        let (mut samples, sample_rate) = kokoro.synthesize_pcm(
            tts_dir,
            text,
            &entry.onnx_filename,
            opts.speed,
            opts.pitch_semitones,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Kokoro-82M ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == POCKET_ENGINE_ID || entry.engine_id == POCKET_ENGINE_ID {
        let t0 = Instant::now();
        let temperature = if opts.noise_scale.is_finite() {
            opts.noise_scale.clamp(0.0, 1.2)
        } else {
            0.7
        };
        let lsd_steps = (opts.quality_steps / 4).clamp(1, 4);
        let (mut samples, sample_rate) = pocket.synthesize_pcm(
            tts_dir,
            text,
            opts.reference_audio_path.as_deref(),
            opts.speed,
            opts.pitch_semitones,
            temperature,
            lsd_steps,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Kyutai Pocket TTS ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == QWEN3_ENGINE_ID || entry.engine_id == QWEN3_ENGINE_ID {
        let t0 = Instant::now();
        let temperature = if opts.noise_scale.is_finite() {
            opts.noise_scale.clamp(0.25, 1.15)
        } else {
            0.85
        };
        let (mut samples, sample_rate) = qwen3.synthesize_pcm(
            tts_dir,
            text,
            &entry.onnx_filename,
            &opts.language,
            opts.speed,
            opts.pitch_semitones,
            temperature,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Qwen3-TTS ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == ORPHEUS_ENGINE_ID || entry.engine_id == ORPHEUS_ENGINE_ID {
        let t0 = Instant::now();
        let temperature = if opts.noise_scale.is_finite() {
            opts.noise_scale.clamp(0.2, 1.1)
        } else {
            0.6
        };
        let (mut samples, sample_rate) = orpheus.synthesize_pcm(
            tts_dir,
            text,
            &entry.onnx_filename,
            opts.speed,
            opts.pitch_semitones,
            temperature,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج Orpheus 3B ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id == NEUTTS_ENGINE_ID || entry.engine_id == NEUTTS_ENGINE_ID {
        let t0 = Instant::now();
        let temperature = if opts.noise_scale.is_finite() {
            opts.noise_scale.clamp(0.2, 1.2)
        } else {
            0.9
        };
        let emotion = opts.emotion.as_deref().unwrap_or("neutral");
        let (mut samples, sample_rate) = neutts.synthesize_pcm(
            tts_dir,
            text,
            &entry.onnx_filename,
            emotion,
            opts.speed,
            opts.pitch_semitones,
            temperature,
            opts.sentence_silence,
        )?;
        if samples.is_empty() {
            return Err("أنتج NeuTTS-2E ملفاً صوتياً فارغاً".into());
        }
        let mut enhanced = false;
        if let Some(ref enhance_params) = opts.enhance {
            if enhance_in_place(&mut samples, sample_rate, 1, enhance_params).is_ok() {
                enhanced = true;
            }
        }
        write_wav_pcm16_atomic(output_path, &samples, sample_rate, 1)?;
        let duration_secs = samples.len() as f64 / sample_rate.max(1) as f64;
        return Ok(TtsSynthesizeResult {
            output_path: output_path.to_string_lossy().to_string(),
            media_url: None,
            sample_rate,
            channels: 1,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            enhanced,
            version: None,
        });
    }

    if engine_id != "piper" {
        return Err(format!("محرك غير معروف: «{engine_id}»"));
    }

    let (piper_bin, is_managed) = resolve_piper_binary(tts_dir).ok_or_else(|| {
        "محرك Piper غير مثبت بعد — اضغط على «تثبيت محرك Piper» أولاً".to_string()
    })?;
    let (onnx_path, cfg_path) = voice_files(tts_dir, &entry);
    if !onnx_path.is_file() || !cfg_path.is_file() {
        return Err(format!(
            "ملفات الصوت «{}» غير محمّلة بعد — يرجى تحميل الصوت أولاً",
            entry.name_ar
        ));
    }

    // Self-heal already-downloaded voice configs with stray multi-codepoint phoneme keys.
    sanitize_voice_config_json(&cfg_path)?;

    let t0 = Instant::now();
    let (length_scale, pitch_ratio) = compute_piper_length_scale(opts.speed, opts.pitch_semitones);
    let noise_scale = if opts.noise_scale.is_finite() {
        opts.noise_scale.clamp(0.1, 1.2)
    } else {
        0.667
    };
    let sentence_silence = if opts.sentence_silence.is_finite() {
        opts.sentence_silence.clamp(0.0, 2.0)
    } else {
        0.25
    };

    let raw_tmp = previews_dir(tts_dir).join(format!("piper_raw_{}.wav", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(previews_dir(tts_dir));

    let mut cmd = Command::new(&piper_bin);
    apply_hidden_window(&mut cmd);
    cmd.arg("--model")
        .arg(&onnx_path)
        .arg("--config")
        .arg(&cfg_path)
        .arg("--output_file")
        .arg(&raw_tmp)
        .arg("--length_scale")
        .arg(format!("{length_scale:.4}"))
        .arg("--noise_scale")
        .arg(format!("{noise_scale:.3}"))
        .arg("--sentence_silence")
        .arg(format!("{sentence_silence:.3}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    if is_managed {
        let pdir = piper_dir(tts_dir);
        let espeak_data = pdir.join("espeak-ng-data");
        if espeak_data.is_dir() {
            cmd.arg("--espeak_data").arg(&espeak_data);
        }
        cmd.current_dir(&pdir);
        #[cfg(target_os = "linux")]
        {
            let existing = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
            let merged = if existing.is_empty() {
                pdir.to_string_lossy().to_string()
            } else {
                format!("{}:{existing}", pdir.display())
            };
            cmd.env("LD_LIBRARY_PATH", merged);
        }
        #[cfg(target_os = "macos")]
        {
            let existing = std::env::var("DYLD_LIBRARY_PATH").unwrap_or_default();
            let merged = if existing.is_empty() {
                pdir.to_string_lossy().to_string()
            } else {
                format!("{}:{existing}", pdir.display())
            };
            cmd.env("DYLD_LIBRARY_PATH", merged);
        }
    }

    let clean_piper_text = strip_known_emotion_tags(text);
    if clean_piper_text.is_empty() {
        return Err("يرجى إدخال نص منطوق بجانب وسوم المشاعر".into());
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("تعذر تشغيل محرك Piper: {e}"))?;

    let stderr_handle = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf);
            buf
        })
    });

    if let Some(mut stdin) = child.stdin.take() {
        let write_res = stdin
            .write_all(clean_piper_text.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"));
        drop(stdin);
        if let Err(e) = write_res {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&raw_tmp);
            return Err(format!("فشل إرسال النص إلى محرك Piper: {e}"));
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("فشل انتظار محرك Piper: {e}"))?;
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if !status.success() || !raw_tmp.is_file() {
        let _ = std::fs::remove_file(&raw_tmp);
        let err_msg = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
        return Err(if err_msg.is_empty() {
            format!("فشل توليد الصوت عبر Piper (exit code {:?})", status.code())
        } else {
            format!("فشل توليد الصوت عبر Piper: {err_msg}")
        });
    }

    let (mut samples, sample_rate, channels) = read_wav_f32(&raw_tmp)?;
    let _ = std::fs::remove_file(&raw_tmp);

    if samples.is_empty() {
        return Err("أنتج محرك Piper ملفاً صوتياً فارغاً — تأكد من مطابقة النص للغة الصوت المختار".into());
    }

    // Apply clean cubic-resampled pitch shift if requested.
    if (pitch_ratio - 1.0).abs() > 1e-3 {
        samples = resample_cubic(&samples, channels as usize, pitch_ratio);
    }

    // Optional studio DSP enhancement chain.
    let mut enhanced = false;
    if let Some(ref enhance_params) = opts.enhance {
        if enhance_in_place(&mut samples, sample_rate, channels, enhance_params).is_ok() {
            enhanced = true;
        }
    }

    write_wav_pcm16_atomic(output_path, &samples, sample_rate, channels)?;

    let frames = samples.len() / channels.max(1) as usize;
    let duration_secs = frames as f64 / sample_rate.max(1) as f64;
    let elapsed_ms = t0.elapsed().as_millis() as u64;

    Ok(TtsSynthesizeResult {
        output_path: output_path.to_string_lossy().to_string(),
        media_url: None,
        sample_rate,
        channels,
        duration_secs: (duration_secs * 100.0).round() / 100.0,
        elapsed_ms,
        enhanced,
        version: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_known_emotion_tags_removes_directives_and_preserves_content() {
        assert_eq!(
            strip_known_emotion_tags("[Whispering] مرحباً بكم [Scared] هنا [1]"),
            "مرحباً بكم هنا [1]"
        );
        assert_eq!(
            strip_known_emotion_tags("Hello [laughter] world\n[SAD] Goodbye."),
            "Hello world\n Goodbye."
        );
        assert_eq!(strip_known_emotion_tags("[Happy] [Sigh]"), "");
    }

    #[test]
    fn voice_catalog_contains_arabic_and_english_voices() {
        let voices = voice_catalog();
        assert!(voices.iter().any(|v| v.id == "ar_JO-kareem-medium" && v.language_code == "ar"));
        assert!(voices.iter().any(|v| v.id == "en_US-lessac-medium" && v.language_code == "en"));
        assert!(voices.iter().any(|v| v.id == "fr_FR-siwis-medium" && v.language_code == "fr"));
    }

    #[test]
    fn inspects_empty_and_populated_voice_dirs() {
        let tmp = std::env::temp_dir().join(format!("subcraft_tts_{}", uuid::Uuid::new_v4()));
        let empty = inspect_tts_catalog(&tmp);
        assert!(!empty.has_any_voice);

        let entry = find_voice_entry("ar_JO-kareem-medium").unwrap();
        let (onnx, cfg) = voice_files(&tmp, &entry);
        std::fs::write(&onnx, vec![0u8; 4096]).unwrap();
        std::fs::write(&cfg, b"{\"audio\":{\"sample_rate\":22050}}").unwrap();

        let populated = inspect_tts_catalog(&tmp);
        assert!(populated.has_any_voice);
        let status = populated
            .voices
            .iter()
            .find(|v| v.entry.id == "ar_JO-kareem-medium")
            .unwrap();
        assert!(status.downloaded);

        delete_voice_files(&tmp, "ar_JO-kareem-medium").unwrap();
        assert!(!onnx.exists());
        assert!(!cfg.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn archive_path_sanitizer_rejects_traversal() {
        assert!(sanitize_archive_rel_path(Path::new("../evil")).is_none());
        assert!(sanitize_archive_rel_path(Path::new("/etc/passwd")).is_none());
        assert_eq!(
            strip_leading_piper_component(
                &sanitize_archive_rel_path(Path::new("piper/espeak-ng-data/phontab")).unwrap(),
                false
            ),
            Some(PathBuf::from("espeak-ng-data/phontab"))
        );
        // Top-level `piper/` directory wrapper is skipped, while `piper/piper` executable is kept!
        assert_eq!(
            strip_leading_piper_component(&sanitize_archive_rel_path(Path::new("piper")).unwrap(), true),
            None
        );
        assert_eq!(
            strip_leading_piper_component(&sanitize_archive_rel_path(Path::new("piper/piper")).unwrap(), false),
            Some(PathBuf::from("piper"))
        );
        assert_eq!(
            strip_leading_piper_component(&sanitize_archive_rel_path(Path::new("piper/piper.exe")).unwrap(), false),
            Some(PathBuf::from("piper.exe"))
        );
    }

    #[test]
    fn extract_tar_gz_extracts_piper_executable_inside_piper_dir() {
        let tmp = std::env::temp_dir().join(format!("subcraft_piper_tar_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let archive_path = tmp.join("piper.tar.gz");
        {
            let f = std::fs::File::create(&archive_path).unwrap();
            let enc = flate2::write::GzEncoder::new(f, flate2::Compression::default());
            let mut builder = tar::Builder::new(enc);

            let mut dir_hdr = tar::Header::new_gnu();
            dir_hdr.set_entry_type(tar::EntryType::Directory);
            dir_hdr.set_size(0);
            dir_hdr.set_mode(0o755);
            dir_hdr.set_cksum();
            builder.append_data(&mut dir_hdr, "piper/", std::io::empty()).unwrap();

            let bin_bytes = b"#!/bin/sh\necho ok\n";
            let mut bin_hdr = tar::Header::new_gnu();
            bin_hdr.set_size(bin_bytes.len() as u64);
            bin_hdr.set_mode(0o755);
            bin_hdr.set_cksum();
            builder.append_data(&mut bin_hdr, "piper/piper", &bin_bytes[..]).unwrap();

            let data_bytes = b"phontab";
            let mut data_hdr = tar::Header::new_gnu();
            data_hdr.set_size(data_bytes.len() as u64);
            data_hdr.set_mode(0o644);
            data_hdr.set_cksum();
            builder
                .append_data(&mut data_hdr, "piper/espeak-ng-data/phontab", &data_bytes[..])
                .unwrap();

            builder.finish().unwrap();
        }

        let dest = tmp.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        extract_tar_gz(&archive_path, &dest).unwrap();

        assert!(dest.join("piper").is_file(), "piper executable must be extracted");
        assert!(dest.join("espeak-ng-data/phontab").is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn sanitize_voice_config_strips_multi_codepoint_phonemes() {
        let tmp = std::env::temp_dir().join(format!("subcraft_piper_cfg_{}.json", uuid::Uuid::new_v4()));
        std::fs::write(
            &tmp,
            r#"{"phoneme_id_map":{"a":[1],"aɪ":[161],"oʊ":[165]," ":[3]}}"#,
        )
        .unwrap();

        assert!(sanitize_voice_config_json(&tmp).unwrap());
        // Second call should be a no-op
        assert!(!sanitize_voice_config_json(&tmp).unwrap());

        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&tmp).unwrap()).unwrap();
        let map = parsed["phoneme_id_map"].as_object().unwrap();
        assert_eq!(map.len(), 2);
        assert!(map.contains_key("a"));
        assert!(map.contains_key(" "));
        assert!(!map.contains_key("aɪ"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn pitch_and_speed_length_scale_preserves_target_duration() {
        let (ls_up, ratio_up) = compute_piper_length_scale(1.0, 2.0);
        // Effective output duration = length_scale / pitch_ratio ≈ 1 / speed = 1.0
        assert!(((ls_up / ratio_up) - 1.0).abs() < 1e-4);

        let (ls_fast, ratio_dn) = compute_piper_length_scale(1.25, -3.0);
        assert!(((ls_fast / ratio_dn) - (1.0 / 1.25)).abs() < 1e-4);
    }

    #[test]
    fn cubic_resampler_shifts_length_accurately() {
        let fs = 22_050usize;
        let sine: Vec<f32> = (0..fs)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / fs as f32).sin())
            .collect();
        let ratio = 2f64.powf(2.0 / 12.0); // +2 semitones
        let out = resample_cubic(&sine, 1, ratio);
        let expected_len = ((fs as f64) / ratio).round() as usize;
        assert!((out.len() as isize - expected_len as isize).abs() <= 1);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    }

    #[test]
    fn wsola_decouples_speaking_rate_and_pitch_shift() {
        let fs = 24_000u32;
        let len = fs as usize; // 1.0s
        let sine: Vec<f32> = (0..len)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / fs as f32).sin())
            .collect();

        // Pitch shift +4st at 1.0x speed must preserve ~1.0s duration
        let pitched = apply_speed_and_pitch_wsola(&sine, fs, 1.0, 4.0);
        let dur_ratio = pitched.len() as f64 / len as f64;
        assert!(
            (dur_ratio - 1.0).abs() < 0.05,
            "expected ~1.0 duration ratio, got {dur_ratio}"
        );
        assert!(pitched.iter().all(|x| x.is_finite() && x.abs() <= 1.0));

        // 1.5x speed at 0st pitch must shrink duration to ~0.667s
        let faster = apply_speed_and_pitch_wsola(&sine, fs, 1.5, 0.0);
        let fast_ratio = faster.len() as f64 / len as f64;
        assert!(
            (fast_ratio - (1.0 / 1.5)).abs() < 0.05,
            "expected ~0.667 duration ratio, got {fast_ratio}"
        );
        assert!(faster.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    }
}
