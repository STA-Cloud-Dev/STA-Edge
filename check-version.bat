@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\version.ps1" %*
set "STA_VERSION_EXIT=%ERRORLEVEL%"
if not "%STA_VERSION_EXIT%"=="0" pause
exit /b %STA_VERSION_EXIT%
