@echo off
rem Builds larp. Checks the tools first, then asks for the game folder. See README.md.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Build.ps1" %*
set "CODE=%errorlevel%"
echo.
pause
exit /b %CODE%
