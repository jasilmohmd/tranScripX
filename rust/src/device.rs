//! Keep CUDA out of the packaged service's loader dependencies and failure domain.
use crate::{asr::{Asr, Segment}, config::Config, db::Db};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Preference { Auto, Cpu, Gpu }

impl Db {
    pub fn preference(&self) -> Result<Preference> {
        let value: String = self.conn.lock().unwrap().query_row(
            "SELECT COALESCE((SELECT value FROM settings WHERE name='device'),'\"auto\"')",
            [], |row|row.get(0))?;
        Ok(serde_json::from_str(&value)?)
    }

    pub fn set_preference(&self, device: Preference) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT OR REPLACE INTO settings (name,value) VALUES ('device',?1)",
            [serde_json::to_string(&device)?])?;
        Ok(())
    }
}

// This process serves one model directory. Probe in the background so a slow
// driver doesn't delay the microphone. Only a transcription needs to wait.
static GPU: OnceLock<bool> = OnceLock::new();

pub fn probe(cfg: &Config) -> bool {
    *GPU.get_or_init(|| invoke(cfg, None).is_ok())
}

pub fn ready() -> Option<bool> { GPU.get().copied() }

#[derive(Serialize,Deserialize)]
struct Request {
    wav: PathBuf,
    language: Option<String>,
    glossary: String,
}

fn invoke(cfg: &Config, request: Option<Request>) -> Result<Vec<u8>> {
    let exe = if cfg.packaged {
        #[cfg(windows)]
        {
            let windows = std::env::var_os("SystemRoot").context("Windows directory missing")?;
            ensure!(Path::new(&windows).join("System32/nvcuda.dll").is_file(), "NVIDIA driver not installed");
        }
        cfg.root.join("cuda/transcripx.exe")
    } else {
        ensure!(cfg!(feature="cuda"),"No CUDA worker in this build");
        std::env::current_exe()?
    };
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.arg("gpu-worker").env("TRANSCRIPX_WHISPER_MODEL",&cfg.whisper_model)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let data = serde_json::to_vec(&request)?;
    let sent = child.stdin.take().unwrap().write_all(&data);
    let out = child.wait_with_output()?;
    sent?;
    // The pinned whisper.cpp can silently initialise CPU even with use_gpu=true.
    // Require its backend selection message from the actual context.
    ensure!(out.status.success() && String::from_utf8_lossy(&out.stderr).lines()
        .any(|line| line.contains("whisper_backend_init_gpu: using CUDA")),
        "Whisper could not initialise CUDA");
    Ok(out.stdout)
}

pub fn worker(cfg: &Config) -> Result<()> {
    ensure!(cfg!(feature="cuda"),"CUDA worker unavailable");
    let request: Option<Request> = serde_json::from_reader(std::io::stdin())?;
    let engine = Asr::load(&cfg.whisper_model,cfg.threads,true)?;
    if let Some(req) = request {
        let samples = crate::audio::read_wav_16k(&req.wav)?;
        let result = engine.transcribe(&samples,req.language.as_deref(),Some(&req.glossary))?;
        serde_json::to_writer(std::io::stdout(),&result)?;
    } else {
        engine.check_state()?;
    }
    Ok(())
}

pub fn transcribe(cfg: &Config, wav: &Path, language: Option<&str>, glossary: &str)
    -> Result<(Vec<Segment>,String)> {
    ensure!(probe(cfg),"No working CUDA device");
    let bytes = invoke(cfg,Some(Request { wav:wav.into(), language:language.map(str::to_owned), glossary:glossary.into() }))?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[test]
fn preference_persists_and_defaults_to_auto() -> Result<()> {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let path = dir.join("test.db");
    let db = Db::open(&path)?;
    assert_eq!(db.preference()?,Preference::Auto);
    db.set_preference(Preference::Cpu)?;
    drop(db);
    assert_eq!(Db::open(&path)?.preference()?,Preference::Cpu);
    std::fs::remove_file(path)?;
    std::fs::remove_dir(dir)?;
    Ok(())
}
