use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Word {
    pub start: f32,
    pub end: f32,
    pub word: String,
    pub prob: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Segment {
    pub start: f32,
    pub end: f32,
    pub text: String,
    pub words: Vec<Word>,
}

pub struct Asr {
    ctx: WhisperContext,
    threads: i32,
}

pub fn gpu_enabled() -> bool {
    cfg!(any(feature = "cuda", feature = "metal", feature = "vulkan"))
}

impl Asr {
    pub fn load(model: &Path, threads: i32) -> Result<Self> {
        let mut cp = WhisperContextParameters::default();
        cp.use_gpu = gpu_enabled();
        let path = model.to_str().context("model path is not valid UTF-8")?;
        let ctx = WhisperContext::new_with_params(path, cp)
            .with_context(|| format!("failed to load whisper model {}", model.display()))?;
        Ok(Self { ctx, threads })
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        language: Option<&str>,
        prompt: Option<&str>,
    ) -> Result<(Vec<Segment>, String)> {
        let mut state = self.ctx.create_state()?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 5 });
        params.set_n_threads(self.threads);
        params.set_language(language);
        params.set_translate(false);
        params.set_token_timestamps(true);
        params.set_no_context(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        if let Some(p) = prompt {
            if !p.trim().is_empty() {
                params.set_initial_prompt(p);
            }
        }
        state.full(params, samples)?;

        let n = state.full_n_segments();
        let mut out = Vec::with_capacity(n.max(0) as usize);
        for i in 0..n {
            let Some(seg) = state.get_segment(i) else { continue };
            let text = seg.to_str_lossy()?.trim().to_string();
            let start = seg.start_timestamp() as f32 / 100.0;
            let end = seg.end_timestamp() as f32 / 100.0;
            let mut words = Vec::new();
            for j in 0..seg.n_tokens() {
                let Some(tok) = seg.get_token(j) else { continue };
                let td = tok.token_data();
                let w = tok.to_str_lossy()?.to_string();
                if w.is_empty() || w.starts_with("[_") {
                    continue;
                }
                words.push(Word {
                    start: td.t0 as f32 / 100.0,
                    end: td.t1 as f32 / 100.0,
                    word: w,
                    prob: td.p,
                });
            }
            if !text.is_empty() {
                out.push(Segment { start, end, text, words });
            }
        }
        let lang_id = state.full_lang_id_from_state();
        let lang = whisper_rs::get_lang_str(lang_id).unwrap_or("unknown").to_string();
        Ok((out, lang))
    }
}
