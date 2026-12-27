# Run in a public checkout. Never package the private runtime or a project directory.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
$previousTarget = $env:CARGO_TARGET_DIR
try {
    if (Test-Path 'review\vartha\*.py') { throw 'Build from the filtered public checkout.' }
    & .\scripts\build-desktop.ps1 -PrivateCpu
    $env:CARGO_TARGET_DIR = Join-Path $root '.build\gpu'
    & .\rust\build-cuda.bat
    if ($LASTEXITCODE) { throw 'CUDA worker build failed' }
    python installer/notices.py .build/cpu/release .build/studio/release .build/gpu/release
    if ($LASTEXITCODE) { throw 'Notice generation failed' }
    $csc = "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
    $options = @(
        '/nologo','/target:winexe','/platform:x64','/optimize+','/codepage:65001',
        '/win32icon:desktop\icons\icon.ico','/out:.build\tranScripX-Setup-x64.exe',
        '/resource:.build\studio\release\transcripx-studio.exe,transcripx-studio.exe',
        '/resource:.build\cpu\release\transcripx-engine.exe,engine',
        '/resource:.build\gpu\release\transcripx.exe,worker',
        '/resource:LICENSE,LICENSE','/resource:.build\NOTICE.txt,NOTICES','installer\Setup.cs'
    )
    & $csc @options
    if ($LASTEXITCODE) { throw 'Setup compilation failed' }
    Get-FileHash .build\tranScripX-Setup-x64.exe
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    Pop-Location
}
