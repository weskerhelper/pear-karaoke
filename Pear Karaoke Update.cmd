@echo off
setlocal
title Pear Karaoke Update
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0pear-karaoke-updater.ps1"
if errorlevel 1 (
  echo.
  echo Update did not complete. Your existing Karaoke files were kept or restored.
)
echo.
pause
