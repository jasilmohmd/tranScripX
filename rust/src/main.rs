mod asr;
mod audio;
mod capture;
mod config;
mod db;
mod device;
mod diarize;
mod download;
mod llm;
mod manglish;
mod pipeline;
mod review;
mod server;
mod transcript;

use std::collections::HashSet;
use std::path::PathBuf;

use clap::{Parser, Subcommand};

use config::Config;
use db::Db;

#[derive(Parser)]
#[command(name = "transcripx", version, about = "Offline conversation capture and readable notes")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    #[command(hide = true)]
    GpuWorker,
    /// Start the local web app
    Serve {
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        no_open: bool,
    },
    /// Transcribe an audio file from the command line
    Transcribe {
        audio: PathBuf,
        #[arg(long, default_value = "Untitled conversation")]
        title: String,
        #[arg(long)]
        language: Option<String>,
        #[arg(long, default_value = "manglish")]
        script: String,
        #[arg(long, default_value = "")]
        glossary: String,
        #[arg(long, default_value_t = -1)]
        speakers: i32,
        /// Skip specialist audio review.
        #[arg(long)]
        fast: bool,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Local, private JSON with original, review and display text for scoring.
        #[arg(long)]
        session_json: Option<PathBuf>,
    },
    /// Download the offline models
    Download {
        #[arg(long)]
        whisper: bool,
        #[arg(long)]
        diar: bool,
    },
    /// Check models, ffmpeg and Ollama
    Doctor,
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut cfg = Config::from_env();
    let cmd = cli.cmd.unwrap_or(Cmd::Serve { port: None, no_open: false });
    match cmd {
        Cmd::GpuWorker => device::worker(&cfg)?,
        Cmd::Serve { port, no_open } => {
            if let Some(p) = port {
                cfg.port = p;
            }
            std::fs::create_dir_all(cfg.upload_dir())?;
            std::fs::create_dir_all(cfg.audio_dir())?;
            let lock = std::fs::File::create(cfg.data_dir.join("service.lock"))?;
            lock.try_lock().map_err(|_| anyhow::anyhow!("This session folder is already in use"))?;
            let db = Db::open(&cfg.db_path())?;
            db.mark_interrupted()?;
            if db.preference()? != device::Preference::Cpu {
                let test = cfg.clone();
                std::thread::spawn(move || device::probe(&test));
            }
            let state = server::AppState { cfg: cfg.clone(), db };
            let app = server::router(state);
            let addr = std::net::SocketAddr::from(([127, 0, 0, 1], cfg.port));
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async move {
                let listener = tokio::net::TcpListener::bind(addr).await?;
                let url = format!("http://{}", listener.local_addr()?);
                println!("tranScripX running at {url}");
                if !no_open {
                    let u = url.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        open_browser(&u);
                    });
                }
                axum::serve(listener, app).await?;
                Ok::<(), anyhow::Error>(())
            })?;
        }
        Cmd::Transcribe { audio, title, language, script, glossary, speakers, out, fast, session_json } => {
            let res = pipeline::run_file(
                &cfg,
                &audio,
                &title,
                language.as_deref(),
                &glossary,
                &script,
                speakers,
                !fast,
            )?;
            println!("Bilingual review: {}", res.review.status);
            if let Some(p) = session_json {
                let report = serde_json::json!({
                    "duration": res.duration, "language": res.language, "options": {"script": script},
                    "transcript": {
                        "segments": res.segments, "review": res.review, "diarization": res.turns,
                        "utterances": res.utterances, "cleaned": res.cleaned,
                        "whisper": transcript::merge_speakers(&res.segments, &res.turns)
                    }
                });
                std::fs::write(p, serde_json::to_vec_pretty(&report)?)?;
            }
            let speaker_count = res.utterances.iter().map(|t| t.speaker).collect::<HashSet<_>>().len();
            println!(
                "Language: {} | Duration: {:.1}s | Speakers: {}",
                res.language, res.duration, speaker_count
            );
            println!("\n{}\n", res.notes);
            let transcript = if res.cleaned.is_empty() {
                llm::format_lines(&res.utterances)
            } else {
                res.cleaned.clone()
            };
            println!("--- Transcript ---\n{transcript}");
            if let Some(p) = out {
                let mut body = res.notes.clone();
                body.push_str("\n---\n\n## Transcript\n\n");
                body.push_str(&transcript);
                std::fs::write(&p, body)?;
                println!("\nWrote {}", p.display());
            }
        }
        Cmd::Download { whisper, diar } => {
            let all = !whisper && !diar;
            if all || diar {
                download::download_diarization(&cfg)?;
            }
            if all || whisper {
                download::download_whisper(&cfg)?;
            }
            println!("\nNotes model (optional, via Ollama):");
            println!("  ollama pull {}", cfg.ollama_model);
        }
        Cmd::Doctor => {
            println!("root: {}", cfg.root.display());
            println!(
                "whisper model: {} ({})",
                cfg.whisper_model.display(),
                if cfg.whisper_ready() { "ok" } else { "missing" }
            );
            println!(
                "diarization: {} ({})",
                cfg.diar_seg.parent().unwrap_or(&cfg.diar_seg).display(),
                if cfg.diarization_ready() { "ok" } else { "missing" }
            );
            let ff = std::process::Command::new(&cfg.ffmpeg)
                .arg("-version")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            println!("ffmpeg: {}", if ff { "ok" } else { "missing" });
            let llm_client = llm::Llm::new(&cfg);
            println!(
                "ollama: {} (available: {}, model {}: {})",
                cfg.ollama_url,
                llm_client.available(),
                cfg.ollama_model,
                llm_client.has_model()
            );
            println!("gpu build: {}", asr::gpu_enabled());
        }
    }
    Ok(())
}
