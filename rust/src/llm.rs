use std::time::Duration;

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

use crate::config::Config;
use crate::transcript::Utterance;

pub struct Llm {
    url: String,
    model: String,
    enabled: bool,
    client: reqwest::blocking::Client,
}

const CLEAN_SYSTEM: &str = "You are a careful transcript editor for Malayalam-English (Manglish) conversations. \
You receive raw ASR output with speaker labels and timestamps. Rewrite each line into clean, readable {script_desc}, \
fixing obvious ASR errors, spelling and punctuation. Do not add, remove, or summarize content. \
Keep the exact same format: [mm:ss] Speaker N: text. Keep the same number of lines, timestamps and speaker labels. \
Output only the transcript lines, nothing else.";

const NOTES_SYSTEM: &str = "You turn meeting transcripts into concise, faithful notes. Use only information present in the transcript. \
Do not invent facts, names, numbers or decisions. Return JSON with keys: \
title (string), summary (string, 2-3 sentences), key_points (array of strings), \
decisions (array of strings), action_items (array of objects with task and owner), \
quotes (array of strings, at most 3). If a section has nothing, return an empty array.";

impl Llm {
    pub fn new(cfg: &Config) -> Self {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(900))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        Self {
            url: cfg.ollama_url.trim_end_matches('/').to_string(),
            model: cfg.ollama_model.clone(),
            enabled: cfg.llm_enabled,
            client,
        }
    }

    fn tags(&self) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        let res = self
            .client
            .get(format!("{}/api/tags", self.url))
            .timeout(Duration::from_secs(2))
            .send();
        match res {
            Ok(r) if r.status().is_success() => r
                .json::<Value>()
                .ok()
                .and_then(|v| v.get("models").and_then(|m| m.as_array()).cloned())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub fn available(&self) -> bool {
        !self.tags().is_empty()
    }

    pub fn has_model(&self) -> bool {
        let want = self.model.split(':').next().unwrap_or("");
        self.tags()
            .iter()
            .any(|n| n == &self.model || n.split(':').next().unwrap_or("") == want)
    }

    pub fn generate(&self, prompt: &str, system: Option<&str>, format: Option<&str>) -> Result<String> {
        let mut payload = json!({
            "model": self.model,
            "prompt": prompt,
            "stream": false,
            "think": false,
            "options": { "temperature": 0.1, "num_ctx": 8192 }
        });
        if let Some(s) = system {
            payload["system"] = json!(s);
        }
        if let Some(f) = format {
            payload["format"] = json!(f);
        }
        let mut resp = self
            .client
            .post(format!("{}/api/generate", self.url))
            .json(&payload)
            .send()?;
        if !resp.status().is_success() {
            let body = resp.text().unwrap_or_default();
            if body.to_lowercase().contains("think") {
                payload.as_object_mut().map(|o| o.remove("think"));
                resp = self
                    .client
                    .post(format!("{}/api/generate", self.url))
                    .json(&payload)
                    .send()?;
            } else {
                return Err(anyhow!("ollama error: {body}"));
            }
        }
        let v: Value = resp.json()?;
        Ok(v.get("response").and_then(|r| r.as_str()).unwrap_or("").to_string())
    }
}

