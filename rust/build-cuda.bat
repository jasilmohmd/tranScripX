@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
set PATH=%USERPROFILE%\.cargo\bin;C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.4\bin;C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;%PATH%
set CMAKE=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe
if not defined LIBCLANG_PATH set "LIBCLANG_PATH=%USERPROFILE%\.capy\work\libclang\clang\native"
set CUDA_PATH=C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.4
set CUDACXX=nvcc
set CMAKE_GENERATOR=Ninja
set VSINSTALLDIR=
set CMAKE_GENERATOR_INSTANCE=
set CMAKE_BUILD_PARALLEL_LEVEL=8
cd /d "%~dp0"
if "%1"=="cpu" (
  cargo build --release --features desktop --bin transcripx-engine --locked
  exit /b
)
if "%1"=="cpu-test" (
  cargo test --release --features desktop --bin transcripx-engine --locked
  exit /b
)
if "%1"=="test" (
  cargo test --release --features cuda,desktop --bin transcripx-engine --locked
) else (
  if "%1"=="desktop" (
    cargo build --release --features cuda,desktop --bin transcripx-engine --locked
  ) else (
    cargo build --release --features cuda --locked
  )
)
