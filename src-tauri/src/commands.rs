//! Tauri v2 IPC command handlers for SubCraft Desktop Studio.

use crate::audio_dsp::{enhance_in_place, AdaptiveEqPlan, EnhanceParams};
use crate::batch::{BatchRunOptions, BatchRunner};
use crate::db::{
    BatchItem, Database, ProjectBundle, ProjectExportRecord, ProjectMeta, TtsAudioVersion,
    TtsProjectPayload, VersionMeta, VersionRecord,
};
use crate::dialects::{list_dialects, DialectInfo};
use crate::logs::{current_rss_mb, LogEntry, LogStore, TelemetrySnapshot};
use crate::media::{
    decode_to_native_pcm, extract_or_load_peaks, probe_media, MediaProbeInfo, DEFAULT_PEAKS_PER_SEC,
};
use crate::media_server::MediaServer;
use crate::models::{
    delete_model_file, inspect_catalog, DownloadManager, ModelCatalogResponse, ModelDownloadEvent,
};
use crate::srt::{
    cues_to_srt, cues_to_txt, cues_to_vtt, normalize_cues_for_youtube, parse_srt,
    resolve_versioned_path, SubtitleCue,
};
use crate::tts::{
    cleanup_stale_previews, delete_engine_files, delete_voice_files, inspect_tts_catalog,
    previews_dir, synthesize_to_wav_blocking, takes_dir, takes_root_dir, TtsCatalogResponse,
    TtsDownloadEvent, TtsDownloadManager, TtsSynthesizeOptions, TtsSynthesizeResult,
};
use crate::tts_berrah::BerrahEngine;
use crate::tts_chatterbox::ChatterboxEngine;
use crate::tts_kokoro::KokoroEngine;
use crate::tts_neutts::NeuTtsEngine;
use crate::tts_orpheus::OrpheusEngine;
use crate::tts_pocket::PocketEngine;
use crate::tts_qwen3::Qwen3Engine;
use crate::tts_supertonic::SupertonicEngine;
use crate::whisper_engine::{
    TranscribeEvent, TranscribeOptions, TranscriptionResult, WhisperEngine,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

pub struct AppState {
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub peaks_dir: PathBuf,
    pub tts_dir: PathBuf,
    pub db: Arc<Database>,
    pub whisper: Arc<WhisperEngine>,
    pub downloads: Arc<DownloadManager>,
    pub tts_downloads: Arc<TtsDownloadManager>,
    pub supertonic: Arc<SupertonicEngine>,
    pub berrah: Arc<BerrahEngine>,
    pub chatterbox: Arc<ChatterboxEngine>,
    pub kokoro: Arc<KokoroEngine>,
    pub pocket: Arc<PocketEngine>,
    pub qwen3: Arc<Qwen3Engine>,
    pub orpheus: Arc<OrpheusEngine>,
    pub neutts: Arc<NeuTtsEngine>,
    pub batch: Arc<BatchRunner>,
    pub logs: Arc<LogStore>,
    pub media_server: Arc<MediaServer>,
    pub minimize_to_tray: AtomicBool,
}

fn allow_media_path(app: &AppHandle, path: &Path) {
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_file(path);
}

#[tauri::command]
pub fn get_dialects() -> Vec<DialectInfo> {
    list_dialects()
}

#[tauri::command]
pub async fn list_models(state: State<'_, AppState>) -> Result<ModelCatalogResponse, String> {
    let whisper = Arc::clone(&state.whisper);
    let models_dir = state.models_dir.clone();
    tokio::task::spawn_blocking(move || {
        let (loaded_id, _) = whisper.loaded_model_info();
        inspect_catalog(&models_dir, loaded_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_model(
    model_id: String,
    on_event: Channel<ModelDownloadEvent>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .logs
        .log("Models", "INFO", format!("Starting download of '{model_id}'"));
    let path = state
        .downloads
        .download_model(&model_id, &state.models_dir, on_event)
        .await?;
    state.logs.log(
        "Models",
        "SUCCESS",
        format!("Downloaded '{model_id}' to {}", path.display()),
    );
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn cancel_model_download(model_id: String, state: State<'_, AppState>) -> bool {
    let cancelled = state.downloads.cancel(&model_id);
    if cancelled {
        state
            .logs
            .log("Models", "WARN", format!("Cancelled download of '{model_id}'"));
    }
    cancelled
}

#[tauri::command]
pub fn delete_model(model_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let (loaded_id, _) = state.whisper.loaded_model_info();
    if loaded_id.as_deref() == Some(model_id.as_str())
        && !state.whisper.unload_model(&state.logs)
    {
        return Err("لا يمكن حذف النموذج أثناء استخدامه في التفريغ".into());
    }
    delete_model_file(&state.models_dir, &model_id)?;
    state
        .logs
        .log("Models", "INFO", format!("Deleted GGML model '{model_id}' from disk"));
    Ok(())
}

#[tauri::command]
pub async fn probe_media_file(
    app: AppHandle,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<MediaProbeInfo, String> {
    let p = PathBuf::from(&file_path);
    allow_media_path(&app, &p);
    let logs = Arc::clone(&state.logs);
    tokio::task::spawn_blocking(move || {
        let info = probe_media(&p)?;
        logs.log(
            "Media",
            "INFO",
            format!(
                "Probed '{}' ({}, codec={}, video={})",
                info.filename, info.duration_formatted, info.codec_name, info.has_video
            ),
        );
        Ok(info)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn allow_asset_file(app: AppHandle, file_path: String) -> bool {
    let p = PathBuf::from(file_path);
    if p.is_file() {
        allow_media_path(&app, &p);
        true
    } else {
        false
    }
}

#[tauri::command]
pub fn register_media_file(
    app: AppHandle,
    file_path: String,
    state: State<'_, AppState>,
) -> Option<String> {
    let p = PathBuf::from(file_path);
    if !p.is_file() {
        return None;
    }
    allow_media_path(&app, &p);
    state.media_server.register_file(&p)
}

#[tauri::command]
pub async fn get_waveform_peaks(
    file_path: String,
    peaks_per_sec: Option<u16>,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    let p = PathBuf::from(file_path);
    let peaks_dir = state.peaks_dir.clone();
    let pps = peaks_per_sec.unwrap_or(DEFAULT_PEAKS_PER_SEC);
    let logs = Arc::clone(&state.logs);

    let bytes = tokio::task::spawn_blocking(move || {
        let t0 = std::time::Instant::now();
        let data = extract_or_load_peaks(&p, &peaks_dir, pps)?;
        logs.log(
            "Waveform",
            "INFO",
            format!(
                "Loaded waveform peaks ({} KB) in {}ms",
                data.len() / 1024,
                t0.elapsed().as_millis()
            ),
        );
        Ok::<Vec<u8>, String>(data)
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(Response::new(bytes))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceExportResult {
    pub output_path: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f64,
    pub input_lufs: f64,
    pub output_lufs: f64,
    pub peak_db: f64,
    pub elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adaptive_eq_plan: Option<AdaptiveEqPlan>,
}

fn paths_point_to_same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    if a == b {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return ca == cb;
    }
    false
}

/// Decode a media file at its native rate, run the enhancement chain
/// (high-pass → optional adaptive EQ → spectral denoise → compressor → LUFS
/// normalization → peak limiter) and write the result as a 32-bit float WAV.
/// The source file is untouched.
#[tauri::command]
pub async fn export_enhanced_audio(
    file_path: String,
    output_path: String,
    params: EnhanceParams,
    state: State<'_, AppState>,
) -> Result<EnhanceExportResult, String> {
    let logs = Arc::clone(&state.logs);
    tokio::task::spawn_blocking(move || {
        let src = PathBuf::from(&file_path);
        let dst = PathBuf::from(&output_path);
        if paths_point_to_same_file(&src, &dst) {
            return Err("لا يمكن الكتابة فوق الملف الصوتي الأصلي؛ اختر مساراً مختلفاً للحفظ".into());
        }
        if let Some(parent) = dst.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("تعذر إنشاء مجلد الحفظ: {e}"))?;
            }
        }
        let t0 = std::time::Instant::now();

        let mut pcm = decode_to_native_pcm(&src)?;
        let sample_rate = pcm.sample_rate;
        let channels = pcm.channels;
        let frames = pcm.samples.len() / channels.max(1) as usize;
        let duration_secs = frames as f64 / sample_rate.max(1) as f64;

        // Standard RIFF WAV header uses a 32-bit chunk size (4 GiB max).
        let estimated_bytes = (pcm.samples.len() as u64).saturating_mul(4).saturating_add(128);
        if estimated_bytes > u32::MAX as u64 {
            return Err(
                "حجم ملف WAV الناتج يتجاوز الحد القياسي (4 جيجابايت)؛ يرجى تقسيم التسجيل أو استخدام صيغة مضغوطة"
                    .into(),
            );
        }

        let report = enhance_in_place(&mut pcm.samples, sample_rate, channels, &params)?;

        // Write to a sibling temp file first so failures never leave a corrupt WAV at `dst`.
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_name = format!(
            ".{}.{}.{}.tmp.wav",
            dst.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("enhanced"),
            std::process::id(),
            nonce
        );
        let tmp_dst = dst.with_file_name(tmp_name);

        let write_result = (|| -> Result<(), String> {
            let spec = hound::WavSpec {
                channels,
                sample_rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            let mut writer = hound::WavWriter::create(&tmp_dst, spec)
                .map_err(|e| format!("تعذر إنشاء ملف WAV: {e}"))?;
            for &s in &pcm.samples {
                writer
                    .write_sample(s)
                    .map_err(|e| format!("فشل كتابة عينات الصوت: {e}"))?;
            }
            writer
                .finalize()
                .map_err(|e| format!("فشل حفظ الملف الصوتي المحسّن: {e}"))?;
            #[cfg(windows)]
            if dst.exists() {
                let _ = std::fs::remove_file(&dst);
            }
            std::fs::rename(&tmp_dst, &dst)
                .map_err(|e| format!("فشل نقل الملف الصوتي المحسّن إلى المسار النهائي: {e}"))?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = std::fs::remove_file(&tmp_dst);
            return Err(err);
        }

        let total_ms = t0.elapsed().as_millis() as u64;
        logs.log(
            "DSP",
            "SUCCESS",
            format!(
                "Exported enhanced audio '{}' ({} Hz / {} ch): LUFS {:.1} → {:.1}, peak {:.1} dBFS, {:.1}s in {} ms",
                dst.display(),
                sample_rate,
                channels,
                report.input_lufs,
                report.output_lufs,
                report.peak_db,
                duration_secs,
                total_ms
            ),
        );

        Ok(EnhanceExportResult {
            output_path: dst.to_string_lossy().to_string(),
            sample_rate,
            channels,
            duration_secs: (duration_secs * 100.0).round() / 100.0,
            input_lufs: report.input_lufs,
            output_lufs: report.output_lufs,
            peak_db: report.peak_db,
            elapsed_ms: total_ms,
            adaptive_eq_plan: report.adaptive_eq_plan,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// -----------------------------------------------------------------------------
// Offline Piper Neural TTS Commands
// -----------------------------------------------------------------------------

#[tauri::command]
pub async fn tts_get_catalog(state: State<'_, AppState>) -> Result<TtsCatalogResponse, String> {
    let tts_dir = state.tts_dir.clone();
    tokio::task::spawn_blocking(move || inspect_tts_catalog(&tts_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn tts_install_engine(
    engine_id: String,
    on_event: Channel<TtsDownloadEvent>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state.logs.log(
        "TTS",
        "INFO",
        format!("Installing TTS engine '{engine_id}'..."),
    );
    let res = state
        .tts_downloads
        .install_engine(&engine_id, &state.tts_dir, on_event)
        .await;
    match &res {
        Ok(p) => state.logs.log(
            "TTS",
            "SUCCESS",
            format!("TTS engine '{engine_id}' ready at {}", p.display()),
        ),
        Err(e) if e == "cancelled" => state.logs.log(
            "TTS",
            "WARN",
            format!("TTS engine '{engine_id}' download cancelled"),
        ),
        Err(e) => state.logs.log(
            "TTS",
            "ERROR",
            format!("TTS engine '{engine_id}' install failed: {e}"),
        ),
    };
    res.map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn tts_delete_engine(
    engine_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let tts_dir = state.tts_dir.clone();
    let supertonic = Arc::clone(&state.supertonic);
    let berrah = Arc::clone(&state.berrah);
    let chatterbox = Arc::clone(&state.chatterbox);
    let kokoro = Arc::clone(&state.kokoro);
    let pocket = Arc::clone(&state.pocket);
    let qwen3 = Arc::clone(&state.qwen3);
    let orpheus = Arc::clone(&state.orpheus);
    let neutts = Arc::clone(&state.neutts);
    let id_clone = engine_id.clone();
    tokio::task::spawn_blocking(move || {
        delete_engine_files(
            &tts_dir,
            &id_clone,
            &supertonic,
            &berrah,
            &chatterbox,
            &kokoro,
            &pocket,
            &qwen3,
            &orpheus,
            &neutts,
        )
    })
        .await
        .map_err(|e| e.to_string())??;
    state.logs.log(
        "TTS",
        "INFO",
        format!("Removed TTS engine '{engine_id}' files from disk"),
    );
    Ok(())
}

#[tauri::command]
pub async fn tts_install_runtime(
    on_event: Channel<TtsDownloadEvent>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .logs
        .log("TTS", "INFO", "Starting Piper TTS runtime download...");
    let res = state
        .tts_downloads
        .install_runtime(&state.tts_dir, on_event)
        .await;
    match &res {
        Ok(p) => state.logs.log(
            "TTS",
            "SUCCESS",
            format!("Piper TTS runtime ready at {}", p.display()),
        ),
        Err(e) if e == "cancelled" => state
            .logs
            .log("TTS", "WARN", "Piper TTS runtime download cancelled"),
        Err(e) => state.logs.log(
            "TTS",
            "ERROR",
            format!("Piper TTS runtime install failed: {e}"),
        ),
    };
    res.map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub fn tts_cancel_download(item_id: String, state: State<'_, AppState>) -> bool {
    state.tts_downloads.cancel(&item_id)
}

#[tauri::command]
pub async fn tts_download_voice(
    voice_id: String,
    on_event: Channel<TtsDownloadEvent>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state.logs.log(
        "TTS",
        "INFO",
        format!("Downloading Piper voice '{voice_id}'..."),
    );
    let res = state
        .tts_downloads
        .download_voice(&voice_id, &state.tts_dir, on_event)
        .await;
    match &res {
        Ok(p) => state.logs.log(
            "TTS",
            "SUCCESS",
            format!("Downloaded Piper voice '{voice_id}' to {}", p.display()),
        ),
        Err(e) if e == "cancelled" => state.logs.log(
            "TTS",
            "WARN",
            format!("Cancelled Piper voice download '{voice_id}'"),
        ),
        Err(e) => state.logs.log(
            "TTS",
            "ERROR",
            format!("Piper voice download failed for '{voice_id}': {e}"),
        ),
    };
    res.map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn tts_delete_voice(
    voice_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let tts_dir = state.tts_dir.clone();
    let id_clone = voice_id.clone();
    tokio::task::spawn_blocking(move || delete_voice_files(&tts_dir, &id_clone))
        .await
        .map_err(|e| e.to_string())??;
    state.logs.log(
        "TTS",
        "INFO",
        format!("Deleted Piper voice '{voice_id}' from disk"),
    );
    Ok(())
}

#[tauri::command]
pub async fn tts_synthesize_preview(
    app: AppHandle,
    options: TtsSynthesizeOptions,
    project_id: Option<String>,
    label: Option<String>,
    state: State<'_, AppState>,
) -> Result<TtsSynthesizeResult, String> {
    let tts_dir = state.tts_dir.clone();
    let logs = Arc::clone(&state.logs);
    let db = Arc::clone(&state.db);
    let media_server = Arc::clone(&state.media_server);
    let supertonic = Arc::clone(&state.supertonic);
    let berrah = Arc::clone(&state.berrah);
    let chatterbox = Arc::clone(&state.chatterbox);
    let kokoro = Arc::clone(&state.kokoro);
    let pocket = Arc::clone(&state.pocket);
    let qwen3 = Arc::clone(&state.qwen3);
    let orpheus = Arc::clone(&state.orpheus);
    let neutts = Arc::clone(&state.neutts);

    tokio::task::spawn_blocking(move || {
        let output_path = if let Some(ref pid) = project_id {
            let dir = takes_dir(&tts_dir, pid);
            let _ = std::fs::create_dir_all(&dir);
            dir.join(format!("take_{}.wav", uuid::Uuid::new_v4().simple()))
        } else {
            cleanup_stale_previews(&tts_dir, 4);
            previews_dir(&tts_dir).join(format!("voiceover_{}.wav", uuid::Uuid::new_v4()))
        };

        let mut res = synthesize_to_wav_blocking(
            &tts_dir,
            &supertonic,
            &berrah,
            &chatterbox,
            &kokoro,
            &pocket,
            &qwen3,
            &orpheus,
            &neutts,
            &options,
            &output_path,
        )?;
        allow_media_path(&app, &output_path);
        let media_url = media_server.register_file(&output_path);
        res.media_url = media_url.clone();

        if let Some(ref pid) = project_id {
            let snapshot = TtsProjectPayload {
                text: options.text.clone(),
                engine_id: options.engine_id.clone(),
                voice_id: options.voice_id.clone(),
                language: Some(options.language.clone()),
                speed: options.speed,
                pitch_semitones: options.pitch_semitones,
                noise_scale: options.noise_scale,
                quality_steps: Some(options.quality_steps),
                sentence_silence: options.sentence_silence,
                apply_enhance: options.enhance.is_some(),
                reference_audio_path: options.reference_audio_path.clone(),
                emotion: options.emotion.clone(),
                last_preview_path: Some(res.output_path.clone()),
            };
            match db.create_tts_version(
                pid,
                label.as_deref(),
                &res.output_path,
                res.sample_rate,
                res.channels,
                res.duration_secs,
                res.elapsed_ms,
                res.enhanced,
                &snapshot,
            ) {
                Ok(mut ver) => {
                    ver.media_url = media_url;
                    res.version = Some(ver);
                }
                Err(e) => {
                    logs.log(
                        "TTS",
                        "WARN",
                        format!("Failed to record TTS audio version for project '{pid}': {e}"),
                    );
                }
            }
        }

        logs.log(
            "TTS",
            "SUCCESS",
            format!(
                "Synthesized take ({}, lang={}, {:.2}s, {} Hz, enhanced={}) in {} ms",
                options.voice_id,
                options.language,
                res.duration_secs,
                res.sample_rate,
                res.enhanced,
                res.elapsed_ms
            ),
        );
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_tts_versions(
    app: AppHandle,
    project_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<TtsAudioVersion>, String> {
    let db = Arc::clone(&state.db);
    let media_server = Arc::clone(&state.media_server);
    let mut versions = tokio::task::spawn_blocking(move || db.list_tts_versions(&project_id))
        .await
        .map_err(|e| e.to_string())??;
    for v in &mut versions {
        let p = Path::new(&v.audio_path);
        if p.is_file() {
            allow_media_path(&app, p);
            v.media_url = media_server.register_file(p);
        }
    }
    Ok(versions)
}

#[tauri::command]
pub fn set_active_tts_version(
    project_id: String,
    version_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.set_active_tts_version(&project_id, &version_id)
}

#[tauri::command]
pub fn rename_tts_version(
    version_id: String,
    label: String,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .db
        .rename_tts_version(&version_id, &label, notes.as_deref())
}

#[tauri::command]
pub fn toggle_pin_tts_version(
    version_id: String,
    pinned: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.toggle_pin_tts_version(&version_id, pinned)
}

#[tauri::command]
pub fn delete_tts_version(
    project_id: String,
    version_id: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let (deleted_path, next_active) = state.db.delete_tts_version(&project_id, &version_id)?;
    if let Some(path_str) = deleted_path {
        let p = PathBuf::from(&path_str);
        // Only remove files stored inside our managed `<tts_dir>/takes/` directory
        if let (Ok(canon_p), Ok(canon_root)) = (
            std::fs::canonicalize(&p),
            std::fs::canonicalize(takes_root_dir(&state.tts_dir)),
        ) {
            if canon_p.starts_with(&canon_root) && canon_p.is_file() {
                let _ = std::fs::remove_file(canon_p);
            }
        }
    }
    Ok(next_active)
}

#[tauri::command]
pub async fn export_tts_version_file(
    version_id: String,
    output_path: String,
    project_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<ProjectExportRecord, String> {
    let db = Arc::clone(&state.db);
    let logs = Arc::clone(&state.logs);
    tokio::task::spawn_blocking(move || {
        let ver = db
            .get_tts_version(&version_id)?
            .ok_or_else(|| "الإصدار الصوتي غير موجود".to_string())?;
        let src = PathBuf::from(&ver.audio_path);
        if !src.is_file() {
            return Err("ملف الصوت المحفوظ لهذا الإصدار مفقود من القرص".into());
        }
        let dst = PathBuf::from(&output_path);
        if paths_point_to_same_file(&src, &dst) {
            return Err("مسار الحفظ يطابق ملف النسخة الأصلية؛ اختر مساراً آخر".into());
        }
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
        let tmp_dst = dst.with_file_name(format!(
            ".{}.{}.{}.tmp.wav",
            dst.file_name().and_then(|n| n.to_str()).unwrap_or("take"),
            std::process::id(),
            nonce
        ));
        std::fs::copy(&src, &tmp_dst).map_err(|e| format!("فشل نسخ ملف الصوت: {e}"))?;
        #[cfg(windows)]
        if dst.exists() {
            let _ = std::fs::remove_file(&dst);
        }
        if let Err(e) = std::fs::rename(&tmp_dst, &dst) {
            let _ = std::fs::remove_file(&tmp_dst);
            return Err(format!("فشل حفظ ملف الصوت النهائي: {e}"));
        }
        let pid = project_id.unwrap_or(ver.project_id);
        let record = db.record_project_export(&pid, &output_path, "wav", 0)?;
        logs.log(
            "TTS",
            "SUCCESS",
            format!(
                "Exported saved take v{} ('{}') to '{}'",
                ver.version_number,
                ver.label,
                dst.display()
            ),
        );
        Ok(record)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTtsProjectArgs {
    pub title: String,
    pub payload: TtsProjectPayload,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTtsProjectArgs {
    pub project_id: String,
    pub title: Option<String>,
    pub payload: TtsProjectPayload,
    pub duration_secs: Option<f64>,
}

#[tauri::command]
pub fn create_tts_project(
    args: CreateTtsProjectArgs,
    state: State<'_, AppState>,
) -> Result<ProjectMeta, String> {
    state.db.create_tts_project(&args.title, &args.payload)
}

#[tauri::command]
pub fn save_tts_project(
    args: SaveTtsProjectArgs,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.save_tts_project(
        &args.project_id,
        args.title.as_deref(),
        &args.payload,
        args.duration_secs,
    )
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsExportCommandResult {
    #[serde(flatten)]
    pub synthesis: TtsSynthesizeResult,
    pub export_record: Option<ProjectExportRecord>,
}

#[tauri::command]
pub async fn tts_export_audio(
    options: TtsSynthesizeOptions,
    output_path: String,
    project_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<TtsExportCommandResult, String> {
    let tts_dir = state.tts_dir.clone();
    let logs = Arc::clone(&state.logs);
    let db = Arc::clone(&state.db);
    let supertonic = Arc::clone(&state.supertonic);
    let berrah = Arc::clone(&state.berrah);
    let chatterbox = Arc::clone(&state.chatterbox);
    let kokoro = Arc::clone(&state.kokoro);
    let pocket = Arc::clone(&state.pocket);
    let qwen3 = Arc::clone(&state.qwen3);
    let orpheus = Arc::clone(&state.orpheus);
    let neutts = Arc::clone(&state.neutts);

    tokio::task::spawn_blocking(move || {
        let dst = PathBuf::from(&output_path);
        let res = synthesize_to_wav_blocking(
            &tts_dir,
            &supertonic,
            &berrah,
            &chatterbox,
            &kokoro,
            &pocket,
            &qwen3,
            &orpheus,
            &neutts,
            &options,
            &dst,
        )?;
        let export_record = if let Some(pid) = project_id {
            db.record_project_export(&pid, &res.output_path, "wav", 0)
                .ok()
        } else {
            None
        };
        logs.log(
            "TTS",
            "SUCCESS",
            format!(
                "Exported TTS voiceover '{}' (engine={}, voice={}, {:.2}s, enhanced={}) in {} ms",
                dst.display(),
                options.engine_id.as_deref().unwrap_or("auto"),
                options.voice_id,
                res.duration_secs,
                res.enhanced,
                res.elapsed_ms
            ),
        );
        Ok(TtsExportCommandResult {
            synthesis: res,
            export_record,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn transcribe_file_stream(
    app: AppHandle,
    options: TranscribeOptions,
    notify_on_complete: Option<bool>,
    on_event: Channel<TranscribeEvent>,
    state: State<'_, AppState>,
) -> Result<TranscriptionResult, String> {
    let whisper = Arc::clone(&state.whisper);
    let logs = Arc::clone(&state.logs);
    let models_dir = state.models_dir.clone();
    let should_notify = notify_on_complete.unwrap_or(true);

    let result = tokio::task::spawn_blocking(move || {
        whisper.transcribe_blocking(&options, &models_dir, &logs, move |ev| {
            let _ = on_event.send(ev);
        })
    })
    .await
    .map_err(|e| e.to_string())??;

    if should_notify && !result.cancelled {
        let _ = app
            .notification()
            .builder()
            .title("SubCraft")
            .body(format!(
                "اكتمل التفريغ ({} سطر في {:.1} ثانية)",
                result.total_cues, result.elapsed_seconds
            ))
            .show();
    }

    Ok(result)
}

#[tauri::command]
pub fn cancel_transcription(state: State<'_, AppState>) {
    state.whisper.request_cancel();
}

#[tauri::command]
pub fn unload_whisper_model(state: State<'_, AppState>) -> bool {
    state.whisper.unload_model(&state.logs)
}

#[tauri::command]
pub fn set_auto_unload_minutes(minutes: u64, state: State<'_, AppState>) {
    state.whisper.set_auto_unload_minutes(minutes);
}

#[tauri::command]
pub fn set_minimize_to_tray(enabled: bool, state: State<'_, AppState>) {
    state.minimize_to_tray.store(enabled, Ordering::SeqCst);
}

// -----------------------------------------------------------------------------
// SQLite Projects, Versions & Settings
// -----------------------------------------------------------------------------

#[tauri::command]
pub async fn list_projects(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<ProjectMeta>, String> {
    let db = Arc::clone(&state.db);
    let lim = limit.unwrap_or(50);
    tokio::task::spawn_blocking(move || db.list_projects(lim))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn load_project(
    app: AppHandle,
    project_id: String,
    state: State<'_, AppState>,
) -> Result<Option<ProjectBundle>, String> {
    let db = Arc::clone(&state.db);
    let media_server = Arc::clone(&state.media_server);
    let mut bundle = tokio::task::spawn_blocking(move || db.load_project_bundle(&project_id))
        .await
        .map_err(|e| e.to_string())??;
    if let Some(ref mut b) = bundle {
        if let Some(ref mp) = b.project.media_path {
            let p = Path::new(mp);
            if p.is_file() {
                allow_media_path(&app, p);
            }
        }
        for v in &mut b.tts_versions {
            let p = Path::new(&v.audio_path);
            if p.is_file() {
                allow_media_path(&app, p);
                v.media_url = media_server.register_file(p);
            }
        }
    }
    Ok(bundle)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectArgs {
    pub title: String,
    pub media_path: Option<String>,
    pub media_filename: String,
    pub media_duration: f64,
    pub has_video: bool,
    pub dialect_id: String,
    pub model_id: String,
}

#[tauri::command]
pub fn create_project(
    app: AppHandle,
    args: CreateProjectArgs,
    state: State<'_, AppState>,
) -> Result<ProjectMeta, String> {
    if let Some(ref mp) = args.media_path {
        allow_media_path(&app, Path::new(mp));
    }
    state.db.create_project(
        &args.title,
        args.media_path.as_deref(),
        &args.media_filename,
        args.media_duration,
        args.has_video,
        &args.dialect_id,
        &args.model_id,
    )
}

#[tauri::command]
pub async fn rename_project(
    project_id: String,
    title: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || db.rename_project(&project_id, &title))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_project_export(
    export_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || db.delete_project_export(&export_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn delete_project(project_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.delete_project(&project_id)?;
    let tdir = takes_dir(&state.tts_dir, &project_id);
    if tdir.is_dir() {
        let _ = std::fs::remove_dir_all(&tdir);
    }
    Ok(())
}

#[tauri::command]
pub fn update_project_media(
    app: AppHandle,
    project_id: String,
    media_path: Option<String>,
    media_filename: String,
    media_duration: f64,
    has_video: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if let Some(ref mp) = media_path {
        allow_media_path(&app, Path::new(mp));
    }
    state.db.update_project_media(
        &project_id,
        media_path.as_deref(),
        &media_filename,
        media_duration,
        has_video,
    )
}

#[tauri::command]
pub async fn create_version(
    project_id: String,
    label: String,
    dialect_id: String,
    model_id: String,
    cues: Vec<SubtitleCue>,
    is_modified: bool,
    state: State<'_, AppState>,
) -> Result<VersionMeta, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || {
        db.create_version(&project_id, &label, &dialect_id, &model_id, &cues, is_modified)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_version_cues(
    project_id: String,
    version_id: String,
    cues: Vec<SubtitleCue>,
    is_modified: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || {
        db.save_version_cues(&project_id, &version_id, &cues, is_modified)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_version(
    version_id: String,
    state: State<'_, AppState>,
) -> Result<Option<VersionRecord>, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || db.get_version(&version_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn delete_version(
    project_id: String,
    version_id: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    state.db.delete_version(&project_id, &version_id)
}

#[tauri::command]
pub fn get_setting(key: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    state.db.get_setting(&key)
}

#[tauri::command]
pub fn set_setting(
    key: String,
    value_json: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.set_setting(&key, &value_json)
}

// -----------------------------------------------------------------------------
// Subtitle Disk Export & Import
// -----------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDiskArgs {
    pub dest_path: String,
    pub format: String, // srt | vtt | txt
    pub cues: Vec<SubtitleCue>,
    pub use_rtl_mark: bool,
    pub normalize_youtube: bool,
    pub overwrite: bool,
    pub project_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDiskResult {
    pub saved_path: String,
    pub cue_count: usize,
    pub export_record: Option<ProjectExportRecord>,
}

#[tauri::command]
pub async fn export_subtitles_to_path(
    args: ExportDiskArgs,
    state: State<'_, AppState>,
) -> Result<ExportDiskResult, String> {
    let db = Arc::clone(&state.db);
    let logs = Arc::clone(&state.logs);
    tokio::task::spawn_blocking(move || {
        let cues = if args.normalize_youtube {
            normalize_cues_for_youtube(&args.cues, 0.8, true)
        } else {
            args.cues
        };

        let fmt_lower = args.format.to_lowercase();
        let content = match fmt_lower.as_str() {
            "srt" => cues_to_srt(&cues, args.use_rtl_mark),
            "vtt" => cues_to_vtt(&cues, args.use_rtl_mark),
            "txt" => cues_to_txt(&cues),
            other => return Err(format!("تنسيق التصدير غير مدعوم: {other}")),
        };

        let target = resolve_versioned_path(Path::new(&args.dest_path), args.overwrite);
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&target, content.as_bytes())
            .map_err(|e| format!("فشل حفظ الملف على القرص: {e}"))?;

        let saved_path = target.to_string_lossy().to_string();
        let export_record = if let Some(ref pid) = args.project_id {
            db.record_project_export(pid, &saved_path, &fmt_lower, cues.len())
                .ok()
        } else {
            None
        };

        logs.log(
            "Export",
            "SUCCESS",
            format!(
                "Saved {} cues ({}) to {}",
                cues.len(),
                args.format.to_uppercase(),
                saved_path
            ),
        );

        Ok(ExportDiskResult {
            saved_path,
            cue_count: cues.len(),
            export_record,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSrtResult {
    pub filename: String,
    pub file_path: String,
    pub cues: Vec<SubtitleCue>,
}

#[tauri::command]
pub async fn import_srt_file(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<ImportedSrtResult, String> {
    let logs = Arc::clone(&state.logs);
    tokio::task::spawn_blocking(move || {
        let p = Path::new(&file_path);
        let content =
            std::fs::read_to_string(p).map_err(|e| format!("تعذر قراءة ملف SRT: {e}"))?;
        let cues = parse_srt(&content);
        let filename = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("subtitles.srt")
            .to_string();
        logs.log(
            "Import",
            "INFO",
            format!("Imported {} cues from '{}'", cues.len(), filename),
        );
        Ok(ImportedSrtResult {
            filename,
            file_path,
            cues,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// -----------------------------------------------------------------------------
// Batch Queue Commands
// -----------------------------------------------------------------------------

#[tauri::command]
pub fn list_batch_items(state: State<'_, AppState>) -> Result<Vec<BatchItem>, String> {
    state.db.list_batch_items()
}

#[tauri::command]
pub fn get_batch_running(state: State<'_, AppState>) -> bool {
    state.batch.is_running()
}

#[tauri::command]
pub fn enqueue_batch_items(
    paths: Vec<String>,
    dialect_id: String,
    model_id: String,
    preset: String,
    state: State<'_, AppState>,
) -> Result<Vec<BatchItem>, String> {
    let added = state
        .db
        .enqueue_batch_items(&paths, &dialect_id, &model_id, &preset)?;
    state.logs.log(
        "Batch",
        "INFO",
        format!("Added {} file(s) to batch queue", added.len()),
    );
    Ok(added)
}

#[tauri::command]
pub fn start_batch_queue(
    app: AppHandle,
    options: BatchRunOptions,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.batch.start(
        app,
        Arc::clone(&state.db),
        Arc::clone(&state.whisper),
        Arc::clone(&state.logs),
        state.models_dir.clone(),
        options,
    )
}

#[tauri::command]
pub fn stop_batch_queue(state: State<'_, AppState>) {
    state.batch.request_stop(&state.whisper);
}

#[tauri::command]
pub fn retry_batch_item(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.retry_batch_item(&id)
}

#[tauri::command]
pub fn remove_batch_item(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.remove_batch_item(&id)
}

#[tauri::command]
pub fn clear_finished_batch_items(state: State<'_, AppState>) -> Result<(), String> {
    state.db.clear_finished_batch_items()
}

// -----------------------------------------------------------------------------
// Logs & Telemetry
// -----------------------------------------------------------------------------

#[tauri::command]
pub fn get_logs(
    since_id: Option<u64>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Vec<LogEntry> {
    state.logs.list(since_id.unwrap_or(0), limit.unwrap_or(250))
}

#[tauri::command]
pub fn clear_logs(state: State<'_, AppState>) {
    state.logs.clear();
}

#[tauri::command]
pub fn log_app_event(
    source: String,
    level: String,
    message: String,
    state: State<'_, AppState>,
) {
    state.logs.log(&source, &level, message);
}

#[tauri::command]
pub async fn get_telemetry(state: State<'_, AppState>) -> Result<TelemetrySnapshot, String> {
    let whisper = Arc::clone(&state.whisper);
    tokio::task::spawn_blocking(move || {
        let (loaded_id, loaded_name) = whisper.loaded_model_info();
        TelemetrySnapshot {
            rss_mb: current_rss_mb(),
            loaded_model_id: loaded_id,
            loaded_model_name: loaded_name,
            physical_cores: num_cpus::get_physical().max(1),
            logical_cores: num_cpus::get().max(1),
            last_rtf: whisper.last_rtf(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}
