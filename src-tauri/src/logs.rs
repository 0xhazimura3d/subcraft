//! Structured ring-buffer logger and process RAM/CPU telemetry for SubCraft.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};
use tauri::{AppHandle, Emitter};

const MAX_LOG_ENTRIES: usize = 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: u64,
    pub timestamp: String,
    pub source: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub rss_mb: f64,
    pub loaded_model_id: Option<String>,
    pub loaded_model_name: Option<String>,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub last_rtf: Option<f64>,
}

pub struct LogStore {
    next_id: AtomicU64,
    entries: Mutex<VecDeque<LogEntry>>,
    app_handle: Mutex<Option<AppHandle>>,
}

impl Default for LogStore {
    fn default() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            entries: Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES)),
            app_handle: Mutex::new(None),
        }
    }
}

impl LogStore {
    pub fn attach_app(&self, handle: AppHandle) {
        if let Ok(mut guard) = self.app_handle.lock() {
            *guard = Some(handle);
        }
    }

    pub fn log(&self, source: &str, level: &str, message: impl Into<String>) -> LogEntry {
        let entry = LogEntry {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            timestamp: Utc::now().format("%H:%M:%S").to_string(),
            source: source.to_string(),
            level: level.to_uppercase(),
            message: message.into(),
        };

        if let Ok(mut buf) = self.entries.lock() {
            if buf.len() >= MAX_LOG_ENTRIES {
                buf.pop_front();
            }
            buf.push_back(entry.clone());
        }

        if let Ok(guard) = self.app_handle.lock() {
            if let Some(app) = guard.as_ref() {
                let _ = app.emit("log-entry", &entry);
            }
        }

        entry
    }

    pub fn list(&self, since_id: u64, limit: usize) -> Vec<LogEntry> {
        let Ok(buf) = self.entries.lock() else {
            return Vec::new();
        };
        let filtered: Vec<LogEntry> = buf
            .iter()
            .filter(|e| e.id > since_id)
            .cloned()
            .collect();
        if filtered.len() > limit {
            filtered[filtered.len() - limit..].to_vec()
        } else {
            filtered
        }
    }

    pub fn clear(&self) {
        if let Ok(mut buf) = self.entries.lock() {
            buf.clear();
        }
    }
}

/// Read current process Resident Set Size (RSS) in megabytes.
/// On Linux reads `/proc/self/statm` with zero external crate overhead.
pub fn current_rss_mb() -> f64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(statm) = std::fs::read_to_string("/proc/self/statm") {
            let mut parts = statm.split_whitespace();
            let _size = parts.next();
            if let Some(rss_pages_str) = parts.next() {
                if let Ok(rss_pages) = rss_pages_str.parse::<u64>() {
                    // Standard 4 KiB pages on x86_64/arm64 Linux
                    let bytes = rss_pages * 4096;
                    return ((bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
                }
            }
        }
        0.0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0.0
    }
}
