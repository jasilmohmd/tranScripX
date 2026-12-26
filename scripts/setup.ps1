$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

Write-Host "== tranScripX setup ==" -ForegroundColor Cyan

if (-not (Get-Command uv -ErrorAction SilentlyContinue)) {
    Write-Host "uv is not installed. Install it from https://docs.astral.sh/uv/ and re-run." -ForegroundColor Red
    exit 1
}

Write-Host "[1/3] Installing Python dependencies ..."
uv sync

Write-Host "[2/3] Downloading offline models (Whisper + speaker diarization) ..."
uv run python scripts/download_models.py

Write-Host "[3/3] Local notes model (Ollama) ..."
if (Get-Command ollama -ErrorAction SilentlyContinue) {
    ollama pull qwen3:4b-instruct-2507-q4_K_M
} else {
    Write-Host "Ollama not found. Notes will use the extractive fallback." -ForegroundColor Yellow
    Write-Host "Install Ollama from https://ollama.com, then run: ollama pull qwen3:4b-instruct-2507-q4_K_M" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "Setup complete. Start the app with: .\scripts\run.ps1" -ForegroundColor Green
