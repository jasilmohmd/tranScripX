$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$exe = Join-Path $PSScriptRoot "..\rust\target\release\transcripx.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Rust binary not built yet. Run: cd rust; cargo build --release" -ForegroundColor Red
    exit 1
}

if (Get-Command ollama -ErrorAction SilentlyContinue) {
    try {
        Invoke-RestMethod "http://127.0.0.1:11434/api/tags" -TimeoutSec 1 | Out-Null
    } catch {
        Write-Host "Starting Ollama ..."
        Start-Process -FilePath "ollama" -ArgumentList "serve" -WindowStyle Hidden
    }
}

& $exe serve
