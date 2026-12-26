from __future__ import annotations

import os
import sys
from pathlib import Path

from . import config

_model = None


def _setup_cuda_dlls() -> None:
    if sys.platform != "win32":
        return
    try:
        import nvidia.cublas
        import nvidia.cudnn

        for pkg in (nvidia.cublas, nvidia.cudnn):
            bin_dir = Path(pkg.__file__).parent / "bin"
            if bin_dir.exists():
                os.add_dll_directory(str(bin_dir))
    except Exception:
        pass


def pick_device() -> str:
    if config.WHISPER_DEVICE != "auto":
        return config.WHISPER_DEVICE
    try:
        import ctranslate2

        if ctranslate2.get_cuda_device_count() > 0:
            return "cuda"
    except Exception:
        pass
    return "cpu"


def pick_compute(device: str) -> str:
    if config.WHISPER_COMPUTE != "auto":
        return config.WHISPER_COMPUTE
    return "float16" if device == "cuda" else "int8"


_forced_device: str | None = None


def get_model():
    global _model
    if _model is None:
        _setup_cuda_dlls()
        from faster_whisper import WhisperModel

        device = _forced_device or pick_device()
        _model = WhisperModel(
            config.WHISPER_MODEL,
            device=device,
            compute_type=pick_compute(device),
            download_root=str(config.MODELS_DIR / "whisper"),
        )
    return _model


def model_info() -> dict:
    device = _forced_device or pick_device()
    return {"model": config.WHISPER_MODEL, "device": device, "compute": pick_compute(device)}


def transcribe(wav_path: Path, language: str | None = None, initial_prompt: str | None = None):
    global _model, _forced_device
    from .audio import load_wav

    samples, sr = load_wav(wav_path)
    if sr != 16000:
        raise ValueError(f"expected 16 kHz audio, got {sr}")
    kwargs = dict(
        language=language or None,
        beam_size=5,
        vad_filter=True,
        vad_parameters=dict(min_silence_duration_ms=500),
        word_timestamps=True,
        initial_prompt=initial_prompt or None,
        condition_on_previous_text=False,
    )
    try:
        segments, info = get_model().transcribe(samples, **kwargs)
        out = []
        for s in segments:
            words = [
                {"start": round(w.start, 2), "end": round(w.end, 2), "word": w.word, "prob": round(w.probability, 3)}
                for w in (s.words or [])
            ]
            out.append({"start": round(s.start, 2), "end": round(s.end, 2), "text": s.text.strip(), "words": words})
        return out, info.language, round(info.language_probability, 3)
    except RuntimeError as e:
        msg = str(e).lower()
        if _forced_device is None and ("cublas" in msg or "cudnn" in msg or "cuda" in msg):
            _forced_device = "cpu"
            _model = None
            return transcribe(wav_path, language=language, initial_prompt=initial_prompt)
        raise
