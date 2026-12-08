@echo off
rem Starts the game through larp with the remembered game folder. See README.md.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Start.ps1" %*
set "CODE=%errorlevel%"
if not "%CODE%"=="0" (
  echo.
  pause
)
exit /b %CODE%
