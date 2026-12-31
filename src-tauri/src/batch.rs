//! Sequential multi-file Batch Transcription Queue Runner.
//!
//! Processes queued files one-by-one (keeping the active GGML Whisper model hot in RAM
//! for 8 GB RAM safety), skips failed items with detailed errors, persists each completed
//! file as a Recent Project in SQLite, optionally auto-exports a collision-safe `.srt`
//! beside each source media file, and fires a native OS notification on completion.

use crate::audio_dsp::EnhanceParams;
use crate::db::{BatchItem, Database};
use crate::logs::LogStore;
use crate::media::probe_media;
use crate::srt::{cues_to_srt, resolve_versioned_path};
use crate::whisper_engine::{TranscribeEvent, TranscribeOptions, WhisperEngine};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRunOptions {
    pub auto_export_srt: bool,
    pub use_rtl_mark: bool,
    pub max_chars: usize,
    pub max_duration: f64,
    pub cpu_threads: Option<usize>,
    pub use_vad: bool,
    #[serde(default)]
    pub enhance: Option<EnhanceParams>,
    pub notify_on_complete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchProgressPayload {
    pub running: bool,
    pub active_item_id: Option<String>,
    pub items: Vec<BatchItem>,
    pub succeeded: usize,
    pub failed: usize,
}

pub struct BatchRunner {
    running: AtomicBool,
    stop_requested: AtomicBool,
}

impl Default for BatchRunner {
    fn default() -> Self {
        Self {
            running: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
        }
    }
}

impl BatchRunner {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn request_stop(&self, whisper: &WhisperEngine) {
        self.stop_requested.store(true, Ordering::SeqCst);
        whisper.request_cancel();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(
        self: &Arc<Self>,
        app: AppHandle,
        db: Arc<Database>,
        whisper: Arc<WhisperEngine>,
        logs: Arc<LogStore>,
        models_dir: PathBuf,
        opts: BatchRunOptions,
    ) -> Result<(), String> {
        if self
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("قائمة الانتظار قيد التشغيل بالفعل".into());
        }
        self.stop_requested.store(false, Ordering::SeqCst);

        let runner = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            let mut succeeded = 0usize;
            let mut failed = 0usize;

            logs.log("Batch", "INFO", "Started sequential batch transcription queue");

            loop {
                if runner.stop_requested.load(Ordering::Relaxed) {
                    logs.log("Batch", "WARN", "Batch queue stopped by user");
                    break;
                }

                let items = match db.list_batch_items() {
                    Ok(v) => v,
                    Err(e) => {
                        logs.log("Batch", "ERROR", format!("Failed reading batch queue: {e}"));
                        break;
                    }
                };

                let next = items.into_iter().find(|it| it.status == "pending");
                let Some(item) = next else {
                    break;
                };

                let _ = db.update_batch_item_status(&item.id, "running", 2.0, None, None, None);
                emit_snapshot(&app, &db, true, Some(item.id.clone()), succeeded, failed);

                let item_id = item.id.clone();
                let item_path = item.file_path.clone();
                let item_filename = item.filename.clone();
                let dialect_id = item.dialect_id.clone();
                let model_id = item.model_id.clone();
                let preset = item.preset.clone();

                let db_inner = Arc::clone(&db);
                let whisper_inner = Arc::clone(&whisper);
                let logs_inner = Arc::clone(&logs);
                let app_inner = app.clone();
                let models_dir_inner = models_dir.clone();
                let opts_clone = opts.clone();

                let job_res = tokio::task::spawn_blocking(move || {
                    let probe = probe_media(Path::new(&item_path))?;
                    let t_opts = TranscribeOptions {
                        file_path: item_path.clone(),
                        dialect_id: dialect_id.clone(),
                        model_id: model_id.clone(),
                        custom_prompt: String::new(),
                        extra_keywords: String::new(),
                        preset: preset.clone(),
                        max_chars: opts_clone.max_chars,
                        max_duration: opts_clone.max_duration,
                        cpu_threads: opts_clone.cpu_threads,
                        use_vad: opts_clone.use_vad,
                        enhance: opts_clone.enhance.clone(),
                    };

                    let db_cb = Arc::clone(&db_inner);
                    let app_cb = app_inner.clone();
                    let id_cb = item_id.clone();
                    let mut last_pct = 0.0f64;

                    let result = whisper_inner.transcribe_blocking(
                        &t_opts,
                        &models_dir_inner,
                        &logs_inner,
                        move |ev| {
                            let pct = match &ev {
                                TranscribeEvent::Status { progress, .. } => *progress,
                                TranscribeEvent::Info { progress, .. } => *progress,
                                TranscribeEvent::CueBatch { progress, .. } => *progress,
                                _ => return,
                            };
                            if (pct - last_pct).abs() >= 2.0 {
                                last_pct = pct;
                                let _ = db_cb.update_batch_item_status(
                                    &id_cb, "running", pct, None, None, None,
                                );
                                emit_snapshot(
                                    &app_cb,
                                    &db_cb,
                                    true,
                                    Some(id_cb.clone()),
                                    succeeded,
                                    failed,
                                );
                            }
                        },
                    )?;

                    if result.cancelled {
                        return Err("cancelled".to_string());
                    }

                    // Persist as a new Recent Project + Version #1
                    let title = Path::new(&item_filename)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&item_filename)
                        .to_string();
                    let prj = db_inner.create_project(
                        &title,
                        Some(&item_path),
                        &item_filename,
                        probe.duration,
                        probe.has_video,
                        &dialect_id,
                        &model_id,
                    )?;
                    let _ = db_inner.create_version(
                        &prj.id,
                        &format!("Batch ({model_id})"),
                        &dialect_id,
                        &model_id,
                        &result.cues,
                        false,
                    )?;

                    // Optional collision-safe auto-export .srt beside source video
                    let mut export_path_str: Option<String> = None;
                    if opts_clone.auto_export_srt {
                        let src = Path::new(&item_path);
                        let parent = src.parent().unwrap_or_else(|| Path::new("."));
                        let stem = src
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("subtitles");
                        let desired = parent.join(format!("{stem}.srt"));
                        let final_path = resolve_versioned_path(&desired, false);
                        let content = cues_to_srt(&result.cues, opts_clone.use_rtl_mark);
                        std::fs::write(&final_path, content.as_bytes())
                            .map_err(|e| format!("فشل تصدير ملف SRT التلقائي: {e}"))?;
                        let path_s = final_path.to_string_lossy().to_string();
                        let _ = db_inner.record_project_export(
                            &prj.id,
                            &path_s,
                            "srt",
                            result.cues.len(),
                        );
                        export_path_str = Some(path_s);
                    }

                    Ok((prj.id, export_path_str))
                })
                .await;

                match job_res {
                    Ok(Ok((prj_id, exp_path))) => {
                        succeeded += 1;
                        let _ = db.update_batch_item_status(
                            &item.id,
                            "completed",
                            100.0,
                            None,
                            Some(&prj_id),
                            exp_path.as_deref(),
                        );
                        logs.log(
                            "Batch",
                            "SUCCESS",
                            format!("Completed '{}'", item.filename),
                        );
                    }
                    Ok(Err(err)) if err == "cancelled" => {
                        let _ = db.update_batch_item_status(
                            &item.id,
                            "cancelled",
                            0.0,
                            Some("تم الإيقاف"),
                            None,
                            None,
                        );
                        break;
                    }
                    Ok(Err(err)) => {
                        failed += 1;
                        let _ = db.update_batch_item_status(
                            &item.id,
                            "failed",
                            0.0,
                            Some(&err),
                            None,
                            None,
                        );
                        logs.log(
                            "Batch",
                            "ERROR",
                            format!("Skipped '{}' due to error: {err}", item.filename),
                        );
                    }
                    Err(join_err) => {
                        failed += 1;
                        let msg = join_err.to_string();
                        let _ = db.update_batch_item_status(
                            &item.id,
                            "failed",
                            0.0,
                            Some(&msg),
                            None,
                            None,
                        );
                    }
                }

                emit_snapshot(&app, &db, true, None, succeeded, failed);
            }

            runner.running.store(false, Ordering::SeqCst);
            emit_snapshot(&app, &db, false, None, succeeded, failed);
            let _ = app.emit("projects-changed", ());

            if opts.notify_on_complete && (succeeded > 0 || failed > 0) {
                let body = if failed == 0 {
                    format!("اكتمل تفريغ {succeeded} ملف بنجاح.")
                } else {
                    format!("اكتملت القائمة: {succeeded} نجح، {failed} فشل.")
                };
                let _ = app
                    .notification()
                    .builder()
                    .title("SubCraft — Batch Complete")
                    .body(&body)
                    .show();
            }
        });

        Ok(())
    }
}

fn emit_snapshot(
    app: &AppHandle,
    db: &Database,
    running: bool,
    active_item_id: Option<String>,
    succeeded: usize,
    failed: usize,
) {
    let items = db.list_batch_items().unwrap_or_default();
    let _ = app.emit(
        "batch-progress",
        BatchProgressPayload {
            running,
            active_item_id,
            items,
            succeeded,
            failed,
        },
    );
}
