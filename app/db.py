from __future__ import annotations

import json
import sqlite3
import threading
import time
import uuid

from . import config

_lock = threading.Lock()


def _conn() -> sqlite3.Connection:
    config.DATA_DIR.mkdir(parents=True, exist_ok=True)
    c = sqlite3.connect(config.DB_PATH, timeout=30)
    c.row_factory = sqlite3.Row
    return c


def init_db() -> None:
    with _lock, _conn() as c:
        c.execute(
            """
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
            )
            """
        )


def create_session(title: str, consent: str, options: dict, audio_path: str) -> str:
    sid = uuid.uuid4().hex[:12]
    with _lock, _conn() as c:
        c.execute(
            "INSERT INTO sessions (id, title, created_at, status, stage, consent, options, audio_path) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            (sid, title, time.time(), "queued", "Queued", consent, json.dumps(options, ensure_ascii=False), audio_path),
        )
    return sid


def update_session(sid: str, **fields) -> None:
    if not fields:
        return
    cols = ", ".join(f"{k} = ?" for k in fields)
    vals = list(fields.values()) + [sid]
    with _lock, _conn() as c:
        c.execute(f"UPDATE sessions SET {cols} WHERE id = ?", vals)


def get_session(sid: str) -> dict | None:
    with _lock, _conn() as c:
        row = c.execute("SELECT * FROM sessions WHERE id = ?", (sid,)).fetchone()
    return dict(row) if row else None


def list_sessions() -> list[dict]:
    with _lock, _conn() as c:
        rows = c.execute(
            "SELECT id, title, created_at, status, stage, progress, error, duration, language, speakers FROM sessions ORDER BY created_at DESC"
        ).fetchall()
    return [dict(r) for r in rows]


def delete_session(sid: str) -> None:
    with _lock, _conn() as c:
        c.execute("DELETE FROM sessions WHERE id = ?", (sid,))
