@echo off
cd /d "%~dp0"
if not exist ".build\backend\release\transcripx.exe" goto setup
if not exist "desktop\target\release\transcripx-desktop.exe" goto setup
start "" "desktop\target\release\transcripx-desktop.exe"
exit /b 0
:setup
echo Run scripts\build-desktop.ps1 to build tranScripX first.
pause
exit /b 1
