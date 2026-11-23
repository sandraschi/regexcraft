//! Bundled SQLite persistence for RegexCraft (`rusqlite` 0.40).

use crate::error::RegexError;
use crate::model::SavedSession;
use crate::RegexEngine;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub fn default_db_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("regexcraft").join("regexcraft.db")
}

pub fn init_schema(conn: &Connection) -> Result<(), RegexError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sessions (
            name TEXT PRIMARY KEY,
            pattern TEXT NOT NULL,
            haystack TEXT NOT NULL,
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS engine_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            pattern TEXT NOT NULL,
            haystack TEXT NOT NULL
        );",
    )
    .map_err(|e| RegexError::Storage(format!("schema init failed: {e}")))?;
    Ok(())
}

pub fn save_engine_state(engine: &RegexEngine, path: &Path) -> Result<(), RegexError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| RegexError::Storage(format!("create_dir_all failed: {e}")))?;
        }
    }
    let conn =
        Connection::open(path).map_err(|e| RegexError::Storage(format!("open db failed: {e}")))?;
    init_schema(&conn)?;
    conn.execute(
        "INSERT INTO engine_state (id, pattern, haystack) VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET pattern = excluded.pattern, haystack = excluded.haystack",
        params![engine.active_pattern, engine.active_haystack],
    )
    .map_err(|e| RegexError::Storage(format!("save engine state: {e}")))?;
    Ok(())
}

pub fn load_engine_state(path: &Path) -> Result<Option<RegexEngine>, RegexError> {
    if !path.exists() {
        return Ok(None);
    }
    let conn =
        Connection::open(path).map_err(|e| RegexError::Storage(format!("open db failed: {e}")))?;
    init_schema(&conn)?;
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT pattern, haystack FROM engine_state WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    match row {
        Some((pattern, haystack)) => Ok(Some(RegexEngine {
            active_pattern: pattern,
            active_haystack: haystack,
        })),
        None => Ok(None),
    }
}

pub fn save_session(path: &Path, session: &SavedSession) -> Result<(), RegexError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| RegexError::Storage(format!("create_dir_all failed: {e}")))?;
        }
    }
    let conn =
        Connection::open(path).map_err(|e| RegexError::Storage(format!("open db failed: {e}")))?;
    init_schema(&conn)?;
    conn.execute(
        "INSERT INTO sessions (name, pattern, haystack, updated_at) VALUES (?1, ?2, ?3, 0)
         ON CONFLICT(name) DO UPDATE SET pattern = excluded.pattern, haystack = excluded.haystack",
        params![session.name, session.pattern, session.haystack],
    )
    .map_err(|e| RegexError::Storage(format!("save session: {e}")))?;
    Ok(())
}

pub fn list_sessions(path: &Path) -> Result<Vec<SavedSession>, RegexError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let conn =
        Connection::open(path).map_err(|e| RegexError::Storage(format!("open db failed: {e}")))?;
    init_schema(&conn)?;
    let mut stmt = conn
        .prepare("SELECT name, pattern, haystack FROM sessions ORDER BY name ASC")
        .map_err(|e| RegexError::Storage(format!("prepare sessions: {e}")))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(SavedSession {
                name: row.get(0)?,
                pattern: row.get(1)?,
                haystack: row.get(2)?,
            })
        })
        .map_err(|e| RegexError::Storage(format!("query sessions: {e}")))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| RegexError::Storage(format!("session row: {e}")))?);
    }
    Ok(out)
}

pub fn load_session(path: &Path, name: &str) -> Result<Option<SavedSession>, RegexError> {
    if !path.exists() {
        return Ok(None);
    }
    let conn =
        Connection::open(path).map_err(|e| RegexError::Storage(format!("open db failed: {e}")))?;
    init_schema(&conn)?;
    let row: Option<SavedSession> = conn
        .query_row(
            "SELECT name, pattern, haystack FROM sessions WHERE name = ?1",
            params![name],
            |r| {
                Ok(SavedSession {
                    name: r.get(0)?,
                    pattern: r.get(1)?,
                    haystack: r.get(2)?,
                })
            },
        )
        .ok();
    Ok(row)
}
