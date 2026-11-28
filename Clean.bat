@echo off
setlocal
cd /d "%~dp0"
echo ============================================================
echo STA Proxy Manager SSL - Clean
echo ============================================================
echo 1. Clean build files: node_modules, output, dist, target, caches
echo 2. Deep clean: option 1 plus .tools and .xwin-cache
echo 0. Exit
echo.
echo Both options KEEP .private-signing, source code and Git.
echo Output installers will be deleted. Upload/copy them first if needed.
echo Restore tools with install-package.bat or start a build to download them.
echo.
choice /C 120 /N /M "Choose [1/2/0]: "
if errorlevel 3 exit /b 0
if errorlevel 2 goto deep
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\clean.ps1"
goto result
:deep
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\clean.ps1" -Deep
:result
set "STA_CLEAN_EXIT=%ERRORLEVEL%"
if not "%STA_CLEAN_EXIT%"=="0" echo CLEAN FAILED. Read the error above.
echo.
pause
exit /b %STA_CLEAN_EXIT%
