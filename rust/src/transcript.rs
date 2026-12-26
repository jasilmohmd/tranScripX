use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::asr::{Segment, Word};
use crate::diarize::Turn;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Utterance {
    pub start: f32,
    pub end: f32,
    pub speaker: i32,
    pub text: String,
}

fn join_words(words: &[Word]) -> String {
    words
        .iter()
        .map(|w| w.word.as_str())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn utterance_from_words(speaker: i32, words: &[Word]) -> Option<Utterance> {
    let text = join_words(words);
    if text.is_empty() {
        return None;
    }
    let start = words.first().map(|w| w.start).unwrap_or(0.0);
    let end = words.last().map(|w| w.end).unwrap_or(start);
    Some(Utterance { start, end, speaker, text })
}

pub fn merge_speakers(segments: &[Segment], turns: &[Turn]) -> Vec<Utterance> {
    if turns.is_empty() {
        return segments
            .iter()
            .filter(|s| !s.text.trim().is_empty())
            .map(|s| Utterance {
                start: s.start,
                end: s.end,
                speaker: 0,
                text: s.text.trim().to_string(),
            })
            .collect();
    }

    let mut utterances: Vec<Utterance> = Vec::new();
    for seg in segments {
        if seg.text.trim().is_empty() {
            continue;
        }
        if seg.words.is_empty() {
            let spk = dominant_speaker(seg.start, seg.end, turns);
            utterances.push(Utterance {
                start: seg.start,
                end: seg.end,
                speaker: spk,
                text: seg.text.trim().to_string(),
            });
            continue;
        }

        if let Some((boundary, left, right)) = find_split(seg, turns) {
            let mut left_words: Vec<Word> = Vec::new();
            let mut right_words: Vec<Word> = Vec::new();
            for w in &seg.words {
                let mid = (w.start + w.end) / 2.0;
                if mid < boundary {
                    left_words.push(w.clone());
                } else {
                    right_words.push(w.clone());
                }
            }
            if let Some(u) = utterance_from_words(left, &left_words) {
                utterances.push(u);
            }
            if let Some(u) = utterance_from_words(right, &right_words) {
                utterances.push(u);
            }
        } else {
            let spk = dominant_speaker(seg.start, seg.end, turns);
            if let Some(u) = utterance_from_words(spk, &seg.words) {
                utterances.push(u);
            }
        }
    }
    utterances
}

fn dominant_speaker(start: f32, end: f32, turns: &[Turn]) -> i32 {
    let mut overlap: HashMap<i32, f32> = HashMap::new();
    for t in turns {
        let ov = end.min(t.end) - start.max(t.start);
        if ov > 0.0 {
            *overlap.entry(t.speaker).or_insert(0.0) += ov;
        }
    }
    if overlap.is_empty() {
        // segment sits in a gap: use the nearest turn
        let mid = (start + end) / 2.0;
        return turns
            .iter()
            .min_by(|a, b| {
                let da = (mid - a.start).abs().min((mid - a.end).abs());
                let db = (mid - b.start).abs().min((mid - b.end).abs());
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|t| t.speaker)
            .unwrap_or(0);
    }
    overlap
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(k, _)| k)
        .unwrap_or(0)
}

fn find_split(seg: &Segment, turns: &[Turn]) -> Option<(f32, i32, i32)> {
    for pair in turns.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.speaker == b.speaker {
            continue;
        }
        let boundary = (a.end + b.start) / 2.0;
        if boundary <= seg.start + 1.0 || boundary >= seg.end - 1.0 {
            continue;
        }
        let left_ov: f32 = turns
            .iter()
            .filter(|t| t.speaker == a.speaker)
            .map(|t| boundary.min(t.end) - seg.start.max(t.start))
            .filter(|v| *v > 0.0)
            .sum();
        let right_ov: f32 = turns
            .iter()
            .filter(|t| t.speaker == b.speaker)
            .map(|t| seg.end.min(t.end) - boundary.max(t.start))
            .filter(|v| *v > 0.0)
            .sum();
        if left_ov >= 1.0 && right_ov >= 1.0 {
            return Some((boundary, a.speaker, b.speaker));
        }
    }
    None
}
