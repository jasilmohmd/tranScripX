# Private local test kit only. No redistribution approval for bundled third-party files.
param(
    [string]$Ffmpeg = 'C:\ProgramData\chocolatey\lib\ffmpeg\tools\ffmpeg\bin\ffmpeg.exe',
    [string]$CudaBin = 'C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.4\bin\x64',
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$stage = Join-Path $root '.build\private-kit'
$res = Join-Path $stage 'resources'
$runtime = Join-Path $res 'python'
function Copy-RuntimeTree($From, $To, [string[]]$Exclude = @()) {
    & robocopy.exe $From $To /E /XJ /MT:8 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP /XF '*.pyc' /XD '__pycache__' @Exclude | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Failed to copy $From to $To" }
}
if (!$SkipBuild) {
    & "$PSScriptRoot\build-desktop.ps1" -PrivateCpu
    $previousTarget = $env:CARGO_TARGET_DIR
    $previousArchive = $env:SHERPA_ONNX_ARCHIVE_DIR
    try {
        $env:CARGO_TARGET_DIR = "$root\.build\cuda-check"
        $env:SHERPA_ONNX_ARCHIVE_DIR = "$root\rust\target\sherpa-onnx-prebuilt"
        & "$root\rust\build-cuda.bat"
        if ($LASTEXITCODE) { throw "CUDA worker build failed" }
    } finally {
        $env:CARGO_TARGET_DIR = $previousTarget
        $env:SHERPA_ONNX_ARCHIVE_DIR = $previousArchive
    }
}
if ((Get-Item $Ffmpeg).Length -lt 1MB) { throw 'Specify the full ffmpeg executable, not a shim.' }
$py = & "$root\.review-venv\Scripts\python.exe" -I -c 'import sys; print(sys.base_prefix)'
if ($LASTEXITCODE -or !(Test-Path "$py\python313.dll")) { throw 'Requires the CPython 3.13 review environment.' }
$crt = Get-Item 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT' |
    Sort-Object FullName -Descending | Select-Object -First 1
if (!$crt) { throw 'Install the VS 2022 x64 runtime redist files on the build machine.' }
New-Item -ItemType Directory -Force -Path $runtime,"$res\review\vartha","$res\models\whisper","$res\models\diarization" | Out-Null
Copy-Item "$root\.build\studio\release\transcripx-studio.exe", "$root\LICENSE", "$PSScriptRoot\Install locally.cmd" $stage
Copy-Item "$root\.build\cpu\release\transcripx-engine.exe","$root\.build\cpu\release\*.dll" $res
# Only the optional subprocess loads CUDA. nvcuda.dll belongs to the installed driver.
New-Item -ItemType Directory -Force "$res\cuda" | Out-Null
Copy-Item "$root\.build\cuda-check\release\transcripx.exe","$root\.build\cuda-check\release\*.dll","$($crt.FullName)\*.dll" "$res\cuda"
Copy-Item "$CudaBin\cublas64_13.dll","$CudaBin\cublasLt64_13.dll","$CudaBin\cudart64_13.dll" "$res\cuda"
Copy-Item $Ffmpeg "$res\ffmpeg.exe"
Copy-Item "$py\python.exe","$py\python3*.dll","$py\LICENSE.txt" $runtime
foreach ($dir in $stage,$res,$runtime) { Copy-Item "$($crt.FullName)\*.dll" $dir }
Copy-RuntimeTree "$py\DLLs" "$runtime\DLLs"
Copy-RuntimeTree "$py\Lib" "$runtime\Lib" @('site-packages','test','tests','idlelib','ensurepip')
Copy-RuntimeTree "$root\.review-venv\Lib\site-packages" "$runtime\Lib\site-packages"
# Ignore user site packages, registry and PYTHONPATH even when another Python is installed.
@('.', 'DLLs','Lib','Lib\site-packages','..\review') | Set-Content "$runtime\python313._pth" -Encoding Ascii
foreach ($sub in '', '\vartha') {
    Copy-Item "$root\review$sub\*.py" "$res\review$sub" -Exclude 'test*'
}
Copy-Item "$root\review\README.md" "$res\review"
Copy-Item "$root\models\whisper\ggml-large-v3-turbo-q5_0.bin" "$res\models\whisper"
Copy-Item "$root\models\diarization\nemo_en_titanet_small.onnx" "$res\models\diarization"
$seg = 'sherpa-onnx-pyannote-segmentation-3-0'
New-Item -ItemType Directory -Force "$res\models\diarization\$seg" | Out-Null
Copy-Item "$root\models\diarization\$seg\model.onnx","$root\models\diarization\$seg\LICENSE" "$res\models\diarization\$seg"
foreach ($model in 'gama','indic-ml','koyal','parakeet','zip-en') {
    Copy-RuntimeTree "$root\models\weights\$model" "$res\models\weights\$model"
}
& "$runtime\python.exe" -B -c 'import sys, provision; assert sys.flags.isolated; print(sys.path); [provision.verify(provision.WEIGHTS / k / n, d) for k, (_, _, files) in provision.SOURCES.items() for n,d in files.items()]'
if ($LASTEXITCODE) { throw 'Staged runtime or weight verification failed' }
Write-Output "Private CPU + CUDA kit staged in $stage"
