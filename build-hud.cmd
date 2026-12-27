@echo off
setlocal
where cl >nul 2>nul
if errorlevel 1 (
  echo Open an x64 Native Tools Command Prompt for Visual Studio, then run this file.
  exit /b 1
)
cargo build --release --offline --lib
if errorlevel 1 exit /b 1
if not exist build\plugins mkdir build\plugins
cl /nologo /std:c++17 /EHsc /O2 /LD /MD /Fo:build\pear_karaoke_hud.obj /Fe:build\plugins\pear_karaoke_hud.asi hud\pear_karaoke_hud.cpp /link /OUT:build\plugins\pear_karaoke_hud.asi
if errorlevel 1 exit /b 1
copy /Y target\release\pear_karaoke_prototype.dll build\plugins\pear_karaoke_prototype.dll >nul
echo Built build\plugins\pear_karaoke_hud.asi and pear_karaoke_prototype.dll
