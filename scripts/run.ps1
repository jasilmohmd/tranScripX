$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$port = 8765
$url = "http://127.0.0.1:$port"

if (Get-Command ollama -ErrorAction SilentlyContinue) {
    try {
        Invoke-RestMethod "http://127.0.0.1:11434/api/tags" -TimeoutSec 1 | Out-Null
    } catch {
        Write-Host "Starting Ollama ..."
        Start-Process -FilePath "ollama" -ArgumentList "serve" -WindowStyle Hidden
    }
}

Write-Host "Starting tranScripX at $url ..."
$server = Start-Process -FilePath "uv" -ArgumentList "run", "uvicorn", "app.main:app", "--host", "127.0.0.1", "--port", "$port" -PassThru -NoNewWindow
Start-Sleep -Seconds 3
Start-Process $url
Wait-Process -Id $server.Id
