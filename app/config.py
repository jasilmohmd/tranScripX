from __future__ import annotations

import os
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = Path(os.environ.get("TRANSCRIPX_DATA", ROOT / "data"))
MODELS_DIR = Path(os.environ.get("TRANSCRIPX_MODELS", ROOT / "models"))
AUDIO_DIR = DATA_DIR / "audio"
DB_PATH = DATA_DIR / "transcripx.db"

WHISPER_MODEL = os.environ.get("TRANSCRIPX_WHISPER", "large-v3-turbo")
WHISPER_DEVICE = os.environ.get("TRANSCRIPX_DEVICE", "auto")
WHISPER_COMPUTE = os.environ.get("TRANSCRIPX_COMPUTE", "auto")

DIAR_SEG_MODEL = MODELS_DIR / "diarization" / "sherpa-onnx-pyannote-segmentation-3-0" / "model.onnx"
DIAR_EMB_MODEL = MODELS_DIR / "diarization" / "nemo_en_titanet_small.onnx"

OLLAMA_URL = os.environ.get("OLLAMA_URL", "http://127.0.0.1:11434")
OLLAMA_MODEL = os.environ.get("TRANSCRIPX_LLM", "qwen3:4b-instruct-2507-q4_K_M")
LLM_ENABLED = os.environ.get("TRANSCRIPX_LLM_ENABLED", "1") != "0"
