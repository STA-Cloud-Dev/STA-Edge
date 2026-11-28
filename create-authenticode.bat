@echo off
setlocal
cd /d "%~dp0"
echo STA Proxy Manager SSL - Self-signed Authenticode
echo This certificate is for development. It does not remove SmartScreen warnings.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\authenticode.ps1" -Action Create
set "STA_CERT_EXIT=%ERRORLEVEL%"
pause
exit /b %STA_CERT_EXIT%
