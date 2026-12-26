use std::path::PathBuf;

use axum::extract::{Multipart, Path as AxPath, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use include_dir::{include_dir, Dir};
use rusqlite::types::Value as SqlValue;
use serde_json::{json, Value};

use crate::asr;
use crate::config::Config;
use crate::db::Db;
use crate::llm::Llm;
use crate::pipeline;

static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../web");

#[derive(Clone)]
pub struct AppState {
    pub cfg: Config,
    pub db: Db,
}

pub struct AppError(pub String);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": self.0 }))).into_response()
    }
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        AppError(format!("{e:#}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError(e.to_string())
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/health", get(health))
        .route("/api/sessions", get(list_sessions).post(create_session))
        .route("/api/sessions/{sid}", get(get_session).delete(delete_session))
        .route("/api/sessions/{sid}/export", get(export_session))
        .route("/static/{*path}", get(static_file))
        .with_state(state)
}

async fn index() -> Html<&'static str> {
    let content = WEB
        .get_file("index.html")
        .and_then(|f| f.contents_utf8())
        .unwrap_or("<h1>tranScripX</h1>");
    Html(content)
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

async fn static_file(AxPath(path): AxPath<String>) -> Response {
    match WEB.get_file(&path) {
        Some(f) => (
            [(header::CONTENT_TYPE, content_type(&path))],
            f.contents().to_vec(),
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    let cfg = state.cfg.clone();
    let llm_info = tokio::task::spawn_blocking(move || {
        let llm = Llm::new(&cfg);
        let available = llm.available();
        let has_model = llm.has_model();
        json!({ "available": available, "model": cfg.ollama_model, "has_model": has_model })
    })
    .await
    .unwrap_or_else(|_| json!({ "available": false, "model": "", "has_model": false }));

    let model_name = state
        .cfg
        .whisper_model
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let device = if asr::gpu_enabled() { "gpu" } else { "cpu" };
    Json(json!({
        "asr": { "model": model_name, "device": device, "ready": state.cfg.whisper_ready() },
        "diarization": state.cfg.diarization_ready(),
        "llm": llm_info,
    }))
}

async fn list_sessions(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let rows = state.db.list()?;
    Ok(Json(json!(rows)))
}

async fn create_session(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Value>, AppError> {
    let mut audio: Option<(String, Vec<u8>)> = None;
    let mut title = "Untitled conversation".to_string();
    let mut consent = "{}".to_string();
    let mut language = String::new();
    let mut glossary = String::new();
    let mut num_speakers: i32 = -1;
    let mut script = "manglish".to_string();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError(format!("multipart error: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "audio" => {
                let fname = field.file_name().unwrap_or("audio.webm").to_string();
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError(format!("upload error: {e}")))?;
                audio = Some((fname, data.to_vec()));
            }
            "title" => title = field.text().await.unwrap_or_default(),
            "consent" => consent = field.text().await.unwrap_or_default(),
            "language" => language = field.text().await.unwrap_or_default(),
            "glossary" => glossary = field.text().await.unwrap_or_default(),
            "num_speakers" => {
                num_speakers = field.text().await.unwrap_or_default().parse().unwrap_or(-1)
            }
            "script" => script = field.text().await.unwrap_or_default(),
            _ => {}
        }
    }

    let Some((fname, bytes)) = audio else {
        return Err(AppError("missing audio field".into()));
    };
    let title = if title.trim().is_empty() {
        "Untitled conversation".to_string()
    } else {
        title.trim().to_string()
    };
    let options = json!({
        "language": if language.is_empty() { Value::Null } else { Value::String(language) },
        "glossary": glossary,
        "num_speakers": num_speakers,
        "script": if script.is_empty() { "manglish".to_string() } else { script },
    });
    let sid = state.db.create_session(&title, &consent, &options.to_string(), "")?;

    let ext = PathBuf::from(&fname)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_else(|| ".webm".to_string());
    std::fs::create_dir_all(state.cfg.upload_dir())?;
    let dest = state.cfg.upload_dir().join(format!("{sid}{ext}"));
    std::fs::write(&dest, &bytes)?;
    state
        .db
        .update(&sid, &[("audio_path", SqlValue::Text(dest.to_string_lossy().to_string()))])?;

    let cfg = state.cfg.clone();
    let db = state.db.clone();
    let sid_clone = sid.clone();
    std::thread::spawn(move || pipeline::process_session(cfg, db, sid_clone));

    Ok(Json(json!({ "id": sid })))
}

async fn get_session(
    State(state): State<AppState>,
    AxPath(sid): AxPath<String>,
) -> Result<Json<Value>, AppError> {
    let Some(s) = state.db.get(&sid)? else {
        return Err(AppError("session not found".into()));
    };
    let transcript: Value = s
        .transcript
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null);
    let options: Value = s
        .options
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_else(|| json!({}));
    let consent: Value = s
        .consent
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_else(|| json!({}));
    Ok(Json(json!({
        "id": s.id,
        "title": s.title,
        "created_at": s.created_at,
        "status": s.status,
        "stage": s.stage,
        "progress": s.progress,
        "error": s.error,
        "duration": s.duration,
        "language": s.language,
        "speakers": s.speakers,
        "transcript": transcript,
        "notes": s.notes,
        "options": options,
        "consent": consent,
    })))
}

async fn delete_session(
    State(state): State<AppState>,
    AxPath(sid): AxPath<String>,
) -> Result<Json<Value>, AppError> {
    let Some(s) = state.db.get(&sid)? else {
        return Err(AppError("session not found".into()));
    };
    if let Some(p) = s.audio_path {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(state.cfg.audio_dir().join(format!("{sid}.wav")));
    state.db.delete(&sid)?;
    Ok(Json(json!({ "ok": true })))
}

async fn export_session(
    State(state): State<AppState>,
    AxPath(sid): AxPath<String>,
) -> Result<Response, AppError> {
    let Some(s) = state.db.get(&sid)? else {
        return Err(AppError("session not found".into()));
    };
    let tr: Value = s
        .transcript
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null);
    let mut parts: Vec<String> = vec![
        s.notes.clone().unwrap_or_else(|| format!("# {}", s.title)),
        String::new(),
        "---".into(),
        String::new(),
        "## Transcript".into(),
        String::new(),
    ];
    let cleaned = tr.get("cleaned").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if !cleaned.is_empty() {
        parts.push(cleaned);
    } else if let Some(utts) = tr.get("utterances").and_then(|v| v.as_array()) {
        for u in utts {
            let start = u.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let speaker = u.get("speaker").and_then(|v| v.as_i64()).unwrap_or(0) + 1;
            let text = u.get("text").and_then(|v| v.as_str()).unwrap_or("");
            parts.push(format!("[{}] Speaker {}: {}", crate::llm::ts(start as f32), speaker, text));
        }
    }
    let body = parts.join("\n").trim().to_string() + "\n";
    let filename: String = s
        .title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
        .collect();
    let filename = filename.trim().to_string();
    let filename = if filename.is_empty() { "notes".to_string() } else { filename };
    Ok((
        [
            (header::CONTENT_TYPE, "text/markdown; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}.md\""),
            ),
        ],
        body,
    )
        .into_response())
}
