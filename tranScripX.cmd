@echo off
cd /d "%~dp0"
if not exist ".build\backend\release\transcripx-engine.exe" goto setup
if not exist "desktop\target\release\transcripx-studio.exe" goto setup
start "" "desktop\target\release\transcripx-studio.exe"
exit /b 0
:setup
echo Run scripts\build-desktop.ps1 to build tranScripX first.
pause
exit /b 1
