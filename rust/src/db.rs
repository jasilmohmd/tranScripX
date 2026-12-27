use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection};
use serde::Serialize;

#[derive(Clone)]
pub struct Db {
    pub(crate) conn: Arc<Mutex<Connection>>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SessionRow {
    pub id: String,
    pub title: String,
    pub created_at: f64,
    pub status: String,
    pub stage: String,
    pub progress: f64,
    pub error: Option<String>,
    pub duration: Option<f64>,
    pub language: Option<String>,
    pub speakers: Option<i64>,
    pub consent: Option<String>,
    pub options: Option<String>,
    pub audio_path: Option<String>,
    pub transcript: Option<String>,
    pub notes: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub created_at: f64,
    pub status: String,
    pub stage: String,
    pub progress: f64,
    pub error: Option<String>,
    pub duration: Option<f64>,
    pub language: Option<String>,
    pub speakers: Option<i64>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
            PRAGMA synchronous=FULL;
            CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY,value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                created_at REAL NOT NULL,
                status TEXT NOT NULL DEFAULT 'queued',
                stage TEXT NOT NULL DEFAULT '',
                progress REAL NOT NULL DEFAULT 0,
                error TEXT,
                duration REAL,
                language TEXT,
                speakers INTEGER,
                consent TEXT,
                options TEXT,
                audio_path TEXT,
                transcript TEXT,
                notes TEXT
            );
            CREATE TABLE IF NOT EXISTS captures (
                id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
                chunks INTEGER NOT NULL DEFAULT 0,
                offset_bytes INTEGER NOT NULL DEFAULT 0,
                previous INTEGER NOT NULL DEFAULT 0
            );",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn create_session(&self, title: &str, consent: &str, options: &str, audio_path: &str) -> Result<String> {
        let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
        let now = chrono::Utc::now().timestamp_millis() as f64 / 1000.0;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO sessions (id, title, created_at, status, stage, consent, options, audio_path) VALUES (?1, ?2, ?3, 'queued', 'Queued', ?4, ?5, ?6)",
            rusqlite::params![id, title, now, consent, options, audio_path],
        )?;
        Ok(id)
    }

    pub fn update(&self, sid: &str, fields: &[(&str, Value)]) -> Result<()> {
        if fields.is_empty() {
            return Ok(());
        }
        let sets: Vec<String> = fields.iter().map(|(k, _)| format!("{k} = ?")).collect();
        let mut vals: Vec<Value> = fields.iter().map(|(_, v)| v.clone()).collect();
        vals.push(Value::Text(sid.to_string()));
        let sql = format!("UPDATE sessions SET {} WHERE id = ?", sets.join(", "));
        let conn = self.conn.lock().unwrap();
        conn.execute(&sql, params_from_iter(vals.iter()))?;
        Ok(())
    }

    pub fn get(&self, sid: &str) -> Result<Option<SessionRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, created_at, status, stage, progress, error, duration, language, speakers, consent, options, audio_path, transcript, notes FROM sessions WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map(rusqlite::params![sid], |r| {
            Ok(SessionRow {
                id: r.get(0)?,
                title: r.get(1)?,
                created_at: r.get(2)?,
                status: r.get(3)?,
                stage: r.get(4)?,
                progress: r.get(5)?,
                error: r.get(6)?,
                duration: r.get(7)?,
                language: r.get(8)?,
                speakers: r.get(9)?,
                consent: r.get(10)?,
                options: r.get(11)?,
                audio_path: r.get(12)?,
                transcript: r.get(13)?,
                notes: r.get(14)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn list(&self) -> Result<Vec<SessionSummary>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, created_at, status, stage, progress, error, duration, language, speakers FROM sessions ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SessionSummary {
                id: r.get(0)?,
                title: r.get(1)?,
                created_at: r.get(2)?,
                status: r.get(3)?,
                stage: r.get(4)?,
                progress: r.get(5)?,
                error: r.get(6)?,
                duration: r.get(7)?,
                language: r.get(8)?,
                speakers: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn mark_interrupted(&self) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE sessions SET status='error', stage='Interrupted',error='Transcription interrupted. Retry from saved audio.'
             WHERE status IN ('processing','queued') AND length(audio_path)>0
             AND (id IN (SELECT id FROM captures) OR json_extract(options,'$.imported')=1)", [])?;
        Ok(())
    }

    pub fn delete(&self, sid: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM sessions WHERE id = ?1", rusqlite::params![sid])?;
        Ok(())
    }
}
