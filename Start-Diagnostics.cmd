@echo off
rem Starts the game for tracking down a crash: GPU breadcrumbs (DRED) on, whole log in logs\. See scripts\Diagnostics.ps1.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Diagnostics.ps1" %*
set "CODE=%errorlevel%"
echo.
pause
exit /b %CODE%
