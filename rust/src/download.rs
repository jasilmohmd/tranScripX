use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::config::Config;

pub const WHISPER_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin";
pub const SEG_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/sherpa-onnx-pyannote-segmentation-3-0.tar.bz2";
pub const EMB_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/nemo_en_titanet_small.onnx";

pub fn download_file(url: &str, dest: &Path) -> Result<()> {
    if dest.exists() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        println!("  already have {}", dest.display());
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(3600))
        .build()?;
    let mut resp = client.get(url).send().with_context(|| format!("GET {url}"))?;
    if !resp.status().is_success() {
        bail!("download failed ({}): {}", resp.status(), url);
    }
    let total = resp.content_length().unwrap_or(0);
    let tmp = dest.with_extension(format!(
        "{}.part",
        dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    let mut file = std::fs::File::create(&tmp)?;
    let mut buf = vec![0u8; 1 << 20];
    let mut done: u64 = 0;
    loop {
        let n = resp.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        done += n as u64;
        if total > 0 {
            print!("\r    {:.1}/{:.1} MB", done as f64 / 1e6, total as f64 / 1e6);
            let _ = std::io::stdout().flush();
        }
    }
    println!();
    drop(file);
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

fn extract_tar_bz2(archive: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let dec = bzip2::read::BzDecoder::new(file);
    let mut ar = tar::Archive::new(dec);
    ar.unpack(dest)?;
    Ok(())
}

pub fn download_diarization(cfg: &Config) -> Result<()> {
    let base = cfg.models_dir.join("diarization");
    std::fs::create_dir_all(&base)?;
    let seg_dir = base.join("sherpa-onnx-pyannote-segmentation-3-0");
    if !seg_dir.join("model.onnx").exists() {
        let archive = base.join("sherpa-onnx-pyannote-segmentation-3-0.tar.bz2");
        download_file(SEG_URL, &archive)?;
        println!("  extracting segmentation model ...");
        extract_tar_bz2(&archive, &base)?;
        let _ = std::fs::remove_file(&archive);
    } else {
        println!("  already have segmentation model");
    }
    download_file(EMB_URL, &cfg.diar_emb)?;
    println!("Diarization models ready.");
    Ok(())
}

pub fn download_whisper(cfg: &Config) -> Result<()> {
    download_file(WHISPER_URL, &cfg.whisper_model)?;
    println!("Whisper model ready: {}", cfg.whisper_model.display());
    Ok(())
}
