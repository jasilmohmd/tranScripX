use std::path::Path;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use sherpa_onnx::{
    FastClusteringConfig, OfflineSpeakerDiarization, OfflineSpeakerDiarizationConfig,
    OfflineSpeakerSegmentationModelConfig, OfflineSpeakerSegmentationPyannoteModelConfig,
    SpeakerEmbeddingExtractorConfig,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Turn {
    pub start: f32,
    pub end: f32,
    pub speaker: i32,
}

pub fn diarize(
    samples: &[f32],
    seg_model: &Path,
    emb_model: &Path,
    num_speakers: i32,
) -> Result<Vec<Turn>> {
    if !seg_model.exists() || !emb_model.exists() {
        return Ok(Vec::new());
    }
    let config = OfflineSpeakerDiarizationConfig {
        segmentation: OfflineSpeakerSegmentationModelConfig {
            pyannote: OfflineSpeakerSegmentationPyannoteModelConfig {
                model: Some(seg_model.to_string_lossy().into_owned()),
                window_shift_ratio: 0.1,
            },
            num_threads: 2,
            ..Default::default()
        },
        embedding: SpeakerEmbeddingExtractorConfig {
            model: Some(emb_model.to_string_lossy().into_owned()),
            num_threads: 2,
            ..Default::default()
        },
        clustering: FastClusteringConfig {
            num_clusters: num_speakers,
            threshold: 0.5,
            ..Default::default()
        },
        min_duration_on: 0.3,
        min_duration_off: 0.5,
    };
    let sd = OfflineSpeakerDiarization::create(&config)
        .ok_or_else(|| anyhow!("failed to create offline speaker diarization"))?;
    let result = sd
        .process(samples)
        .ok_or_else(|| anyhow!("speaker diarization failed"))?;
    let mut turns = Vec::new();
    for s in result.sort_by_start_time() {
        turns.push(Turn {
            start: s.start,
            end: s.end,
            speaker: s.speaker,
        });
    }
    Ok(turns)
}
