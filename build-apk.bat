@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-android.ps1" %*
set "STA_APK_EXIT=%ERRORLEVEL%"
echo.
if not "%STA_APK_EXIT%"=="0" echo APK BUILD FAILED. Read output\android-build.log for details.
echo Press any key to close . . .
pause >nul
exit /b %STA_APK_EXIT%
