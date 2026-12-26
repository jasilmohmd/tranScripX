$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
$previousTarget = $env:CARGO_TARGET_DIR
$previousArchive = $env:SHERPA_ONNX_ARCHIVE_DIR
try {
    $env:CARGO_TARGET_DIR = Join-Path $root '.build\backend'
    $cached = Join-Path $root 'rust\target\sherpa-onnx-prebuilt'
    if (Test-Path "$cached\*win-x64-shared-MT-Release-lib.tar.bz2") {
        $env:SHERPA_ONNX_ARCHIVE_DIR = $cached
    }
    & .\rust\build-cuda.bat desktop
    if ($LASTEXITCODE) { throw "CUDA build failed" }
    & .\rust\build-cuda.bat test
    if ($LASTEXITCODE) { throw "CUDA tests failed" }
    $env:CARGO_TARGET_DIR = Join-Path $root 'desktop\target'
    & "$HOME\.cargo\bin\cargo.exe" build --manifest-path desktop\Cargo.toml --release --locked
    if ($LASTEXITCODE) { throw "Desktop build failed" }
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:SHERPA_ONNX_ARCHIVE_DIR = $previousArchive
    Pop-Location
}
