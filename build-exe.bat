@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"
set "STA_NO_PAUSE=0"
if /I "%~1"=="-NoPause" (
  set "STA_NO_PAUSE=1"
  shift
)
echo ============================================================
echo STA Proxy Manager SSL - Windows Build
echo ============================================================
echo Log: "%~dp0output\build.log"
echo.
rem SHIFT does not change %%*. Remove our wrapper-only argument explicitly.
set "STA_BUILD_ARGS=%*"
if "%STA_NO_PAUSE%"=="1" set "STA_BUILD_ARGS=%STA_BUILD_ARGS:~9%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-windows.ps1" %STA_BUILD_ARGS%
set "STA_BUILD_EXIT=%ERRORLEVEL%"
if not "%STA_BUILD_EXIT%"=="0" (
  echo.
  echo BUILD FAILED - Exit code: %STA_BUILD_EXIT%
  echo Read the error above or open "%~dp0output\build.log".
  echo Error summary: "%~dp0output\build-error.txt"
) else (
  echo.
  echo COMMAND FINISHED SUCCESSFULLY. See the result above.
)
echo.
if "%STA_NO_PAUSE%"=="0" (
  echo Press any key to close this build window . . .
  pause >nul
)
exit /b %STA_BUILD_EXIT%
