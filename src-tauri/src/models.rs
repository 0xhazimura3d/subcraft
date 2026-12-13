//! GGML Whisper model catalog (Q5 quantized defaults + optional F16 + native Silero VAD),
//! local disk cache inspection, and async cancellable streaming downloads with resume support.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

pub const VAD_MODEL_ID: &str = "silero-vad";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalogEntry {
    pub id: String,
    pub name_en: String,
    pub name_ar: String,
    pub filename: String,
    pub url: String,
    pub quantized: bool,
    pub is_vad: bool,
    pub estimated_mb: u64,
    pub ram_estimate: String,
    pub speed_label: String,
    pub quality_tier: String, // starter | balanced | high | max | vad
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    #[serde(flatten)]
    pub entry: ModelCatalogEntry,
    pub downloaded: bool,
    pub size_bytes: u64,
    pub local_path: Option<String>,
    pub loaded_in_ram: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalogResponse {
    pub models: Vec<ModelStatus>,
    pub vad_model: ModelStatus,
    pub has_any_whisper_model: bool,
    pub models_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownloadEvent {
    pub model_id: String,
    pub phase: String, // starting | downloading | completed | cancelled | error
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub message: Option<String>,
}

pub fn catalog_entries() -> Vec<ModelCatalogEntry> {
    const BASE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
    vec![
        // --- Quantized Q5 Defaults (Best for 8 GB RAM & CPU AVX2) ---
        ModelCatalogEntry {
            id: "tiny-q5_1".into(),
            name_en: "Tiny Q5 (Ultra-Fast / Draft)".into(),
            name_ar: "Tiny Q5 (فائق السرعة / مسودة)".into(),
            filename: "ggml-tiny-q5_1.bin".into(),
            url: format!("{BASE}/ggml-tiny-q5_1.bin"),
            quantized: true,
            is_vad: false,
            estimated_mb: 32,
            ram_estimate: "~180 MB".into(),
            speed_label: "12x".into(),
            quality_tier: "starter".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "base-q5_1".into(),
            name_en: "Base Q5 (Very Fast)".into(),
            name_ar: "Base Q5 (سريع جداً)".into(),
            filename: "ggml-base-q5_1.bin".into(),
            url: format!("{BASE}/ggml-base-q5_1.bin"),
            quantized: true,
            is_vad: false,
            estimated_mb: 60,
            ram_estimate: "~260 MB".into(),
            speed_label: "8x".into(),
            quality_tier: "starter".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "small-q5_1".into(),
            name_en: "Small Q5 (Fast CPU Starter)".into(),
            name_ar: "Small Q5 (الأفضل كبداية سريعة على CPU)".into(),
            filename: "ggml-small-q5_1.bin".into(),
            url: format!("{BASE}/ggml-small-q5_1.bin"),
            quantized: true,
            is_vad: false,
            estimated_mb: 190,
            ram_estimate: "~550 MB".into(),
            speed_label: "4.5x".into(),
            quality_tier: "balanced".into(),
            recommended: true,
        },
        ModelCatalogEntry {
            id: "medium-q5_0".into(),
            name_en: "Medium Q5 (High Dialect Accuracy)".into(),
            name_ar: "Medium Q5 (دقة عالية للهجات)".into(),
            filename: "ggml-medium-q5_0.bin".into(),
            url: format!("{BASE}/ggml-medium-q5_0.bin"),
            quantized: true,
            is_vad: false,
            estimated_mb: 539,
            ram_estimate: "~1.2 GB".into(),
            speed_label: "2x".into(),
            quality_tier: "high".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "large-v3-turbo-q5_0".into(),
            name_en: "Large-v3 Turbo Q5 (Best Arabic / RAM Balance)".into(),
            name_ar: "Large-v3 Turbo Q5 (أفضل دقة عربية مع رام خفيف)".into(),
            filename: "ggml-large-v3-turbo-q5_0.bin".into(),
            url: format!("{BASE}/ggml-large-v3-turbo-q5_0.bin"),
            quantized: true,
            is_vad: false,
            estimated_mb: 574,
            ram_estimate: "~1.3 GB".into(),
            speed_label: "3x".into(),
            quality_tier: "max".into(),
            recommended: true,
        },
        ModelCatalogEntry {
            id: "large-v3-q5_0".into(),
            name_en: "Large-v3 Q5 (Max Accuracy Quantized)".into(),
            name_ar: "Large-v3 Q5 (أعلى دقة مضغوط)".into(),
            filename: "ggml-large-v3-q5_0.bin".into(),
            url: format!("{BASE}/ggml-large-v3-q5_0.bin"),
            quantized: true,
            is_vad: false,
            estimated_mb: 1080,
            ram_estimate: "~2.1 GB".into(),
            speed_label: "1.2x".into(),
            quality_tier: "max".into(),
            recommended: false,
        },
        // --- Full Precision F16 Variants (Optional Toggle) ---
        ModelCatalogEntry {
            id: "tiny".into(),
            name_en: "Tiny F16 (Unquantized)".into(),
            name_ar: "Tiny F16 (دقة كاملة)".into(),
            filename: "ggml-tiny.bin".into(),
            url: format!("{BASE}/ggml-tiny.bin"),
            quantized: false,
            is_vad: false,
            estimated_mb: 78,
            ram_estimate: "~300 MB".into(),
            speed_label: "10x".into(),
            quality_tier: "starter".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "base".into(),
            name_en: "Base F16 (Unquantized)".into(),
            name_ar: "Base F16 (دقة كاملة)".into(),
            filename: "ggml-base.bin".into(),
            url: format!("{BASE}/ggml-base.bin"),
            quantized: false,
            is_vad: false,
            estimated_mb: 148,
            ram_estimate: "~420 MB".into(),
            speed_label: "7x".into(),
            quality_tier: "starter".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "small".into(),
            name_en: "Small F16 (Unquantized)".into(),
            name_ar: "Small F16 (دقة كاملة)".into(),
            filename: "ggml-small.bin".into(),
            url: format!("{BASE}/ggml-small.bin"),
            quantized: false,
            is_vad: false,
            estimated_mb: 488,
            ram_estimate: "~1.0 GB".into(),
            speed_label: "3.5x".into(),
            quality_tier: "balanced".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "medium".into(),
            name_en: "Medium F16 (Unquantized)".into(),
            name_ar: "Medium F16 (دقة كاملة)".into(),
            filename: "ggml-medium.bin".into(),
            url: format!("{BASE}/ggml-medium.bin"),
            quantized: false,
            is_vad: false,
            estimated_mb: 1530,
            ram_estimate: "~2.6 GB".into(),
            speed_label: "1.6x".into(),
            quality_tier: "high".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "large-v3-turbo".into(),
            name_en: "Large-v3 Turbo F16 (Unquantized)".into(),
            name_ar: "Large-v3 Turbo F16 (دقة كاملة)".into(),
            filename: "ggml-large-v3-turbo.bin".into(),
            url: format!("{BASE}/ggml-large-v3-turbo.bin"),
            quantized: false,
            is_vad: false,
            estimated_mb: 1620,
            ram_estimate: "~2.8 GB".into(),
            speed_label: "2.3x".into(),
            quality_tier: "max".into(),
            recommended: false,
        },
        ModelCatalogEntry {
            id: "large-v3".into(),
            name_en: "Large-v3 F16 (Maximum Precision)".into(),
            name_ar: "Large-v3 F16 (أقصى دقة بدون ضغط)".into(),
            filename: "ggml-large-v3.bin".into(),
            url: format!("{BASE}/ggml-large-v3.bin"),
            quantized: false,
            is_vad: false,
            estimated_mb: 3095,
            ram_estimate: "~4.8 GB".into(),
            speed_label: "0.9x".into(),
            quality_tier: "max".into(),
            recommended: false,
        },
    ]
}

pub fn vad_catalog_entry() -> ModelCatalogEntry {
    ModelCatalogEntry {
        id: VAD_MODEL_ID.into(),
        name_en: "Silero VAD v5.1.2 (Silence Filter)".into(),
        name_ar: "Silero VAD (فلتر الصمت ومنع الهلوسة)".into(),
        filename: "ggml-silero-v5.1.2.bin".into(),
        url: "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin".into(),
        quantized: false,
        is_vad: true,
        estimated_mb: 2,
        ram_estimate: "~15 MB".into(),
        speed_label: "Instant".into(),
        quality_tier: "vad".into(),
        recommended: true,
    }
}

pub fn find_catalog_entry(model_id: &str) -> Option<ModelCatalogEntry> {
    if model_id == VAD_MODEL_ID {
        return Some(vad_catalog_entry());
    }
    catalog_entries().into_iter().find(|e| e.id == model_id)
}

pub fn model_file_path(models_dir: &Path, entry: &ModelCatalogEntry) -> PathBuf {
    models_dir.join(&entry.filename)
}

pub fn inspect_catalog(models_dir: &Path, loaded_model_id: Option<&str>) -> ModelCatalogResponse {
    let _ = std::fs::create_dir_all(models_dir);

    let to_status = |entry: ModelCatalogEntry| -> ModelStatus {
        let p = model_file_path(models_dir, &entry);
        let meta = std::fs::metadata(&p).ok();
        let downloaded = meta.as_ref().is_some_and(|m| m.is_file() && m.len() > 1024);
        let size_bytes = meta.map(|m| m.len()).unwrap_or(0);
        let loaded_in_ram = loaded_model_id == Some(entry.id.as_str());
        ModelStatus {
            entry,
            downloaded,
            size_bytes,
            local_path: if downloaded {
                Some(p.to_string_lossy().to_string())
            } else {
                None
            },
            loaded_in_ram,
        }
    };

    let models: Vec<ModelStatus> = catalog_entries().into_iter().map(to_status).collect();
    let has_any_whisper_model = models.iter().any(|m| m.downloaded);
    let vad_model = to_status(vad_catalog_entry());

    ModelCatalogResponse {
        models,
        vad_model,
        has_any_whisper_model,
        models_dir: models_dir.to_string_lossy().to_string(),
    }
}

pub struct DownloadManager {
    active: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self {
            active: Mutex::new(HashMap::new()),
        }
    }
}

impl DownloadManager {
    pub fn cancel(&self, model_id: &str) -> bool {
        if let Ok(map) = self.active.lock() {
            if let Some(flag) = map.get(model_id) {
                flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub async fn download_model(
        &self,
        model_id: &str,
        models_dir: &Path,
        on_event: Channel<ModelDownloadEvent>,
    ) -> Result<PathBuf, String> {
        let entry = find_catalog_entry(model_id)
            .ok_or_else(|| format!("نموذج غير معروف: {model_id}"))?;
        let _ = std::fs::create_dir_all(models_dir);
        let dest = model_file_path(models_dir, &entry);
        if dest.is_file() && std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0) > 1024 {
            let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
            let _ = on_event.send(ModelDownloadEvent {
                model_id: model_id.to_string(),
                phase: "completed".into(),
                downloaded_bytes: size,
                total_bytes: size,
                percent: 100.0,
                speed_bps: 0.0,
                eta_secs: Some(0.0),
                message: Some("النموذج محمّل بالفعل".into()),
            });
            return Ok(dest);
        }

        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            let mut map = self.active.lock().map_err(|e| e.to_string())?;
            if map.contains_key(model_id) {
                return Err("جاري تحميل هذا النموذج بالفعل".into());
            }
            map.insert(model_id.to_string(), Arc::clone(&cancel_flag));
        }

        let res = self
            .download_inner(&entry, &dest, &cancel_flag, &on_event)
            .await;

        if let Ok(mut map) = self.active.lock() {
            map.remove(model_id);
        }
        res
    }

    async fn download_inner(
        &self,
        entry: &ModelCatalogEntry,
        dest: &Path,
        cancel_flag: &AtomicBool,
        on_event: &Channel<ModelDownloadEvent>,
    ) -> Result<PathBuf, String> {
        let part_path = dest.with_extension("bin.part");
        let existing_bytes = tokio::fs::metadata(&part_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        let _ = on_event.send(ModelDownloadEvent {
            model_id: entry.id.clone(),
            phase: "starting".into(),
            downloaded_bytes: existing_bytes,
            total_bytes: entry.estimated_mb * 1024 * 1024,
            percent: 0.0,
            speed_bps: 0.0,
            eta_secs: None,
            message: Some(format!("جاري الاتصال لتحميل {}...", entry.filename)),
        });

        let client = reqwest::Client::builder()
            .user_agent("SubCraft/1.0")
            .build()
            .map_err(|e| e.to_string())?;

        let mut req = client.get(&entry.url);
        if existing_bytes > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={existing_bytes}-"));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("فشل الاتصال بـ Hugging Face: {e}"))?;

        let status = resp.status();
        let (mut downloaded, total_bytes, mut file) = if status == reqwest::StatusCode::PARTIAL_CONTENT {
            let content_len = resp.content_length().unwrap_or(0);
            let f = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&part_path)
                .await
                .map_err(|e| e.to_string())?;
            (existing_bytes, existing_bytes + content_len, f)
        } else if status.is_success() {
            let total = resp
                .content_length()
                .unwrap_or(entry.estimated_mb * 1024 * 1024);
            let f = tokio::fs::File::create(&part_path)
                .await
                .map_err(|e| e.to_string())?;
            (0u64, total, f)
        } else {
            return Err(format!("HTTP error {} أثناء تحميل النموذج", status.as_u16()));
        };

        let started_bytes = downloaded;
        let started_at = Instant::now();
        let mut last_emit = Instant::now();
        let mut stream = resp.bytes_stream();

        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = file.flush().await;
                let _ = on_event.send(ModelDownloadEvent {
                    model_id: entry.id.clone(),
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
                    message: Some("تم إيقاف التحميل مؤقتاً (يمكن الاستكمال لاحقاً)".into()),
                });
                return Err("cancelled".into());
            }

            let chunk = chunk_res.map_err(|e| format!("انقطع التحميل: {e}"))?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            downloaded += chunk.len() as u64;

            if last_emit.elapsed().as_millis() >= 250 {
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
                    ((downloaded as f64 / total_bytes as f64) * 100.0).min(99.9)
                } else {
                    0.0
                };
                let _ = on_event.send(ModelDownloadEvent {
                    model_id: entry.id.clone(),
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
        drop(file);
        tokio::fs::rename(&part_path, dest)
            .await
            .map_err(|e| format!("فشل حفظ ملف النموذج النهائي: {e}"))?;

        let _ = on_event.send(ModelDownloadEvent {
            model_id: entry.id.clone(),
            phase: "completed".into(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 100.0,
            speed_bps: 0.0,
            eta_secs: Some(0.0),
            message: Some("اكتمل تحميل النموذج بنجاح".into()),
        });

        Ok(dest.to_path_buf())
    }
}

pub fn delete_model_file(models_dir: &Path, model_id: &str) -> Result<(), String> {
    let entry = find_catalog_entry(model_id)
        .ok_or_else(|| format!("نموذج غير معروف: {model_id}"))?;
    let dest = model_file_path(models_dir, &entry);
    let part = dest.with_extension("bin.part");
    if dest.exists() {
        std::fs::remove_file(&dest).map_err(|e| e.to_string())?;
    }
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_quantized_and_f16_entries_and_vad() {
        let entries = catalog_entries();
        assert!(entries.iter().any(|e| e.id == "small-q5_1" && e.quantized));
        assert!(entries.iter().any(|e| e.id == "large-v3-turbo-q5_0" && e.quantized));
        assert!(entries.iter().any(|e| e.id == "large-v3" && !e.quantized));
        assert!(find_catalog_entry(VAD_MODEL_ID).unwrap().is_vad);
    }

    #[test]
    fn inspects_empty_and_populated_cache_dirs() {
        let tmp = std::env::temp_dir().join(format!("subcraft_models_{}", uuid::Uuid::new_v4()));
        let empty = inspect_catalog(&tmp, None);
        assert!(!empty.has_any_whisper_model);

        let entry = find_catalog_entry("tiny-q5_1").unwrap();
        let file = model_file_path(&tmp, &entry);
        std::fs::write(&file, vec![0u8; 4096]).unwrap();

        let populated = inspect_catalog(&tmp, Some("tiny-q5_1"));
        assert!(populated.has_any_whisper_model);
        let m = populated.models.iter().find(|m| m.entry.id == "tiny-q5_1").unwrap();
        assert!(m.downloaded);
        assert!(m.loaded_in_ram);

        delete_model_file(&tmp, "tiny-q5_1").unwrap();
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
