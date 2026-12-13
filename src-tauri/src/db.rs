//! Local SQLite persistence (WAL mode) for projects, version snapshots, user settings,
//! and sequential batch transcription queue items.

use crate::srt::SubtitleCue;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub id: String,
    pub title: String,
    pub media_path: Option<String>,
    pub media_filename: String,
    pub media_duration: f64,
    pub has_video: bool,
    pub dialect_id: String,
    pub model_id: String,
    pub active_version_id: Option<String>,
    pub last_export_path: Option<String>,
    pub cue_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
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
pub struct ProjectBundle {
    pub project: ProjectMeta,
    pub versions: Vec<VersionMeta>,
    pub active_version: Option<VersionRecord>,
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
                media_path TEXT,
                media_filename TEXT NOT NULL DEFAULT '',
                media_duration REAL NOT NULL DEFAULT 0.0,
                has_video INTEGER NOT NULL DEFAULT 0,
                dialect_id TEXT NOT NULL DEFAULT 'egyptian',
                model_id TEXT NOT NULL DEFAULT 'small-q5_1',
                active_version_id TEXT,
                last_export_path TEXT,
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
                "SELECT p.id, p.title, p.media_path, p.media_filename, p.media_duration, p.has_video,
                        p.dialect_id, p.model_id, p.active_version_id, p.last_export_path,
                        COALESCE((SELECT v.cue_count FROM versions v WHERE v.id = p.active_version_id),
                                 (SELECT v.cue_count FROM versions v WHERE v.project_id = p.id ORDER BY v.version_number DESC LIMIT 1),
                                 0) AS cue_count,
                        p.created_at, p.updated_at
                 FROM projects p
                 ORDER BY p.updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(ProjectMeta {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    media_path: r.get(2)?,
                    media_filename: r.get(3)?,
                    media_duration: r.get(4)?,
                    has_video: r.get::<_, i64>(5)? != 0,
                    dialect_id: r.get(6)?,
                    model_id: r.get(7)?,
                    active_version_id: r.get(8)?,
                    last_export_path: r.get(9)?,
                    cue_count: r.get::<_, i64>(10)?.max(0) as usize,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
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
            media_path: media_path.map(str::to_string),
            media_filename: media_filename.to_string(),
            media_duration,
            has_video,
            dialect_id: dialect_id.to_string(),
            model_id: model_id.to_string(),
            active_version_id: None,
            last_export_path: None,
            cue_count: 0,
            created_at: now,
            updated_at: now,
        })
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
                "SELECT id, title, media_path, media_filename, media_duration, has_video,
                        dialect_id, model_id, active_version_id, last_export_path, created_at, updated_at
                 FROM projects WHERE id = ?1",
                params![project_id],
                |r| {
                    Ok(ProjectMeta {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        media_path: r.get(2)?,
                        media_filename: r.get(3)?,
                        media_duration: r.get(4)?,
                        has_video: r.get::<_, i64>(5)? != 0,
                        dialect_id: r.get(6)?,
                        model_id: r.get(7)?,
                        active_version_id: r.get(8)?,
                        last_export_path: r.get(9)?,
                        cue_count: 0,
                        created_at: r.get(10)?,
                        updated_at: r.get(11)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some(mut project) = project else {
            return Ok(None);
        };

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
        drop(conn);

        let active_version = match target_ver_id {
            Some(ref vid) => self.get_version(vid)?,
            None => None,
        };
        if let Some(ref av) = active_version {
            project.cue_count = av.cues.len();
            project.active_version_id = Some(av.meta.id.clone());
        }

        Ok(Some(ProjectBundle {
            project,
            versions,
            active_version,
        }))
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

        let mut next_pos: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), 0) + 1 FROM batch_items",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        let mut added = Vec::with_capacity(paths.len());
        for p in paths {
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
            next_pos += 1;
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
}
