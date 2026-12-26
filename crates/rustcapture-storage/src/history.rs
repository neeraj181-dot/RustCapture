use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use rustcapture_core::{CaptureError, HistoryItem, Result};
use std::path::Path;
use std::sync::Mutex;

pub struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| CaptureError::StorageError(format!("Failed to open SQLite: {e}")))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS history (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 file_name TEXT NOT NULL,
                 file_path TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 media_type TEXT NOT NULL,
                 capture_mode TEXT NOT NULL,
                 width INTEGER NOT NULL,
                 height INTEGER NOT NULL,
                 file_size_bytes INTEGER NOT NULL,
                 window_title TEXT,
                 process_name TEXT,
                 ocr_text TEXT,
                 host TEXT,
                 url TEXT,
                 thumbnail_url TEXT,
                 deletion_url TEXT,
                 favorite INTEGER NOT NULL DEFAULT 0,
                 tags_json TEXT NOT NULL DEFAULT '[]'
             );
             CREATE INDEX IF NOT EXISTS idx_history_created ON history(created_at DESC);",
        )
        .map_err(|e| CaptureError::StorageError(format!("Failed to initialize schema: {e}")))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn insert(&self, item: &HistoryItem) -> Result<i64> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::StorageError("History DB mutex poisoned".into()))?;
        let tags_json = serde_json::to_string(&item.tags).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO history (
                file_name, file_path, created_at, media_type, capture_mode,
                width, height, file_size_bytes, window_title, process_name,
                ocr_text, host, url, thumbnail_url, deletion_url, favorite, tags_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                item.file_name,
                item.file_path,
                item.created_at.to_rfc3339(),
                item.media_type,
                item.capture_mode,
                item.width,
                item.height,
                item.file_size_bytes as i64,
                item.window_title,
                item.process_name,
                item.ocr_text,
                item.host,
                item.url,
                item.thumbnail_url,
                item.deletion_url,
                if item.favorite { 1 } else { 0 },
                tags_json
            ],
        )
        .map_err(|e| CaptureError::StorageError(format!("Insert failed: {e}")))?;

        Ok(conn.last_insert_rowid())
    }

    pub fn list(
        &self,
        search: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<HistoryItem>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::StorageError("History DB mutex poisoned".into()))?;

        let query_like = search
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s));

        let mut items = Vec::new();
        let sql = if query_like.is_some() {
            "SELECT id, file_name, file_path, created_at, media_type, capture_mode,
                    width, height, file_size_bytes, window_title, process_name,
                    ocr_text, host, url, thumbnail_url, deletion_url, favorite, tags_json
             FROM history
             WHERE file_name LIKE ?1
                OR COALESCE(window_title, '') LIKE ?1
                OR COALESCE(process_name, '') LIKE ?1
                OR COALESCE(ocr_text, '') LIKE ?1
                OR COALESCE(url, '') LIKE ?1
             ORDER BY id DESC
             LIMIT ?2 OFFSET ?3"
        } else {
            "SELECT id, file_name, file_path, created_at, media_type, capture_mode,
                    width, height, file_size_bytes, window_title, process_name,
                    ocr_text, host, url, thumbnail_url, deletion_url, favorite, tags_json
             FROM history
             ORDER BY id DESC
             LIMIT ?1 OFFSET ?2"
        };

        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| CaptureError::StorageError(e.to_string()))?;

        let row_mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<HistoryItem> {
            let created_str: String = row.get(3)?;
            let created_at = DateTime::parse_from_rfc3339(&created_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            let tags_json: String = row.get(17)?;
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            let size_i64: i64 = row.get(8)?;
            let fav_i64: i64 = row.get(16)?;
            Ok(HistoryItem {
                id: row.get(0)?,
                file_name: row.get(1)?,
                file_path: row.get(2)?,
                created_at,
                media_type: row.get(4)?,
                capture_mode: row.get(5)?,
                width: row.get(6)?,
                height: row.get(7)?,
                file_size_bytes: size_i64.max(0) as u64,
                window_title: row.get(9)?,
                process_name: row.get(10)?,
                ocr_text: row.get(11)?,
                host: row.get(12)?,
                url: row.get(13)?,
                thumbnail_url: row.get(14)?,
                deletion_url: row.get(15)?,
                favorite: fav_i64 != 0,
                tags,
            })
        };

        let rows = if let Some(like) = query_like {
            stmt.query_map(params![like, limit as i64, offset as i64], row_mapper)
        } else {
            stmt.query_map(params![limit as i64, offset as i64], row_mapper)
        }
        .map_err(|e| CaptureError::StorageError(e.to_string()))?;

        for row in rows {
            items.push(row.map_err(|e| CaptureError::StorageError(e.to_string()))?);
        }

        Ok(items)
    }

    pub fn update_ocr_text(&self, id: i64, ocr_text: &str) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::StorageError("History DB mutex poisoned".into()))?;
        conn.execute(
            "UPDATE history SET ocr_text = ?1 WHERE id = ?2",
            params![ocr_text, id],
        )
        .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        Ok(())
    }

    pub fn update_upload_result(
        &self,
        id: i64,
        host: &str,
        url: &str,
        thumbnail_url: Option<&str>,
        deletion_url: Option<&str>,
    ) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::StorageError("History DB mutex poisoned".into()))?;
        conn.execute(
            "UPDATE history SET host = ?1, url = ?2, thumbnail_url = ?3, deletion_url = ?4 WHERE id = ?5",
            params![host, url, thumbnail_url, deletion_url, id],
        )
        .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        Ok(())
    }

    pub fn toggle_favorite(&self, id: i64) -> Result<bool> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::StorageError("History DB mutex poisoned".into()))?;
        conn.execute(
            "UPDATE history SET favorite = CASE WHEN favorite = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            params![id],
        )
        .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        let fav: i64 = conn
            .query_row(
                "SELECT favorite FROM history WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        Ok(fav != 0)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CaptureError::StorageError("History DB mutex poisoned".into()))?;
        conn.execute("DELETE FROM history WHERE id = ?1", params![id])
            .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn insert_search_update_and_delete_roundtrip() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rustcapture_hist_test_{nanos}"));
        let store = HistoryStore::open(&dir.join("history.db")).unwrap();

        let id = store
            .insert(&HistoryItem {
                id: 0,
                file_name: "shot.png".into(),
                file_path: "C:\\shot.png".into(),
                created_at: Utc::now(),
                media_type: "image".into(),
                capture_mode: "region".into(),
                width: 800,
                height: 600,
                file_size_bytes: 12345,
                window_title: Some("Terminal".into()),
                process_name: Some("wt.exe".into()),
                ocr_text: None,
                host: None,
                url: None,
                thumbnail_url: None,
                deletion_url: None,
                favorite: false,
                tags: vec!["ui".into()],
            })
            .unwrap();

        store.update_ocr_text(id, "cargo test passed").unwrap();
        let found = store.list(Some("cargo test"), 10, 0).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, id);

        let fav = store.toggle_favorite(id).unwrap();
        assert!(fav);

        store.delete(id).unwrap();
        assert!(store.list(None, 10, 0).unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