pub fn ts(seconds: f32) -> String {
    let s = seconds.max(0.0) as i64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

pub fn format_lines(utterances: &[Utterance]) -> String {
    utterances
        .iter()
        .map(|u| format!("[{}] Speaker {}: {}", ts(u.start), u.speaker + 1, u.text))
        .collect::<Vec<_>>()
        .join("\n")
}

fn chunks(lines: &[String], limit: usize) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut size = 0usize;
    for line in lines {
        if !cur.is_empty() && size + line.len() > limit {
            out.push(std::mem::take(&mut cur));
            size = 0;
        }
        size += line.len() + 1;
        cur.push(line.clone());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn strip_fences(text: &str) -> String {
    let t = text.trim();
    let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).unwrap_or(t);
    let t = t.strip_suffix("```").unwrap_or(t);
    t.trim().to_string()
}

pub fn clean_transcript(llm: &Llm, utterances: &[Utterance], glossary: &str, script: &str) -> String {
    let lines: Vec<String> = format_lines(utterances).split('\n').map(|s| s.to_string()).collect();
    let script_desc = if script == "malayalam" {
        "Malayalam script, keeping English words in English"
    } else {
        "Manglish (Malayalam words written in Latin script, English words kept in English)"
    };
    let system = CLEAN_SYSTEM.replace("{script_desc}", script_desc);
    let mut out = Vec::new();
    for chunk in chunks(&lines, 5000) {
        let mut prompt = String::new();
        if !glossary.trim().is_empty() {
            prompt.push_str(&format!("Glossary (prefer these spellings): {}\n\n", glossary.trim()));
        }
        prompt.push_str(&chunk.join("\n"));
        match llm.generate(&prompt, Some(&system), None) {
            Ok(text) => out.push(strip_fences(&text)),
            Err(_) => out.push(chunk.join("\n")),
        }
    }
    out.join("\n")
}

fn parse_json(text: &str) -> Option<Value> {
    let t = strip_fences(text);
    if let Ok(v) = serde_json::from_str::<Value>(&t) {
        return Some(v);
    }
    let start = t.find('{')?;
    let end = t.rfind('}')?;
    if end > start {
        serde_json::from_str::<Value>(&t[start..=end]).ok()
    } else {
        None
    }
}

fn fallback_notes(utterances: &[Utterance], title: &str) -> String {
    let mut lines = vec![format!("# {title}"), String::new(), "## Summary".into(), String::new()];
    for u in utterances.iter().take(3) {
        lines.push(format!("- **Speaker {}:** {}", u.speaker + 1, u.text));
    }
    lines.extend([String::new(), "## Key points".into(), String::new()]);
    for u in utterances.iter().take(10) {
        lines.push(format!("- [{}] Speaker {}: {}", ts(u.start), u.speaker + 1, u.text));
    }
    lines.extend([
        String::new(),
        "_Notes were generated without the local language model (extractive fallback)._".into(),
    ]);
    lines.join("\n")
}

pub fn make_notes(llm: &Llm, utterances: &[Utterance], title: &str, glossary: &str, cleaned: &str) -> String {
    if !llm.available() || !llm.has_model() {
        return fallback_notes(utterances, title);
    }
    let mut source = if cleaned.trim().is_empty() {
        format_lines(utterances)
    } else {
        cleaned.trim().to_string()
    };
    if source.chars().count() > 12000 {
        source = format!("{}\n[transcript truncated]", source.chars().take(12000).collect::<String>());
    }
    let mut prompt = String::new();
    if !glossary.trim().is_empty() {
        prompt.push_str(&format!("Glossary (prefer these spellings): {}\n\n", glossary.trim()));
    }
    prompt.push_str(&format!("Transcript:\n{source}"));
    let raw = match llm.generate(&prompt, Some(NOTES_SYSTEM), Some("json")) {
        Ok(r) => r,
        Err(_) => return fallback_notes(utterances, title),
    };
    let Some(data) = parse_json(&raw) else {
        return fallback_notes(utterances, title);
    };

    let mut out: Vec<String> = Vec::new();
    let t = data.get("title").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or(title);
    out.push(format!("# {t}"));
    out.push(String::new());
    if let Some(summary) = data.get("summary").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        out.extend(["## Summary".into(), String::new(), summary.trim().to_string(), String::new()]);
    }
    let arr = |key: &str| -> Vec<String> {
        data.get(key)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let kp = arr("key_points");
    if !kp.is_empty() {
        out.push("## Key points".into());
        out.push(String::new());
        out.extend(kp.iter().map(|p| format!("- {p}")));
        out.push(String::new());
    }
    let dec = arr("decisions");
    if !dec.is_empty() {
        out.push("## Decisions".into());
        out.push(String::new());
        out.extend(dec.iter().map(|d| format!("- {d}")));
        out.push(String::new());
    }
    if let Some(acts) = data.get("action_items").and_then(|v| v.as_array()) {
        if !acts.is_empty() {
            out.push("## Action items".into());
            out.push(String::new());
            for a in acts {
                if let Some(obj) = a.as_object() {
                    let task = obj.get("task").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let owner = obj.get("owner").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if task.is_empty() {
                        continue;
                    }
                    if owner.is_empty() {
                        out.push(format!("- [ ] {task}"));
                    } else {
                        out.push(format!("- [ ] {task} — {owner}"));
                    }
                } else if let Some(s) = a.as_str() {
                    out.push(format!("- [ ] {}", s.trim()));
                }
            }
            out.push(String::new());
        }
    }
    let quotes = arr("quotes");
    if !quotes.is_empty() {
        out.push("## Quotes".into());
        out.push(String::new());
        out.extend(quotes.iter().map(|q| format!("> {q}")));
        out.push(String::new());
    }
    out.join("\n").trim().to_string() + "\n"
}

pub fn build_notes_and_clean(
    llm: &Llm,
    utterances: &[Utterance],
    title: &str,
    glossary: &str,
    script: &str,
) -> (String, String) {
    let mut cleaned = String::new();
    if llm.available() && llm.has_model() {
        cleaned = clean_transcript(llm, utterances, glossary, script);
    }
    let notes = make_notes(llm, utterances, title, glossary, &cleaned);
    (notes, cleaned)
}
