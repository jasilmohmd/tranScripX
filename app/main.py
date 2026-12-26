from __future__ import annotations

import json
import shutil
import threading
from pathlib import Path

from fastapi import FastAPI, File, Form, HTTPException, UploadFile
from fastapi.responses import HTMLResponse, PlainTextResponse
from fastapi.staticfiles import StaticFiles

from . import asr, config, db, diarize, llm, pipeline

WEB_DIR = config.ROOT / "web"
UPLOAD_DIR = config.DATA_DIR / "uploads"

app = FastAPI(title="tranScripX", version="0.1.0")
app.mount("/static", StaticFiles(directory=str(WEB_DIR)), name="static")


@app.on_event("startup")
def _startup() -> None:
    config.DATA_DIR.mkdir(parents=True, exist_ok=True)
    UPLOAD_DIR.mkdir(parents=True, exist_ok=True)
    db.init_db()


@app.get("/", response_class=HTMLResponse)
def index() -> HTMLResponse:
    return HTMLResponse((WEB_DIR / "index.html").read_text(encoding="utf-8"))


@app.get("/api/health")
def health() -> dict:
    return {
        "asr": asr.model_info(),
        "diarization": diarize.available(),
        "llm": {"available": llm.available(), "model": config.OLLAMA_MODEL, "has_model": llm.has_model()},
    }


@app.get("/api/sessions")
def sessions() -> list[dict]:
    return db.list_sessions()


@app.post("/api/sessions")
async def create_session(
    audio: UploadFile = File(...),
    title: str = Form("Untitled conversation"),
    consent: str = Form("{}"),
    language: str = Form(""),
    glossary: str = Form(""),
    num_speakers: int = Form(-1),
    script: str = Form("manglish"),
) -> dict:
    sid = db.create_session(
        title=title.strip() or "Untitled conversation",
        consent=consent,
        options={"language": language or None, "glossary": glossary, "num_speakers": num_speakers, "script": script},
        audio_path="",
    )
    suffix = Path(audio.filename or "audio.webm").suffix or ".webm"
    dest = UPLOAD_DIR / f"{sid}{suffix}"
    with dest.open("wb") as f:
        shutil.copyfileobj(audio.file, f)
    db.update_session(sid, audio_path=str(dest))
    threading.Thread(target=pipeline.process_session, args=(sid,), daemon=True).start()
    return {"id": sid}


@app.get("/api/sessions/{sid}")
def get_session(sid: str) -> dict:
    s = db.get_session(sid)
    if not s:
        raise HTTPException(404, "session not found")
    out = dict(s)
    out["transcript"] = json.loads(s["transcript"]) if s.get("transcript") else None
    out["options"] = json.loads(s.get("options") or "{}")
    out["consent"] = json.loads(s.get("consent") or "{}")
    return out


@app.delete("/api/sessions/{sid}")
def delete_session(sid: str) -> dict:
    s = db.get_session(sid)
    if not s:
        raise HTTPException(404, "session not found")
    for p in [s.get("audio_path"), str(config.AUDIO_DIR / f"{sid}.wav")]:
        if p:
            try:
                Path(p).unlink(missing_ok=True)
            except Exception:
                pass
    db.delete_session(sid)
    return {"ok": True}


@app.get("/api/sessions/{sid}/export")
def export_session(sid: str) -> PlainTextResponse:
    s = db.get_session(sid)
    if not s:
        raise HTTPException(404, "session not found")
    tr = json.loads(s["transcript"]) if s.get("transcript") else {}
    parts = [s.get("notes") or f"# {s['title']}", "", "---", "", "## Transcript", ""]
    cleaned = (tr.get("cleaned") or "").strip()
    if cleaned:
        parts.append(cleaned)
    else:
        for u in tr.get("utterances") or []:
            mm, ss = divmod(int(u["start"]), 60)
            parts.append(f"[{mm:02d}:{ss:02d}] Speaker {u['speaker'] + 1}: {u['text']}")
    body = "\n".join(parts).strip() + "\n"
    filename = "".join(ch if ch.isalnum() or ch in "-_ " else "_" for ch in s["title"]).strip() or "notes"
    return PlainTextResponse(
        body,
        media_type="text/markdown; charset=utf-8",
        headers={"Content-Disposition": f'attachment; filename="{filename}.md"'},
    )
