@echo off
setlocal
set "dest=%LOCALAPPDATA%\Programs\tranScripX"
if defined TRANSCRIPX_TEST_INSTALL set "dest=%TRANSCRIPX_TEST_INSTALL%"
if exist "%dest%" (
  echo This installation folder already exists. Keeping it unchanged.
  goto failed
)
echo Installing tranScripX for this Windows user. This private kit must stay on this PC.
robocopy "%~dp0." "%dest%" /E /XJ /MT:8 /R:1 /W:1 /NFL /NDL /NP /XF "Install locally.cmd"
if errorlevel 8 goto failed
if not exist "%dest%\resources\transcripx-engine.exe" goto failed
if defined TRANSCRIPX_TEST_INSTALL exit /b 0
powershell.exe -NoProfile -Command "$s=(New-Object -ComObject WScript.Shell).CreateShortcut([IO.Path]::Combine([Environment]::GetFolderPath('Programs'),'tranScripX.lnk')); $s.TargetPath=Join-Path $env:dest 'transcripx-studio.exe'; $s.Save()"
if errorlevel 1 goto failed
start "" "%dest%\transcripx-studio.exe"
exit /b 0
:failed
echo Could not finish setup. Check available space and the installation folder.
if not defined TRANSCRIPX_TEST_INSTALL pause
exit /b 1
