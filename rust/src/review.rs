use crate::{config::Config, diarize::Turn, transcript::Utterance};
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Serialize, Deserialize, Debug)]
pub struct Interruption {
    pub start: f32,
    pub end: f32,
    pub text: String,
    #[serde(default)]
    pub latin: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Reading {
    #[serde(flatten)]
    pub line: Utterance,
    pub draft: String,
    pub strict: String,
    pub alternative: String,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub interruptions: Vec<Interruption>,
}

#[derive(Serialize, Default)]
pub struct Review {
    pub status: String,
    pub rows: Vec<Reading>,
}

fn python(cfg: &Config) -> PathBuf {
    if cfg.packaged { return cfg.root.join("python/python.exe"); }
    cfg.root.join(if cfg!(windows) {
        ".review-venv/Scripts/python.exe"
    } else {
        ".review-venv/bin/python"
    })
}

pub fn installed(cfg: &Config) -> bool {
    python(cfg).is_file() && cfg.root.join("review/worker.py").is_file()
        && ["gama/indic-streaming-stt.nemo", "indic-ml/model.int8.onnx",
            "parakeet/encoder.int8.onnx", "zip-en/encoder-epoch-99-avg-1.int8.onnx"]
            .iter().all(|f| cfg.models_dir.join("weights").join(f).is_file())
}

fn decode(cfg: &Config, wav: &Path, source: &Path, turns: &[Turn], speakers: i32) -> Result<Vec<Reading>> {
    let mut cmd = Command::new(python(cfg));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    if cfg.packaged {
        cmd.env("HF_HUB_OFFLINE", "1").env("HF_HOME", cfg.data_dir.join("cache"))
            .env("TRANSCRIPX_FFMPEG", &cfg.ffmpeg);
    }
    let mut child = cmd.args(["-B", "-X", "utf8"]).arg(cfg.root.join("review/worker.py"))
        .env("TRANSCRIPX_MODELS", &cfg.models_dir)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let data = json!({"wav": wav, "source":source, "turns": turns, "speakers": speakers}).to_string();
    let sent = child.stdin.take().unwrap().write_all(data.as_bytes());
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("review failed: {}", stderr.lines().last().unwrap_or("worker exited"));
    }
    sent?;
    let mut rows: Vec<Reading> = serde_json::from_slice(&output.stdout)?;
    ensure!(!rows.is_empty(), "no bilingual speech detected");
    let mut end = 0.;
    for r in &mut rows {
        for other in &mut r.interruptions {
            other.latin = crate::manglish::latin(&other.text);
        }
        ensure!(r.line.start >= end && r.line.end > r.line.start && !r.line.text.trim().is_empty(),
                "invalid review timestamps or empty text");
        end = r.line.end;
    }
    Ok(rows)
}

pub fn run(cfg: &Config, wav: &Path, source: &Path, turns: &[Turn], enabled: bool, speakers: i32) -> Review {
    let status = if !enabled {
        "off"
    } else if !installed(cfg) {
        "missing"
    } else {
        match decode(cfg, wav, source, turns, speakers) {
            Ok(rows) => return Review { status: "complete".into(), rows },
            Err(e) => { eprintln!("Using Whisper fallback: {e}"); "failed" }
        }
    };
    Review { status: status.into(), rows: vec![] }
}

impl Review {
    pub fn overlap_notes(&self, script: &str) -> String {
        let mut text = String::new();
        for item in self.rows.iter().flat_map(|r| &r.interruptions) {
            if text.is_empty() {
                text.push_str("\n\n## Possible interruptions · verify against audio\n");
            }
            let phrase = if script == "manglish" { &item.latin } else { &item.text };
            text.push_str(&format!("\n- [{}] {phrase}",crate::llm::ts(item.start)));
        }
        text
    }

    pub fn lines(&self, original: &[Utterance]) -> Vec<Utterance> {
        if self.rows.is_empty() { return original.to_vec(); }
        self.rows.iter().map(|r| r.line.clone()).collect()
    }
}
