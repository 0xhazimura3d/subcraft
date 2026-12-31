pub mod audio_dsp;
pub mod batch;
pub mod commands;
pub mod db;
pub mod dialects;
pub mod logs;
pub mod media;
pub mod media_server;
pub mod models;
pub mod srt;
pub mod whisper_engine;

use crate::batch::BatchRunner;
use crate::commands::AppState;
use crate::db::Database;
use crate::logs::LogStore;
use crate::media_server::MediaServer;
use crate::models::DownloadManager;
use crate::whisper_engine::WhisperEngine;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};

fn resolve_data_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".local/share")
    });
    let dir = base.join("subcraft");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = resolve_data_dir();
    let models_dir = data_dir.join("models");
    let peaks_dir = data_dir.join("peaks");
    let _ = std::fs::create_dir_all(&models_dir);
    let _ = std::fs::create_dir_all(&peaks_dir);

    let db_path = data_dir.join("subcraft.db");
    let db = Arc::new(
        Database::open(&db_path).expect("Failed to open SubCraft local SQLite database"),
    );
    let _ = db.reset_interrupted_running_items();

    let whisper = Arc::new(WhisperEngine::default());
    let downloads = Arc::new(DownloadManager::default());
    let batch = Arc::new(BatchRunner::default());
    let logs = Arc::new(LogStore::default());
    let media_server = Arc::new(
        MediaServer::start().expect("Failed to start SubCraft local HTTP media server"),
    );

    logs.log(
        "Core",
        "INFO",
        format!(
            "SubCraft Desktop Studio initialized (Pure Rust whisper.cpp | data={})",
            data_dir.display()
        ),
    );

    let state = AppState {
        data_dir,
        models_dir,
        peaks_dir,
        db: Arc::clone(&db),
        whisper: Arc::clone(&whisper),
        downloads,
        batch: Arc::clone(&batch),
        logs: Arc::clone(&logs),
        media_server,
        minimize_to_tray: AtomicBool::new(false),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .manage(state)
        .setup(move |app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;

            logs.attach_app(app.handle().clone());

            // Background idle RAM watchdog (checks every 30s)
            let whisper_wd = Arc::clone(&whisper);
            let logs_wd = Arc::clone(&logs);
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(30));
                loop {
                    interval.tick().await;
                    whisper_wd.check_idle_unload(&logs_wd);
                }
            });

            // System tray icon with Show & Quit actions
            let show_item = MenuItem::with_id(app, "show", "Show SubCraft", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("SubCraft")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let tray_enabled = state.minimize_to_tray.load(Ordering::Relaxed);
                if tray_enabled && (state.batch.is_running() || state.whisper.is_busy()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dialects,
            commands::list_models,
            commands::download_model,
            commands::cancel_model_download,
            commands::delete_model,
            commands::probe_media_file,
            commands::allow_asset_file,
            commands::register_media_file,
            commands::get_waveform_peaks,
            commands::export_enhanced_audio,
            commands::transcribe_file_stream,
            commands::cancel_transcription,
            commands::unload_whisper_model,
            commands::set_auto_unload_minutes,
            commands::set_minimize_to_tray,
            commands::list_projects,
            commands::load_project,
            commands::create_project,
            commands::rename_project,
            commands::delete_project,
            commands::delete_project_export,
            commands::update_project_media,
            commands::create_version,
            commands::save_version_cues,
            commands::get_version,
            commands::delete_version,
            commands::get_setting,
            commands::set_setting,
            commands::export_subtitles_to_path,
            commands::import_srt_file,
            commands::list_batch_items,
            commands::get_batch_running,
            commands::enqueue_batch_items,
            commands::start_batch_queue,
            commands::stop_batch_queue,
            commands::retry_batch_item,
            commands::remove_batch_item,
            commands::clear_finished_batch_items,
            commands::get_logs,
            commands::clear_logs,
            commands::log_app_event,
            commands::get_telemetry,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SubCraft");
}
