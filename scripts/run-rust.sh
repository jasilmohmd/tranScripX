#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

EXE="rust/target/release/transcripx"
if [ ! -x "$EXE" ]; then
  echo "Rust binary not built yet. Run: cd rust && cargo build --release"
  exit 1
fi

if command -v ollama >/dev/null 2>&1; then
  if ! curl -s --max-time 1 http://127.0.0.1:11434/api/tags >/dev/null 2>&1; then
    echo "Starting Ollama ..."
    (ollama serve >/dev/null 2>&1 &)
  fi
fi

exec "$EXE" serve
