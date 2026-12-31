//! Local SQLite persistence (WAL mode) for projects, version snapshots, user settings,
//! and sequential batch transcription queue items.

use crate::srt::SubtitleCue;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectExportRecord {
    pub id: String,
    pub project_id: String,
    pub file_path: String,
    pub format: String,
    pub cue_count: usize,
    pub exported_at: i64,
    pub exists_on_disk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsProjectPayload {
    pub text: String,
    #[serde(default)]
    pub engine_id: Option<String>,
    pub voice_id: String,
    #[serde(default)]
    pub language: Option<String>,
    pub speed: f32,
    pub pitch_semitones: f32,
    pub noise_scale: f32,
    #[serde(default)]
    pub quality_steps: Option<usize>,
    pub sentence_silence: f32,
    pub apply_enhance: bool,
    #[serde(default)]
    pub reference_audio_path: Option<String>,
    #[serde(default)]
    pub emotion: Option<String>,
    #[serde(default)]
    pub last_preview_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub id: String,
    pub title: String,
    #[serde(default = "default_project_type")]
    pub project_type: String, // "subtitle" | "tts"
    pub media_path: Option<String>,
    pub media_filename: String,
    pub media_duration: f64,
    pub has_video: bool,
    pub dialect_id: String,
    pub model_id: String,
    pub active_version_id: Option<String>,
    pub last_export_path: Option<String>,
    pub exports: Vec<ProjectExportRecord>,
    pub cue_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_payload: Option<TtsProjectPayload>,
    pub created_at: i64,
    pub updated_at: i64,
}

fn default_project_type() -> String {
    "subtitle".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionMeta {
    pub id: String,
    pub project_id: String,
    pub version_number: i64,
    pub label: String,
    pub dialect_id: String,
    pub model_id: String,
    pub is_modified: bool,
    pub cue_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRecord {
    #[serde(flatten)]
    pub meta: VersionMeta,
    pub cues: Vec<SubtitleCue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsAudioVersion {
    pub id: String,
    pub project_id: String,
    pub version_number: i64,
    pub label: String,
    pub notes: String,
    pub audio_path: String,
    #[serde(default)]
    pub media_url: Option<String>,
    pub exists_on_disk: bool,
    pub size_bytes: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f64,
    pub elapsed_ms: u64,
    pub enhanced: bool,
    pub pinned: bool,
    pub payload: TtsProjectPayload,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBundle {
    pub project: ProjectMeta,
    pub versions: Vec<VersionMeta>,
    pub active_version: Option<VersionRecord>,
    #[serde(default)]
    pub tts_versions: Vec<TtsAudioVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItem {
    pub id: String,
    pub file_path: String,
    pub filename: String,
    pub dialect_id: String,
    pub model_id: String,
    pub preset: String,
    pub status: String, // pending | running | completed | failed | cancelled
    pub progress: f64,
    pub error_msg: Option<String>,
    pub project_id: Option<String>,
    pub export_path: Option<String>,
    pub position: i64,
    pub created_at: i64,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, rusqlite::Error> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                project_type TEXT NOT NULL DEFAULT 'subtitle',
                media_path TEXT,
                media_filename TEXT NOT NULL DEFAULT '',
                media_duration REAL NOT NULL DEFAULT 0.0,
                has_video INTEGER NOT NULL DEFAULT 0,
                dialect_id TEXT NOT NULL DEFAULT 'egyptian',
                model_id TEXT NOT NULL DEFAULT 'small-q5_1',
                active_version_id TEXT,
                last_export_path TEXT,
                tts_payload_json TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS versions (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                version_number INTEGER NOT NULL,
                label TEXT NOT NULL,
                dialect_id TEXT NOT NULL,
                model_id TEXT NOT NULL,
                is_modified INTEGER NOT NULL DEFAULT 0,
                cue_count INTEGER NOT NULL DEFAULT 0,
                cues_json TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_versions_project ON versions(project_id, version_number DESC);

            CREATE TABLE IF NOT EXISTS tts_versions (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                version_number INTEGER NOT NULL,
                label TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                audio_path TEXT NOT NULL,
                sample_rate INTEGER NOT NULL DEFAULT 24000,
                channels INTEGER NOT NULL DEFAULT 1,
                duration_secs REAL NOT NULL DEFAULT 0.0,
                elapsed_ms INTEGER NOT NULL DEFAULT 0,
                enhanced INTEGER NOT NULL DEFAULT 0,
                pinned INTEGER NOT NULL DEFAULT 0,
                payload_json TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_tts_versions_project ON tts_versions(project_id, version_number DESC);

            CREATE TABLE IF NOT EXISTS project_exports (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                file_path TEXT NOT NULL,
                format TEXT NOT NULL,
                cue_count INTEGER NOT NULL DEFAULT 0,
                exported_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_project_exports_project ON project_exports(project_id, exported_at DESC);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS batch_items (
                id TEXT PRIMARY KEY,
                file_path TEXT NOT NULL,
                filename TEXT NOT NULL,
                dialect_id TEXT NOT NULL,
                model_id TEXT NOT NULL,
                preset TEXT NOT NULL DEFAULT 'balanced',
                status TEXT NOT NULL DEFAULT 'pending',
                progress REAL NOT NULL DEFAULT 0.0,
                error_msg TEXT,
                project_id TEXT,
                export_path TEXT,
                position INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_batch_position ON batch_items(position ASC);
            ",
        )?;

        // Safe additive migrations for existing SQLite databases
        let _ = conn.execute(
            "ALTER TABLE projects ADD COLUMN project_type TEXT NOT NULL DEFAULT 'subtitle'",
            [],
        );
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN tts_payload_json TEXT", []);

        // Backfill legacy projects.last_export_path into project_exports once
        conn.execute(
            "INSERT INTO project_exports (id, project_id, file_path, format, cue_count, exported_at)
             SELECT 'exp_legacy_' || p.id, p.id, p.last_export_path, 'srt',
                    COALESCE((SELECT v.cue_count FROM versions v WHERE v.id = p.active_version_id), 0),
                    p.updated_at
             FROM projects p
             WHERE p.last_export_path IS NOT NULL
               AND p.last_export_path != ''
               AND NOT EXISTS (
                   SELECT 1 FROM project_exports pe WHERE pe.project_id = p.id
               )",
            [],
        )?;

        Ok(())
    }

    fn now_ms() -> i64 {
        chrono::Utc::now().timestamp_millis()
    }

    // -------------------------------------------------------------------------
    // Settings
    // -------------------------------------------------------------------------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT value_json FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn set_setting(&self, key: &str, value_json: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value_json) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![key, value_json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Projects & Versions
    // -------------------------------------------------------------------------

    pub fn list_projects(&self, limit: usize) -> Result<Vec<ProjectMeta>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.title, p.project_type, p.media_path, p.media_filename, p.media_duration, p.has_video,
                        p.dialect_id, p.model_id, p.active_version_id, p.last_export_path,
                        COALESCE((SELECT v.cue_count FROM versions v WHERE v.id = p.active_version_id),
                                 (SELECT v.cue_count FROM versions v WHERE v.project_id = p.id ORDER BY v.version_number DESC LIMIT 1),
                                 0) AS cue_count,
                        p.tts_payload_json,
                        p.created_at, p.updated_at
                 FROM projects p
                 ORDER BY p.updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let tts_json: Option<String> = r.get(12)?;
                let tts_payload = tts_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<TtsProjectPayload>(s).ok());
                Ok(ProjectMeta {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    project_type: r.get::<_, Option<String>>(2)?.unwrap_or_else(default_project_type),
                    media_path: r.get(3)?,
                    media_filename: r.get(4)?,
                    media_duration: r.get(5)?,
                    has_video: r.get::<_, i64>(6)? != 0,
                    dialect_id: r.get(7)?,
                    model_id: r.get(8)?,
                    active_version_id: r.get(9)?,
                    last_export_path: r.get(10)?,
                    exports: Vec::new(),
                    cue_count: r.get::<_, i64>(11)?.max(0) as usize,
                    tts_payload,
                    created_at: r.get(13)?,
                    updated_at: r.get(14)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        drop(stmt);

        if !out.is_empty() {
            let placeholders = (1..=out.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "SELECT id, project_id, file_path, format, cue_count, exported_at
                 FROM project_exports
                 WHERE project_id IN ({placeholders})
                 ORDER BY exported_at DESC"
            );
            let mut exp_stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
            let id_params: Vec<&dyn rusqlite::ToSql> =
                out.iter().map(|p| &p.id as &dyn rusqlite::ToSql).collect();
            let exp_rows = exp_stmt
                .query_map(id_params.as_slice(), |r| {
                    let file_path: String = r.get(2)?;
                    let exists_on_disk = Path::new(&file_path).is_file();
                    Ok(ProjectExportRecord {
                        id: r.get(0)?,
                        project_id: r.get(1)?,
                        file_path,
                        format: r.get(3)?,
                        cue_count: r.get::<_, i64>(4)?.max(0) as usize,
                        exported_at: r.get(5)?,
                        exists_on_disk,
                    })
                })
                .map_err(|e| e.to_string())?;

            let mut by_project: HashMap<String, Vec<ProjectExportRecord>> = HashMap::new();
            for row in exp_rows {
                let rec = row.map_err(|e| e.to_string())?;
                by_project.entry(rec.project_id.clone()).or_default().push(rec);
            }
            for prj in &mut out {
                if let Some(list) = by_project.remove(&prj.id) {
                    prj.exports = list;
                }
            }
        }

        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_project(
        &self,
        title: &str,
        media_path: Option<&str>,
        media_filename: &str,
        media_duration: f64,
        has_video: bool,
        dialect_id: &str,
        model_id: &str,
    ) -> Result<ProjectMeta, String> {
        let now = Self::now_ms();
        let id = format!("prj_{}", uuid::Uuid::new_v4().simple());
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO projects (id, title, media_path, media_filename, media_duration, has_video,
                                   dialect_id, model_id, active_version_id, last_export_path, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, ?9, ?10)",
            params![
                id,
                title,
                media_path,
                media_filename,
                media_duration,
                i64::from(has_video),
                dialect_id,
                model_id,
                now,
                now
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(ProjectMeta {
            id,
            title: title.to_string(),
            project_type: "subtitle".to_string(),
            media_path: media_path.map(str::to_string),
            media_filename: media_filename.to_string(),
            media_duration,
            has_video,
            dialect_id: dialect_id.to_string(),
            model_id: model_id.to_string(),
            active_version_id: None,
            last_export_path: None,
            exports: Vec::new(),
            cue_count: 0,
            tts_payload: None,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn create_tts_project(
        &self,
        title: &str,
        payload: &TtsProjectPayload,
    ) -> Result<ProjectMeta, String> {
        let now = Self::now_ms();
        let id = format!("tts_{}", uuid::Uuid::new_v4().simple());
        let payload_json = serde_json::to_string(payload).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO projects (id, title, project_type, media_path, media_filename, media_duration, has_video,
                                   dialect_id, model_id, active_version_id, last_export_path, tts_payload_json, created_at, updated_at)
             VALUES (?1, ?2, 'tts', NULL, ?3, 0.0, 0, 'tts', ?4, NULL, NULL, ?5, ?6, ?7)",
            params![id, title, payload.voice_id, payload.voice_id, payload_json, now, now],
        )
        .map_err(|e| e.to_string())?;

        Ok(ProjectMeta {
            id,
            title: title.to_string(),
            project_type: "tts".to_string(),
            media_path: None,
            media_filename: payload.voice_id.clone(),
            media_duration: 0.0,
            has_video: false,
            dialect_id: "tts".to_string(),
            model_id: payload.voice_id.clone(),
            active_version_id: None,
            last_export_path: None,
            exports: Vec::new(),
            cue_count: 0,
            tts_payload: Some(payload.clone()),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn save_tts_project(
        &self,
        project_id: &str,
        title: Option<&str>,
        payload: &TtsProjectPayload,
        duration_secs: Option<f64>,
    ) -> Result<(), String> {
        let now = Self::now_ms();
        let payload_json = serde_json::to_string(payload).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(new_title) = title {
            if let Some(dur) = duration_secs {
                conn.execute(
                    "UPDATE projects
                     SET title = ?2, media_filename = ?3, model_id = ?3, media_duration = ?4, tts_payload_json = ?5, updated_at = ?6
                     WHERE id = ?1",
                    params![project_id, new_title, payload.voice_id, dur, payload_json, now],
                )
                .map_err(|e| e.to_string())?;
            } else {
                conn.execute(
                    "UPDATE projects
                     SET title = ?2, media_filename = ?3, model_id = ?3, tts_payload_json = ?4, updated_at = ?5
                     WHERE id = ?1",
                    params![project_id, new_title, payload.voice_id, payload_json, now],
                )
                .map_err(|e| e.to_string())?;
            }
        } else if let Some(dur) = duration_secs {
            conn.execute(
                "UPDATE projects
                 SET media_filename = ?2, model_id = ?2, media_duration = ?3, tts_payload_json = ?4, updated_at = ?5
                 WHERE id = ?1",
                params![project_id, payload.voice_id, dur, payload_json, now],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "UPDATE projects
                 SET media_filename = ?2, model_id = ?2, tts_payload_json = ?3, updated_at = ?4
                 WHERE id = ?1",
                params![project_id, payload.voice_id, payload_json, now],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn update_project_media(
        &self,
        project_id: &str,
        media_path: Option<&str>,
        media_filename: &str,
        media_duration: f64,
        has_video: bool,
    ) -> Result<(), String> {
        let now = Self::now_ms();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects
             SET media_path = ?2, media_filename = ?3, media_duration = ?4, has_video = ?5, updated_at = ?6
             WHERE id = ?1",
            params![
                project_id,
                media_path,
                media_filename,
                media_duration,
                i64::from(has_video),
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_project_export_path(
        &self,
        project_id: &str,
        export_path: &str,
    ) -> Result<(), String> {
        let now = Self::now_ms();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects SET last_export_path = ?2, updated_at = ?3 WHERE id = ?1",
            params![project_id, export_path, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn record_project_export(
        &self,
        project_id: &str,
        file_path: &str,
        format: &str,
        cue_count: usize,
    ) -> Result<ProjectExportRecord, String> {
        let now = Self::now_ms();
        let fmt_lower = format.to_lowercase();
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        let existing_id: Option<String> = tx
            .query_row(
                "SELECT id FROM project_exports WHERE project_id = ?1 AND file_path = ?2 LIMIT 1",
                params![project_id, file_path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let rec_id = if let Some(id) = existing_id {
            tx.execute(
                "UPDATE project_exports SET format = ?2, cue_count = ?3, exported_at = ?4 WHERE id = ?1",
                params![id, fmt_lower, cue_count as i64, now],
            )
            .map_err(|e| e.to_string())?;
            id
        } else {
            let new_id = format!("exp_{}", uuid::Uuid::new_v4().simple());
            tx.execute(
                "INSERT INTO project_exports (id, project_id, file_path, format, cue_count, exported_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![new_id, project_id, file_path, fmt_lower, cue_count as i64, now],
            )
            .map_err(|e| e.to_string())?;
            new_id
        };

        if fmt_lower == "srt" {
            tx.execute(
                "UPDATE projects SET last_export_path = ?2, updated_at = ?3 WHERE id = ?1",
                params![project_id, file_path, now],
            )
            .map_err(|e| e.to_string())?;
        } else {
            tx.execute(
                "UPDATE projects SET updated_at = ?2 WHERE id = ?1",
                params![project_id, now],
            )
            .map_err(|e| e.to_string())?;
        }

        tx.commit().map_err(|e| e.to_string())?;

        Ok(ProjectExportRecord {
            id: rec_id,
            project_id: project_id.to_string(),
            file_path: file_path.to_string(),
            format: fmt_lower,
            cue_count,
            exported_at: now,
            exists_on_disk: Path::new(file_path).is_file(),
        })
    }

    pub fn delete_project_export(&self, export_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM project_exports WHERE id = ?1", params![export_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn rename_project(&self, project_id: &str, title: &str) -> Result<(), String> {
        let now = Self::now_ms();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects SET title = ?2, updated_at = ?3 WHERE id = ?1",
            params![project_id, title, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_project(&self, project_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_version(
        &self,
        project_id: &str,
        label: &str,
        dialect_id: &str,
        model_id: &str,
        cues: &[SubtitleCue],
        is_modified: bool,
    ) -> Result<VersionMeta, String> {
        let now = Self::now_ms();
        let ver_id = format!("ver_{}", uuid::Uuid::new_v4().simple());
        let cues_json = serde_json::to_string(cues).map_err(|e| e.to_string())?;

        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        let next_num: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(version_number), 0) + 1 FROM versions WHERE project_id = ?1",
                params![project_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        tx.execute(
            "INSERT INTO versions (id, project_id, version_number, label, dialect_id, model_id,
                                   is_modified, cue_count, cues_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                ver_id,
                project_id,
                next_num,
                label,
                dialect_id,
                model_id,
                i64::from(is_modified),
                cues.len() as i64,
                cues_json,
                now,
                now
            ],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE projects SET active_version_id = ?2, dialect_id = ?3, model_id = ?4, updated_at = ?5 WHERE id = ?1",
            params![project_id, ver_id, dialect_id, model_id, now],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;

        Ok(VersionMeta {
            id: ver_id,
            project_id: project_id.to_string(),
            version_number: next_num,
            label: label.to_string(),
            dialect_id: dialect_id.to_string(),
            model_id: model_id.to_string(),
            is_modified,
            cue_count: cues.len(),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn save_version_cues(
        &self,
        project_id: &str,
        version_id: &str,
        cues: &[SubtitleCue],
        is_modified: bool,
    ) -> Result<(), String> {
        let now = Self::now_ms();
        let cues_json = serde_json::to_string(cues).map_err(|e| e.to_string())?;

        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE versions SET cues_json = ?2, cue_count = ?3, is_modified = ?4, updated_at = ?5 WHERE id = ?1",
            params![
                version_id,
                cues_json,
                cues.len() as i64,
                i64::from(is_modified),
                now
            ],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE projects SET active_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![project_id, version_id, now],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_version(&self, version_id: &str) -> Result<Option<VersionRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let row: Option<(VersionMeta, String)> = conn
            .query_row(
                "SELECT id, project_id, version_number, label, dialect_id, model_id,
                        is_modified, cue_count, created_at, updated_at, cues_json
                 FROM versions WHERE id = ?1",
                params![version_id],
                |r| {
                    Ok((
                        VersionMeta {
                            id: r.get(0)?,
                            project_id: r.get(1)?,
                            version_number: r.get(2)?,
                            label: r.get(3)?,
                            dialect_id: r.get(4)?,
                            model_id: r.get(5)?,
                            is_modified: r.get::<_, i64>(6)? != 0,
                            cue_count: r.get::<_, i64>(7)?.max(0) as usize,
                            created_at: r.get(8)?,
                            updated_at: r.get(9)?,
                        },
                        r.get::<_, String>(10)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        match row {
            Some((meta, cues_json)) => {
                let cues: Vec<SubtitleCue> =
                    serde_json::from_str(&cues_json).unwrap_or_default();
                Ok(Some(VersionRecord { meta, cues }))
            }
            None => Ok(None),
        }
    }

    pub fn delete_version(&self, project_id: &str, version_id: &str) -> Result<Option<String>, String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        tx.execute("DELETE FROM versions WHERE id = ?1", params![version_id])
            .map_err(|e| e.to_string())?;

        let next_active: Option<String> = tx
            .query_row(
                "SELECT id FROM versions WHERE project_id = ?1 ORDER BY version_number DESC LIMIT 1",
                params![project_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE projects SET active_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![project_id, next_active, Self::now_ms()],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;
        Ok(next_active)
    }

    pub fn load_project_bundle(&self, project_id: &str) -> Result<Option<ProjectBundle>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let project: Option<ProjectMeta> = conn
            .query_row(
                "SELECT id, title, project_type, media_path, media_filename, media_duration, has_video,
                        dialect_id, model_id, active_version_id, last_export_path, tts_payload_json, created_at, updated_at
                 FROM projects WHERE id = ?1",
                params![project_id],
                |r| {
                    let tts_json: Option<String> = r.get(11)?;
                    let tts_payload = tts_json
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<TtsProjectPayload>(s).ok());
                    Ok(ProjectMeta {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        project_type: r.get::<_, Option<String>>(2)?.unwrap_or_else(default_project_type),
                        media_path: r.get(3)?,
                        media_filename: r.get(4)?,
                        media_duration: r.get(5)?,
                        has_video: r.get::<_, i64>(6)? != 0,
                        dialect_id: r.get(7)?,
                        model_id: r.get(8)?,
                        active_version_id: r.get(9)?,
                        last_export_path: r.get(10)?,
                        exports: Vec::new(),
                        cue_count: 0,
                        tts_payload,
                        created_at: r.get(12)?,
                        updated_at: r.get(13)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some(mut project) = project else {
            return Ok(None);
        };

        let mut exp_stmt = conn
            .prepare(
                "SELECT id, project_id, file_path, format, cue_count, exported_at
                 FROM project_exports
                 WHERE project_id = ?1
                 ORDER BY exported_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let exports: Vec<ProjectExportRecord> = exp_stmt
            .query_map(params![project_id], |r| {
                let file_path: String = r.get(2)?;
                let exists_on_disk = Path::new(&file_path).is_file();
                Ok(ProjectExportRecord {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    file_path,
                    format: r.get(3)?,
                    cue_count: r.get::<_, i64>(4)?.max(0) as usize,
                    exported_at: r.get(5)?,
                    exists_on_disk,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(exp_stmt);
        project.exports = exports;

        let mut stmt = conn
            .prepare(
                "SELECT id, project_id, version_number, label, dialect_id, model_id,
                        is_modified, cue_count, created_at, updated_at
                 FROM versions
                 WHERE project_id = ?1
                 ORDER BY version_number DESC",
            )
            .map_err(|e| e.to_string())?;

        let versions: Vec<VersionMeta> = stmt
            .query_map(params![project_id], |r| {
                Ok(VersionMeta {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    version_number: r.get(2)?,
                    label: r.get(3)?,
                    dialect_id: r.get(4)?,
                    model_id: r.get(5)?,
                    is_modified: r.get::<_, i64>(6)? != 0,
                    cue_count: r.get::<_, i64>(7)?.max(0) as usize,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let target_ver_id = project
            .active_version_id
            .clone()
            .or_else(|| versions.first().map(|v| v.id.clone()));

        drop(stmt);

        let mut tts_stmt = conn
            .prepare(
                "SELECT id, project_id, version_number, label, notes, audio_path,
                        sample_rate, channels, duration_secs, elapsed_ms, enhanced,
                        pinned, payload_json, created_at
                 FROM tts_versions
                 WHERE project_id = ?1
                 ORDER BY version_number DESC",
            )
            .map_err(|e| e.to_string())?;
        let tts_versions: Vec<TtsAudioVersion> = tts_stmt
            .query_map(params![project_id], Self::map_tts_version_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(tts_stmt);
        drop(conn);

        let active_version = if project.project_type == "tts" {
            if project.active_version_id.is_none() {
                project.active_version_id = tts_versions.first().map(|v| v.id.clone());
            }
            None
        } else {
            let av = match target_ver_id {
                Some(ref vid) => self.get_version(vid)?,
                None => None,
            };
            if let Some(ref a) = av {
                project.cue_count = a.cues.len();
                project.active_version_id = Some(a.meta.id.clone());
            }
            av
        };

        Ok(Some(ProjectBundle {
            project,
            versions,
            active_version,
            tts_versions,
        }))
    }

    // -------------------------------------------------------------------------
    // TTS Generated Audio Version Control (Takes & Snapshots)
    // -------------------------------------------------------------------------

    fn map_tts_version_row(r: &rusqlite::Row<'_>) -> Result<TtsAudioVersion, rusqlite::Error> {
        let audio_path: String = r.get(5)?;
        let meta = std::fs::metadata(&audio_path).ok();
        let exists_on_disk = meta.as_ref().is_some_and(|m| m.is_file());
        let size_bytes = meta.map(|m| m.len()).unwrap_or(0);
        let payload_json: String = r.get(12)?;
        let payload: TtsProjectPayload =
            serde_json::from_str(&payload_json).unwrap_or_else(|_| TtsProjectPayload {
                text: String::new(),
                engine_id: None,
                voice_id: String::new(),
                language: None,
                speed: 1.0,
                pitch_semitones: 0.0,
                noise_scale: 0.5,
                quality_steps: Some(8),
                sentence_silence: 0.25,
                apply_enhance: false,
                reference_audio_path: None,
                emotion: None,
                last_preview_path: None,
            });
        Ok(TtsAudioVersion {
            id: r.get(0)?,
            project_id: r.get(1)?,
            version_number: r.get(2)?,
            label: r.get(3)?,
            notes: r.get(4)?,
            audio_path,
            media_url: None,
            exists_on_disk,
            size_bytes,
            sample_rate: r.get::<_, i64>(6)?.max(1) as u32,
            channels: r.get::<_, i64>(7)?.max(1) as u16,
            duration_secs: r.get(8)?,
            elapsed_ms: r.get::<_, i64>(9)?.max(0) as u64,
            enhanced: r.get::<_, i64>(10)? != 0,
            pinned: r.get::<_, i64>(11)? != 0,
            payload,
            created_at: r.get(13)?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_tts_version(
        &self,
        project_id: &str,
        label: Option<&str>,
        audio_path: &str,
        sample_rate: u32,
        channels: u16,
        duration_secs: f64,
        elapsed_ms: u64,
        enhanced: bool,
        payload: &TtsProjectPayload,
    ) -> Result<TtsAudioVersion, String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        let next_num: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(version_number), 0) + 1 FROM tts_versions WHERE project_id = ?1",
                params![project_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        let id = format!("ttsv_{}", uuid::Uuid::new_v4().simple());
        let now = Self::now_ms();
        let resolved_label = label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                let eng = payload.engine_id.as_deref().unwrap_or("tts");
                format!("v{next_num} · {eng}")
            });
        let payload_json = serde_json::to_string(payload).map_err(|e| e.to_string())?;

        tx.execute(
            "INSERT INTO tts_versions (
                id, project_id, version_number, label, notes, audio_path,
                sample_rate, channels, duration_secs, elapsed_ms, enhanced,
                pinned, payload_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, '', ?5, ?6, ?7, ?8, ?9, ?10, 0, ?11, ?12)",
            params![
                id,
                project_id,
                next_num,
                resolved_label,
                audio_path,
                sample_rate as i64,
                channels as i64,
                duration_secs,
                elapsed_ms as i64,
                i64::from(enhanced),
                payload_json,
                now
            ],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE projects SET active_version_id = ?2, media_duration = ?3, updated_at = ?4 WHERE id = ?1",
            params![project_id, id, duration_secs, now],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;

        let meta = std::fs::metadata(audio_path).ok();
        let exists_on_disk = meta.as_ref().is_some_and(|m| m.is_file());
        let size_bytes = meta.map(|m| m.len()).unwrap_or(0);

        Ok(TtsAudioVersion {
            id,
            project_id: project_id.to_string(),
            version_number: next_num,
            label: resolved_label,
            notes: String::new(),
            audio_path: audio_path.to_string(),
            media_url: None,
            exists_on_disk,
            size_bytes,
            sample_rate,
            channels,
            duration_secs,
            elapsed_ms,
            enhanced,
            pinned: false,
            payload: payload.clone(),
            created_at: now,
        })
    }

    pub fn list_tts_versions(&self, project_id: &str) -> Result<Vec<TtsAudioVersion>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, project_id, version_number, label, notes, audio_path,
                        sample_rate, channels, duration_secs, elapsed_ms, enhanced,
                        pinned, payload_json, created_at
                 FROM tts_versions
                 WHERE project_id = ?1
                 ORDER BY version_number DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id], Self::map_tts_version_row)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_tts_version(&self, version_id: &str) -> Result<Option<TtsAudioVersion>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT id, project_id, version_number, label, notes, audio_path,
                    sample_rate, channels, duration_secs, elapsed_ms, enhanced,
                    pinned, payload_json, created_at
             FROM tts_versions
             WHERE id = ?1",
            params![version_id],
            Self::map_tts_version_row,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn set_active_tts_version(&self, project_id: &str, version_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects SET active_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![project_id, version_id, Self::now_ms()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn rename_tts_version(
        &self,
        version_id: &str,
        label: &str,
        notes: Option<&str>,
    ) -> Result<(), String> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err("اسم الإصدار لا يمكن أن يكون فارغاً".into());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(n) = notes {
            conn.execute(
                "UPDATE tts_versions SET label = ?2, notes = ?3 WHERE id = ?1",
                params![version_id, trimmed, n.trim()],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "UPDATE tts_versions SET label = ?2 WHERE id = ?1",
                params![version_id, trimmed],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn toggle_pin_tts_version(&self, version_id: &str, pinned: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE tts_versions SET pinned = ?2 WHERE id = ?1",
            params![version_id, i64::from(pinned)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_tts_version(
        &self,
        project_id: &str,
        version_id: &str,
    ) -> Result<(Option<String>, Option<String>), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        let deleted_path: Option<String> = tx
            .query_row(
                "SELECT audio_path FROM tts_versions WHERE id = ?1 AND project_id = ?2",
                params![version_id, project_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        tx.execute(
            "DELETE FROM tts_versions WHERE id = ?1 AND project_id = ?2",
            params![version_id, project_id],
        )
        .map_err(|e| e.to_string())?;

        let next_active: Option<String> = tx
            .query_row(
                "SELECT id FROM tts_versions WHERE project_id = ?1 ORDER BY version_number DESC LIMIT 1",
                params![project_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE projects SET active_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![project_id, next_active, Self::now_ms()],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;
        Ok((deleted_path, next_active))
    }

    // -------------------------------------------------------------------------
    // Batch Queue
    // -------------------------------------------------------------------------

    pub fn list_batch_items(&self) -> Result<Vec<BatchItem>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, file_path, filename, dialect_id, model_id, preset, status, progress,
                        error_msg, project_id, export_path, position, created_at
                 FROM batch_items
                 ORDER BY position ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |r| {
                Ok(BatchItem {
                    id: r.get(0)?,
                    file_path: r.get(1)?,
                    filename: r.get(2)?,
                    dialect_id: r.get(3)?,
                    model_id: r.get(4)?,
                    preset: r.get(5)?,
                    status: r.get(6)?,
                    progress: r.get(7)?,
                    error_msg: r.get(8)?,
                    project_id: r.get(9)?,
                    export_path: r.get(10)?,
                    position: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;

        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn enqueue_batch_items(
        &self,
        paths: &[String],
        dialect_id: &str,
        model_id: &str,
        preset: &str,
    ) -> Result<Vec<BatchItem>, String> {
        let now = Self::now_ms();
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        let base_pos: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), 0) + 1 FROM batch_items",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        let mut added = Vec::with_capacity(paths.len());
        for (offset, p) in paths.iter().enumerate() {
            let next_pos = base_pos + offset as i64;
            let filename = Path::new(p)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("media")
                .to_string();
            let item = BatchItem {
                id: format!("bat_{}", uuid::Uuid::new_v4().simple()),
                file_path: p.clone(),
                filename,
                dialect_id: dialect_id.to_string(),
                model_id: model_id.to_string(),
                preset: preset.to_string(),
                status: "pending".to_string(),
                progress: 0.0,
                error_msg: None,
                project_id: None,
                export_path: None,
                position: next_pos,
                created_at: now,
            };
            tx.execute(
                "INSERT INTO batch_items (id, file_path, filename, dialect_id, model_id, preset,
                                          status, progress, error_msg, project_id, export_path, position, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, NULL, ?9, ?10)",
                params![
                    item.id,
                    item.file_path,
                    item.filename,
                    item.dialect_id,
                    item.model_id,
                    item.preset,
                    item.status,
                    item.progress,
                    item.position,
                    item.created_at
                ],
            )
            .map_err(|e| e.to_string())?;
            added.push(item);
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(added)
    }

    pub fn update_batch_item_status(
        &self,
        id: &str,
        status: &str,
        progress: f64,
        error_msg: Option<&str>,
        project_id: Option<&str>,
        export_path: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE batch_items
             SET status = ?2, progress = ?3, error_msg = ?4,
                 project_id = COALESCE(?5, project_id),
                 export_path = COALESCE(?6, export_path)
             WHERE id = ?1",
            params![id, status, progress, error_msg, project_id, export_path],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn retry_batch_item(&self, id: &str) -> Result<(), String> {
        self.update_batch_item_status(id, "pending", 0.0, None, None, None)
    }

    pub fn remove_batch_item(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM batch_items WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_finished_batch_items(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM batch_items WHERE status IN ('completed', 'failed', 'cancelled')",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn reset_interrupted_running_items(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE batch_items SET status = 'pending', progress = 0.0 WHERE status = 'running'",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_version_and_settings_crud() {
        let db = Database::open_in_memory().unwrap();
        db.set_setting("theme", "\"dark\"").unwrap();
        assert_eq!(db.get_setting("theme").unwrap().as_deref(), Some("\"dark\""));

        let prj = db
            .create_project("Test Video", Some("/tmp/v.mp4"), "v.mp4", 120.5, true, "moroccan", "small-q5_1")
            .unwrap();
        let cues = vec![
            SubtitleCue::new(1, 0.0, 2.0, "سلام"),
            SubtitleCue::new(2, 2.2, 4.5, "مزيان بزاف"),
        ];
        let v1 = db
            .create_version(&prj.id, "v1", "moroccan", "small-q5_1", &cues, false)
            .unwrap();
        assert_eq!(v1.version_number, 1);

        let bundle = db.load_project_bundle(&prj.id).unwrap().unwrap();
        assert_eq!(bundle.versions.len(), 1);
        assert_eq!(bundle.active_version.unwrap().cues.len(), 2);

        // Export history tracking: dedupes same path, preserves multiple formats/paths
        let e1 = db
            .record_project_export(&prj.id, "/tmp/out.srt", "srt", 2)
            .unwrap();
        let e1_again = db
            .record_project_export(&prj.id, "/tmp/out.srt", "srt", 3)
            .unwrap();
        assert_eq!(e1.id, e1_again.id);
        let _e2 = db
            .record_project_export(&prj.id, "/tmp/out.vtt", "vtt", 3)
            .unwrap();

        let listed = db.list_projects(10).unwrap();
        assert_eq!(listed[0].exports.len(), 2);
        assert_eq!(listed[0].last_export_path.as_deref(), Some("/tmp/out.srt"));

        db.delete_project_export(&e1.id).unwrap();
        let listed_after = db.list_projects(10).unwrap();
        assert_eq!(listed_after[0].exports.len(), 1);

        db.delete_project(&prj.id).unwrap();
        assert!(db.list_projects(10).unwrap().is_empty());
    }

    #[test]
    fn batch_queue_lifecycle() {
        let db = Database::open_in_memory().unwrap();
        let items = db
            .enqueue_batch_items(
                &["/tmp/a.mp4".into(), "/tmp/b.mp4".into()],
                "egyptian",
                "small-q5_1",
                "balanced",
            )
            .unwrap();
        assert_eq!(items.len(), 2);
        db.update_batch_item_status(&items[0].id, "completed", 100.0, None, Some("p1"), Some("/tmp/a.srt"))
            .unwrap();
        db.update_batch_item_status(&items[1].id, "failed", 40.0, Some("decode error"), None, None)
            .unwrap();
        db.retry_batch_item(&items[1].id).unwrap();
        let listed = db.list_batch_items().unwrap();
        assert_eq!(listed[0].status, "completed");
        assert_eq!(listed[1].status, "pending");
        db.clear_finished_batch_items().unwrap();
        assert_eq!(db.list_batch_items().unwrap().len(), 1);
    }

    #[test]
    fn tts_project_crud_and_exports_coexist_with_subtitle_projects() {
        let db = Database::open_in_memory().unwrap();
        let sub = db
            .create_project("Episode 1", Some("/tmp/ep1.mp4"), "ep1.mp4", 60.0, true, "egyptian", "small-q5_1")
            .unwrap();
        let payload = TtsProjectPayload {
            text: "مرحباً بكم في ساب كرافت".into(),
            engine_id: Some("supertonic".into()),
            voice_id: "st3_M1".into(),
            language: Some("ar".into()),
            speed: 1.05,
            pitch_semitones: 1.0,
            noise_scale: 0.667,
            quality_steps: Some(8),
            sentence_silence: 0.25,
            apply_enhance: true,
            reference_audio_path: None,
            emotion: None,
            last_preview_path: None,
        };
        let tts = db.create_tts_project("Intro Voiceover", &payload).unwrap();
        assert_eq!(tts.project_type, "tts");

        let mut updated = payload.clone();
        updated.text = "نص محدث للتعليق الصوتي".into();
        db.save_tts_project(&tts.id, Some("Intro VO v2"), &updated, Some(4.5))
            .unwrap();
        db.record_project_export(&tts.id, "/tmp/intro.wav", "wav", 0)
            .unwrap();

        let listed = db.list_projects(10).unwrap();
        assert_eq!(listed.len(), 2);
        let found_tts = listed.iter().find(|p| p.id == tts.id).unwrap();
        assert_eq!(found_tts.project_type, "tts");
        assert_eq!(found_tts.title, "Intro VO v2");
        assert!((found_tts.media_duration - 4.5).abs() < 1e-6);
        assert_eq!(found_tts.exports.len(), 1);
        assert_eq!(found_tts.exports[0].format, "wav");
        assert_eq!(
            found_tts.tts_payload.as_ref().unwrap().text,
            "نص محدث للتعليق الصوتي"
        );

        let found_sub = listed.iter().find(|p| p.id == sub.id).unwrap();
        assert_eq!(found_sub.project_type, "subtitle");
    }

    #[test]
    fn tts_audio_version_control_lifecycle() {
        let db = Database::open_in_memory().unwrap();
        let payload_v1 = TtsProjectPayload {
            text: "Take one script".into(),
            engine_id: Some("supertonic".into()),
            voice_id: "st3_M1".into(),
            language: Some("en".into()),
            speed: 1.0,
            pitch_semitones: 0.0,
            noise_scale: 0.5,
            quality_steps: Some(8),
            sentence_silence: 0.25,
            apply_enhance: false,
            reference_audio_path: None,
            emotion: Some("neutral".into()),
            last_preview_path: None,
        };
        let prj = db.create_tts_project("VO Takes", &payload_v1).unwrap();

        let v1 = db
            .create_tts_version(&prj.id, None, "/tmp/v1.wav", 44100, 1, 2.5, 410, false, &payload_v1)
            .unwrap();
        assert_eq!(v1.version_number, 1);

        let mut payload_v2 = payload_v1.clone();
        payload_v2.engine_id = Some("neutts".into());
        payload_v2.emotion = Some("happy".into());
        let v2 = db
            .create_tts_version(&prj.id, Some("Happy Take"), "/tmp/v2.wav", 24000, 1, 3.1, 620, true, &payload_v2)
            .unwrap();
        assert_eq!(v2.version_number, 2);
        assert_eq!(v2.label, "Happy Take");

        db.toggle_pin_tts_version(&v1.id, true).unwrap();
        db.rename_tts_version(&v1.id, "Baseline v1", Some("Clean tone")).unwrap();

        let bundle = db.load_project_bundle(&prj.id).unwrap().unwrap();
        assert_eq!(bundle.tts_versions.len(), 2);
        assert_eq!(bundle.project.active_version_id.as_deref(), Some(v2.id.as_str()));
        let loaded_v1 = bundle.tts_versions.iter().find(|v| v.id == v1.id).unwrap();
        assert!(loaded_v1.pinned);
        assert_eq!(loaded_v1.label, "Baseline v1");
        assert_eq!(loaded_v1.notes, "Clean tone");

        let (deleted_path, next_active) = db.delete_tts_version(&prj.id, &v2.id).unwrap();
        assert_eq!(deleted_path.as_deref(), Some("/tmp/v2.wav"));
        assert_eq!(next_active.as_deref(), Some(v1.id.as_str()));
        assert_eq!(db.list_tts_versions(&prj.id).unwrap().len(), 1);
    }
}
