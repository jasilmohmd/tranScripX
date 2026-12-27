use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use rusqlite::types::Value as SqlValue;
use serde_json::{json, Value};

use crate::asr::{Asr, Segment};
use crate::config::Config;
use crate::db::Db;
use crate::diarize::Turn;
use crate::llm::Llm;
use crate::transcript::Utterance;
use crate::{audio, diarize, llm, review, transcript};

static JOB_LOCK: Mutex<()> = Mutex::new(());
static ASR_CACHE: Mutex<Option<Arc<Asr>>> = Mutex::new(None);

pub fn get_asr(cfg: &Config) -> Result<Arc<Asr>> {
    let mut guard = ASR_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(a) = guard.as_ref() {
        return Ok(a.clone());
    }
    let asr = Arc::new(Asr::load(&cfg.whisper_model, cfg.threads, false)?);
    *guard = Some(asr.clone());
    Ok(asr)
}

pub fn process_session(cfg: Config, db: Db, sid: String) {
    let _guard = JOB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = run(&cfg, &db, &sid) {
        eprintln!("pipeline error for {sid}: {e:#}");
        let _ = db.update(
            &sid,
            &[
                ("status", SqlValue::Text("error".into())),
                ("stage", SqlValue::Text("Failed".into())),
                ("error", SqlValue::Text(format!("{e:#}"))),
            ],
        );
    }
}

fn set(db: &Db, sid: &str, status: Option<&str>, stage: &str, progress: f64) {
    let mut fields: Vec<(&str, SqlValue)> = vec![
        ("stage", SqlValue::Text(stage.into())),
        ("progress", SqlValue::Real(progress)),
    ];
    if let Some(s) = status {
        fields.push(("status", SqlValue::Text(s.into())));
    }
    let _ = db.update(sid, &fields);
}

fn run(cfg: &Config, db: &Db, sid: &str) -> Result<()> {
    let s = db.get(sid)?.ok_or_else(|| anyhow!("session not found"))?;
    let opts: Value = serde_json::from_str(s.options.as_deref().unwrap_or("{}")).unwrap_or_else(|_| json!({}));
    set(db, sid, Some("processing"), "Converting audio", 0.05);

    let src = Path::new(s.audio_path.as_deref().unwrap_or(""));
    let wav = cfg.audio_dir().join(format!("{sid}.wav"));
    audio::convert_to_wav(&cfg.ffmpeg, src, &wav)?;
    let duration = audio::wav_duration(&wav)?;
    let _ = db.update(sid, &[("duration", SqlValue::Real(duration))]);
    set(db, sid, None, "Transcribing", 0.15);

    let samples = audio::read_wav_16k(&wav)?;
    let language = opts.get("language").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
    let glossary = opts.get("glossary").and_then(|v| v.as_str()).unwrap_or("");
    use crate::device::{self, Preference};
    let preference = db.preference()?;
    let gpu = if preference != Preference::Cpu && device::probe(cfg) {
        set(db,sid,None,"Transcribing on NVIDIA GPU",0.15);
        device::transcribe(cfg,&wav,language,glossary).ok()
    } else { None };
    let ((segments,lang),device) = if let Some(answer) = gpu {
        (answer, "NVIDIA GPU")
    } else if preference == Preference::Gpu {
        return Err(anyhow!("NVIDIA GPU unavailable. Select Automatic or CPU in Settings, then retry."));
    } else {
        let label = if preference==Preference::Auto && device::ready()==Some(true) {
            "CPU (GPU fallback)"
        } else { "CPU" };
        set(db,sid,None,&format!("Transcribing on {label}"),0.15);
        (get_asr(cfg)?.transcribe(&samples, language, Some(glossary))?,label)
    };
    let _ = db.update(sid, &[("language", SqlValue::Text(lang.clone()))]);
    set(db, sid, None, "Separating speakers", 0.55);

    let num_speakers = opts.get("num_speakers").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
    let turns = diarize::diarize(&samples, &cfg.diar_seg, &cfg.diar_emb, num_speakers).unwrap_or_else(|e| {
        eprintln!("diarization skipped: {e:#}");
        Vec::new()
    });
    if std::env::var("TRANSCRIPX_DEBUG").is_ok() {
        eprintln!("--- diarization turns ---");
        for t in &turns {
            eprintln!("  {:.2} - {:.2}  speaker {}", t.start, t.end, t.speaker);
        }
        eprintln!("--- asr segments ---");
        for s in &segments {
            eprintln!("  [{:.2} - {:.2}] {}", s.start, s.end, s.text);
            for w in &s.words {
                eprintln!("      {:.2}-{:.2} {:?}", w.start, w.end, w.word);
            }
        }
    }
    let whisper = transcript::merge_speakers(&segments, &turns);
    let enabled = opts.get("review").and_then(Value::as_bool).unwrap_or(true) && language != Some("hi");
    if enabled { set(db, sid, None, "Checking Malayalam and English against the audio", 0.62); }
    let review = review::run(cfg, &wav, src, &turns, enabled, num_speakers);
    let utterances = review.lines(&whisper);
    let speakers = utterances.iter().map(|u| u.speaker).collect::<HashSet<_>>().len();
    let _ = db.update(sid, &[("speakers", SqlValue::Integer(speakers as i64))]);
    set(db, sid, None, "Preparing transcript and notes", 0.84);

    let script = opts.get("script").and_then(|v| v.as_str()).unwrap_or("manglish");
    let llm_client = Llm::new(cfg);
    let (mut notes, cleaned) = llm::build_notes_and_clean(&llm_client, &utterances, &s.title, &review, script);
    notes.push_str(&review.overlap_notes(script));

    let mut display = utterances.clone();
    if script == "manglish" {
        for line in &mut display { line.text = crate::manglish::latin(&line.text); }
    }
    let data = json!({
        "device": device,
        "display": display,
        "latin": utterances.iter().map(|u| crate::manglish::latin(&u.text)).collect::<Vec<_>>(),
        "alternate_latin": review.rows.iter().map(|u| crate::manglish::latin(&u.alternative)).collect::<Vec<_>>(),
        "draft_latin": review.rows.iter().map(|u| crate::manglish::latin(&u.draft)).collect::<Vec<_>>(),
        "strict_latin": review.rows.iter().map(|u| crate::manglish::latin(&u.strict)).collect::<Vec<_>>(),
        "language": lang,
        "segments": segments,
        "whisper": whisper,
        "whisper_latin": whisper.iter().map(|u| crate::manglish::latin(&u.text)).collect::<Vec<_>>(),
        "review": review,
        "utterances": utterances,
        "cleaned": cleaned,
        "diarization": turns,
    });
    db.update(
        sid,
        &[
            ("transcript", SqlValue::Text(data.to_string())),
            ("notes", SqlValue::Text(notes)),
            ("status", SqlValue::Text("done".into())),
            ("stage", SqlValue::Text("Done".into())),
            ("progress", SqlValue::Real(1.0)),
        ],
    )?;
    Ok(())
}

