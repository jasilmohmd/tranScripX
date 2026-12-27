param([switch]$PrivateCpu)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
$previousTarget = $env:CARGO_TARGET_DIR
$previousArchive = $env:SHERPA_ONNX_ARCHIVE_DIR
try {
    $env:CARGO_TARGET_DIR = Join-Path $root $(if ($PrivateCpu) { '.build\cpu' } else { '.build\backend' })
    $cached = Join-Path $root 'rust\target\sherpa-onnx-prebuilt'
    if (Test-Path "$cached\*win-x64-shared-MT-Release-lib.tar.bz2") {
        $env:SHERPA_ONNX_ARCHIVE_DIR = $cached
    }
    & .\rust\build-cuda.bat $(if ($PrivateCpu) { 'cpu' } else { 'desktop' })
    if ($LASTEXITCODE) { throw "Engine build failed" }
    & .\rust\build-cuda.bat $(if ($PrivateCpu) { 'cpu-test' } else { 'test' })
    if ($LASTEXITCODE) { throw "Engine tests failed" }
    $env:CARGO_TARGET_DIR = Join-Path $root $(if ($PrivateCpu) { '.build\studio' } else { 'desktop\target' })
    & "$HOME\.cargo\bin\cargo.exe" build --manifest-path desktop\Cargo.toml --release --locked
    if ($LASTEXITCODE) { throw "Desktop build failed" }
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:SHERPA_ONNX_ARCHIVE_DIR = $previousArchive
    Pop-Location
}
