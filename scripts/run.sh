#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

PORT=8765
URL="http://127.0.0.1:$PORT"

if command -v ollama >/dev/null 2>&1; then
  if ! curl -s --max-time 1 http://127.0.0.1:11434/api/tags >/dev/null 2>&1; then
    echo "Starting Ollama ..."
    (ollama serve >/dev/null 2>&1 &)
  fi
fi

echo "Starting tranScripX at $URL ..."
(sleep 2 && (open "$URL" 2>/dev/null || xdg-open "$URL" 2>/dev/null || true)) &
exec uv run uvicorn app.main:app --host 127.0.0.1 --port "$PORT"
