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

// Whisper tokens can end in the middle of a UTF-8 code point. Keep the bytes
// until a whole word is available so even speaker splits stay on word boundaries.
#[derive(Default)]
struct WordBuffer {
    bytes: Vec<u8>,
    start: f32,
    end: f32,
    prob: f32,
}

impl WordBuffer {
    fn push(&mut self, out: &mut Vec<Word>, bytes: &[u8], start: f32, end: f32, prob: f32) {
        if bytes.is_empty() || bytes.starts_with(b"[_") { return; }
        if bytes[0].is_ascii_whitespace() { self.flush(out); }
        if self.bytes.is_empty() {
            self.start = start;
            self.prob = prob;
        }
        self.bytes.extend_from_slice(bytes);
        self.end = end.max(self.start);
        self.prob = self.prob.min(prob);
    }

    fn flush(&mut self, out: &mut Vec<Word>) {
        if self.bytes.is_empty() { return; }
        out.push(Word {
            word: String::from_utf8_lossy(&self.bytes).into_owned(),
            start: self.start,
            end: self.end,
            prob: self.prob,
        });
        self.bytes.clear();
    }
}

pub fn gpu_enabled() -> bool {
    cfg!(any(feature = "cuda", feature = "metal", feature = "vulkan"))
}

impl Asr {
    pub fn check_state(&self) -> Result<()> {
        self.ctx.create_state()?;
        Ok(())
    }

    pub fn load(model: &Path, threads: i32, gpu: bool) -> Result<Self> {
        let mut cp = WhisperContextParameters::default();
        cp.use_gpu = gpu;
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
            let mut buf = WordBuffer::default();
            for j in 0..seg.n_tokens() {
                let Some(tok) = seg.get_token(j) else { continue };
                let td = tok.token_data();
                buf.push(&mut words, tok.to_bytes()?, td.t0 as f32 / 100.0, td.t1 as f32 / 100.0, td.p);
            }
            buf.flush(&mut words);
            if words.iter().map(|w| w.word.as_str()).collect::<String>().trim() != text {
                words.clear(); // Preserve the intact segment if it cannot be aligned.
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

#[test]
fn pieces_of_malayalam_words_stay_together() {
    let mut buf = WordBuffer::default();
    let mut words = vec![];
    for (i, b) in " നമുക്ക് next".bytes().enumerate() {
        buf.push(&mut words, &[b], i as f32, i as f32 + 1., 0.9);
    }
    buf.flush(&mut words);
    assert_eq!(words.len(), 2);
    assert_eq!(words[0].word, " നമുക്ക്");
    assert_eq!(words[1].word, " next");
    assert_eq!(words[0].end, words[1].start);
}