pub struct FileOutput {
    pub review: review::Review,
    pub language: String,
    pub duration: f64,
    pub segments: Vec<Segment>,
    pub turns: Vec<Turn>,
    pub utterances: Vec<Utterance>,
    pub cleaned: String,
    pub notes: String,
}

pub fn run_file(
    cfg: &Config,
    audio_path: &Path,
    title: &str,
    language: Option<&str>,
    glossary: &str,
    script: &str,
    num_speakers: i32,
    bilingual: bool,
) -> Result<FileOutput> {
    let _guard = JOB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let wav = cfg.audio_dir().join(format!("cli-{}.wav", uuid::Uuid::new_v4().simple()));
    audio::convert_to_wav(&cfg.ffmpeg, audio_path, &wav)?;
    let duration = audio::wav_duration(&wav)?;
    let samples = audio::read_wav_16k(&wav)?;
    let asr = Asr::load(&cfg.whisper_model, cfg.threads, crate::asr::gpu_enabled())?;
    let (segments, lang) = asr.transcribe(
        &samples,
        language,
        if glossary.trim().is_empty() { None } else { Some(glossary) },
    )?;
    let turns = diarize::diarize(&samples, &cfg.diar_seg, &cfg.diar_emb, num_speakers).unwrap_or_else(|e| {
        eprintln!("diarization skipped: {e:#}");
        Vec::new()
    });
    if std::env::var("TRANSCRIPX_DEBUG").is_ok() {
        eprintln!("--- diarization turns ---");
        for t in &turns {
            eprintln!("  {:.2} - {:.2}  speaker {}", t.start, t.end, t.speaker);
        }
        eprintln!("--- asr segments ---");
        for s in &segments {
            eprintln!("  [{:.2} - {:.2}] {}", s.start, s.end, s.text);
            for w in &s.words {
                eprintln!("      {:.2}-{:.2} {:?}", w.start, w.end, w.word);
            }
        }
    }
    let whisper = transcript::merge_speakers(&segments, &turns);
    let review = review::run(cfg, &wav, audio_path, &turns, bilingual && language != Some("hi"), num_speakers);
    let utterances = review.lines(&whisper);
    let llm_client = Llm::new(cfg);
    let (mut notes, cleaned) = llm::build_notes_and_clean(&llm_client, &utterances, title, &review, script);
    notes.push_str(&review.overlap_notes(script));
    let _ = std::fs::remove_file(&wav);
    Ok(FileOutput {
        review,
        language: lang,
        duration,
        segments,
        turns,
        utterances,
        cleaned,
        notes,
    })
}
