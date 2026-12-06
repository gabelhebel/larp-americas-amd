@echo off
rem Asks for the game folder again and remembers it for Start.cmd and Americas.exe. See README.md.
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command ". '%~dp0scripts\GameFolder.ps1'; Read-GameFolder | Out-Null"
echo.
pause
