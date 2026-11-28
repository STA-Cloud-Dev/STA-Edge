@echo off
setlocal
cd /d "%~dp0"
set "STA_INSTALL_ARGS=%*"
set "STA_INSTALL_PAUSE=1"
if /I "%~1"=="-NoPause" (
  set "STA_INSTALL_PAUSE=0"
  set "STA_INSTALL_ARGS=%STA_INSTALL_ARGS:~9%"
)
echo STA Proxy Manager SSL - Windows and Android build packages
echo Missing tools will be downloaded. Existing tools and signing keys are kept.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install-packages.ps1" %STA_INSTALL_ARGS%
set "STA_INSTALL_EXIT=%ERRORLEVEL%"
if not "%STA_INSTALL_EXIT%"=="0" echo INSTALL FAILED. See output\install-package.log
if "%STA_INSTALL_PAUSE%"=="1" pause
exit /b %STA_INSTALL_EXIT%
