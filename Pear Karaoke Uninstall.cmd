@echo off
setlocal
title Pear Karaoke Uninstall
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0pear-karaoke-uninstall.ps1" -LaunchedFromCmd
if errorlevel 1 (
  echo.
  echo Uninstall did not complete. Existing Karaoke files were kept or restored.
  echo.
  pause
  exit /b 1
)
echo.
pause
start "" /b powershell.exe -NoProfile -WindowStyle Hidden -Command "Start-Sleep -Milliseconds 900; Remove-Item -LiteralPath '%~f0' -Force"
exit /b 0
