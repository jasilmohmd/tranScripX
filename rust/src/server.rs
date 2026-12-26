use std::path::PathBuf;
use anyhow::anyhow;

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
use axum::extract::DefaultBodyLimit;
use tower_http::services::ServeFile;
use tower::ServiceExt;

static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../web");

#[derive(Clone)]
pub struct AppState {
    pub cfg: Config,
    pub db: Db,
}

pub struct AppError(pub String);

impl From<serde_json::Error> for AppError {
    fn from(_: serde_json::Error) -> Self {
        AppError("Unable to read this session's transcript".into())
    }
}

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
        .route("/api/sessions/{sid}/audio", get(play_audio))
        .route("/api/sessions/{sid}/edits", axum::routing::post(save_edits))
        .route("/api/sessions/{sid}/explore", axum::routing::post(explore))
        .layer(DefaultBodyLimit::max(256 * 1024 * 1024))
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
        "review": crate::review::installed(&state.cfg),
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
    let mut review = true;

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
            "review" => review = field.text().await.unwrap_or_default() != "off",
            _ => {}
        }
    }

    let Some((fname, bytes)) = audio else {
        return Err(AppError("missing audio field".into()));
    };
    if serde_json::from_str::<Value>(&consent).ok().and_then(|c| c["agreed"].as_bool()) != Some(true) {
        return Err(AppError("Participant consent is required".into()));
    }
    let title = if title.trim().is_empty() {
        "Untitled conversation".to_string()
    } else {
        title.trim().to_string()
    };
    let options = json!({
        "review": review,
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

async fn explore(
    State(state): State<AppState>, AxPath(sid): AxPath<String>, Json(body): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let s = state.db.get(&sid)?.ok_or_else(|| anyhow!("session not found"))?;
    let tr: Value = serde_json::from_str(s.transcript.as_deref().unwrap_or(""))?;
    let mut lines: Vec<crate::transcript::Utterance> = serde_json::from_value(tr["utterances"].clone())?;
    for (i, line) in lines.iter_mut().enumerate() {
        if let Some(edit) = tr["edits"][i].as_str().filter(|s| !s.is_empty()) {
            line.text = edit.to_owned();
        }
    }
    let question = body["question"].as_str().map(str::trim).map(str::to_owned);
    if question.as_ref().is_some_and(|q| q.is_empty() || q.len() > 2000) {
        return Err(AppError("Please enter a short question".into()));
    }
    let result = tokio::task::spawn_blocking(move || {
        crate::llm::explore(&Llm::new(&state.cfg), &lines, question.as_deref())
    }).await.map_err(|_| AppError("Local model stopped".into()))??;
    Ok(Json(json!({"text":result})))
}

async fn save_edits(
    State(state): State<AppState>, AxPath(sid): AxPath<String>,
    Json(edits): Json<Vec<String>>,
) -> Result<Json<Value>, AppError> {
    let s = state.db.get(&sid)?.ok_or_else(|| anyhow!("session not found"))?;
    let mut tr: Value = serde_json::from_str(s.transcript.as_deref().unwrap_or(""))?;
    let lines: Vec<crate::transcript::Utterance> = serde_json::from_value(tr["utterances"].clone())?;
    if edits.len() != lines.len() || edits.iter().any(|e| e.len() > 16000 || e.contains(['\r','\n'])) {
        return Err(AppError("Invalid transcript edits".into()));
    }
    tr["edits"] = json!(edits);
    state.db.update(&sid, &[("transcript", SqlValue::Text(tr.to_string()))])?;
    Ok(Json(json!({"ok": true})))
}

async fn play_audio(
    State(state): State<AppState>,
    AxPath(sid): AxPath<String>,
    req: axum::extract::Request,
) -> Result<Response, AppError> {
    let session = state.db.get(&sid)?.ok_or_else(|| anyhow!("session not found"))?;
    let file = state.cfg.audio_dir().join(format!("{}.wav", session.id));
    let mut resp = ServeFile::new(file).oneshot(req).await.unwrap().into_response();
    resp.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    Ok(resp)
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
    if let Some(display) = tr["display"].as_array() {
        for (i, u) in display.iter().enumerate() {
            let start = u["start"].as_f64().unwrap_or_default() as f32;
            let spk = u["speaker"].as_i64().unwrap_or_default() + 1;
            let text = tr["edits"][i].as_str().filter(|s| !s.is_empty()).or_else(|| u["text"].as_str()).unwrap_or("");
            parts.push(format!("[{}] Speaker {spk}: {text}", crate::llm::ts(start)));
        }
    } else if !cleaned.is_empty() {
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
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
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
