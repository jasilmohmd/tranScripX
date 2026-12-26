from __future__ import annotations

from pathlib import Path

from . import config
from .audio import load_wav


def available() -> bool:
    return config.DIAR_SEG_MODEL.exists() and config.DIAR_EMB_MODEL.exists()


def diarize(wav_path: Path, num_speakers: int = -1, threshold: float = 0.5) -> list[dict]:
    if not available():
        return []
    import sherpa_onnx

    samples, sr = load_wav(wav_path)
    if sr != 16000:
        raise ValueError(f"expected 16 kHz audio, got {sr}")

    seg_cfg = sherpa_onnx.OfflineSpeakerSegmentationModelConfig(
        pyannote=sherpa_onnx.OfflineSpeakerSegmentationPyannoteModelConfig(model=str(config.DIAR_SEG_MODEL)),
        num_threads=2,
    )
    emb_cfg = sherpa_onnx.SpeakerEmbeddingExtractorConfig(model=str(config.DIAR_EMB_MODEL), num_threads=2)
    cluster_cfg = sherpa_onnx.FastClusteringConfig(num_clusters=num_speakers, threshold=threshold)
    cfg = sherpa_onnx.OfflineSpeakerDiarizationConfig(
        segmentation=seg_cfg,
        embedding=emb_cfg,
        clustering=cluster_cfg,
        min_duration_on=0.3,
        min_duration_off=0.5,
    )
    sd = sherpa_onnx.OfflineSpeakerDiarization(cfg)
    if sd.sample_rate != sr:
        raise ValueError(f"sample rate mismatch: model expects {sd.sample_rate}, got {sr}")
    result = sd.process(samples).sort_by_start_time()
    return [{"start": round(seg.start, 2), "end": round(seg.end, 2), "speaker": int(seg.speaker)} for seg in result]
