#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== tranScripX setup =="

if ! command -v uv >/dev/null 2>&1; then
  echo "uv is not installed. Install it from https://docs.astral.sh/uv/ and re-run."
  exit 1
fi

echo "[1/3] Installing Python dependencies ..."
uv sync

echo "[2/3] Downloading offline models (Whisper + speaker diarization) ..."
uv run python scripts/download_models.py

echo "[3/3] Local notes model (Ollama) ..."
if command -v ollama >/dev/null 2>&1; then
  ollama pull qwen3:4b-instruct-2507-q4_K_M
else
  echo "Ollama not found. Notes will use the extractive fallback."
  echo "Install Ollama from https://ollama.com, then run: ollama pull qwen3:4b-instruct-2507-q4_K_M"
fi

echo ""
echo "Setup complete. Start the app with: ./scripts/run.sh"
