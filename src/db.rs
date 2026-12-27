use crate::config;
use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ImageRecord {
    pub id: i64,
    pub dir: String,
    pub url: String,
    pub create_time: i64,
    pub update_time: i64,
    pub valid: bool,
    pub sha1: String,
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open_default() -> Result<Self> {
        config::ensure_app_dirs()?;
        Self::open_at(&config::db_file_path())
    }

    pub fn open_at(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().expect("db lock poisoned");

        // Legacy table rename compatibility with Go version
        let has_legacy: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='download_histories')",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false);
        let has_current: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='image_items')",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false);

        if has_legacy && !has_current {
            conn.execute("ALTER TABLE download_histories RENAME TO image_items", [])?;
        }

        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS image_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                dir TEXT,
                url TEXT NOT NULL,
                create_time INTEGER,
                update_time INTEGER,
                valid NUMERIC DEFAULT 1,
                sha1 TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_image_items_url ON image_items(url);
            "#,
        )?;

        // Backfill missing sha1 or mark missing files invalid
        let mut stmt = conn.prepare(
            "SELECT id, dir FROM image_items WHERE (sha1 IS NULL OR trim(sha1) = '') AND valid = 1",
        )?;
        let rows: Vec<(i64, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let now = Utc::now().timestamp_millis();
        for (id, dir) in rows {
            let path = PathBuf::from(&dir);
            if path.is_file() {
                if let Ok(bytes) = fs::read(&path) {
                    let mut hasher = Sha1::new();
                    hasher.update(&bytes);
                    let sum = hex::encode(hasher.finalize());
                    let _ = conn.execute(
                        "UPDATE image_items SET sha1 = ?1, update_time = ?2 WHERE id = ?3",
                        params![sum, now, id],
                    );
                }
            } else {
                let _ = conn.execute(
                    "UPDATE image_items SET valid = 0, update_time = ?1 WHERE id = ?2",
                    params![now, id],
                );
            }
        }

        Ok(())
    }

    pub fn find_valid_by_url(&self, url: &str) -> Result<Option<ImageRecord>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let record = conn
            .query_row(
                "SELECT id, COALESCE(dir, ''), url, COALESCE(create_time, 0), COALESCE(update_time, 0), COALESCE(valid, 1), COALESCE(sha1, '')
                 FROM image_items WHERE url = ?1 AND valid = 1 LIMIT 1",
                params![url],
                |row| {
                    Ok(ImageRecord {
                        id: row.get(0)?,
                        dir: row.get(1)?,
                        url: row.get(2)?,
                        create_time: row.get(3)?,
                        update_time: row.get(4)?,
                        valid: row.get::<_, i64>(5)? != 0,
                        sha1: row.get(6)?,
                    })
                },
            )
            .optional()?;
        Ok(record)
    }

    pub fn mark_invalid(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "UPDATE image_items SET valid = 0, update_time = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn insert_image(&self, url: &str, dir: &str, sha1: &str) -> Result<i64> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "INSERT INTO image_items (dir, url, create_time, update_time, valid, sha1) VALUES (?1, ?2, ?3, ?4, 1, ?5)",
            params![dir, url, now, now, sha1],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_valid_paginated(&self, page: usize, limit: usize) -> Result<Vec<ImageRecord>> {
        let limit = if limit == 0 { 10 } else { limit };
        let offset = page * limit;
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, COALESCE(dir, ''), url, COALESCE(create_time, 0), COALESCE(update_time, 0), COALESCE(valid, 1), COALESCE(sha1, '')
             FROM image_items WHERE valid = 1 ORDER BY create_time DESC LIMIT ?1 OFFSET ?2",
        )?;
        let items = stmt
            .query_map(params![limit as i64, offset as i64], |row| {
                Ok(ImageRecord {
                    id: row.get(0)?,
                    dir: row.get(1)?,
                    url: row.get(2)?,
                    create_time: row.get(3)?,
                    update_time: row.get(4)?,
                    valid: row.get::<_, i64>(5)? != 0,
                    sha1: row.get(6)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(items)
    }

    pub fn list_all_valid(&self) -> Result<Vec<ImageRecord>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, COALESCE(dir, ''), url, COALESCE(create_time, 0), COALESCE(update_time, 0), COALESCE(valid, 1), COALESCE(sha1, '')
             FROM image_items WHERE valid = 1 ORDER BY create_time DESC",
        )?;
        let items = stmt
            .query_map([], |row| {
                Ok(ImageRecord {
                    id: row.get(0)?,
                    dir: row.get(1)?,
                    url: row.get(2)?,
                    create_time: row.get(3)?,
                    update_time: row.get(4)?,
                    valid: row.get::<_, i64>(5)? != 0,
                    sha1: row.get(6)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_crud_and_pagination() {
        let tmp = std::env::temp_dir().join(format!("daily_wallpaper_db_test_{}.db", std::process::id()));
        let _ = fs::remove_file(&tmp);

        let db = Database::open_at(&tmp).unwrap();
        let id = db
            .insert_image("https://example.com/a.jpg", "/tmp/a.jpg", "abc1234")
            .unwrap();
        assert!(id > 0);

        let found = db.find_valid_by_url("https://example.com/a.jpg").unwrap();
        assert!(found.is_some());
        assert_eq!(found.unwrap().dir, "/tmp/a.jpg");

        let list = db.list_valid_paginated(0, 10).unwrap();
        assert_eq!(list.len(), 1);

        db.mark_invalid(id).unwrap();
        assert!(db
            .find_valid_by_url("https://example.com/a.jpg")
            .unwrap()
            .is_none());

        let _ = fs::remove_file(&tmp);
    }
}
