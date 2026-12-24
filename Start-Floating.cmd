@echo off
setlocal
cd /d "%~dp0"
if not exist "rainydive.exe" (
  echo Extract this file beside rainydive.exe first.
  pause
  exit /b 1
)
if not defined RAINY_WHISPER_MODEL if not exist "ggml-large-v3-turbo-q5_0.bin" (
  echo Downloading the multilingual Whisper model for local speech recognition...
  powershell.exe -NoProfile -File "%~dp0Install-Voice.ps1"
  if errorlevel 1 (
    pause
    exit /b 1
  )
)
start "" "%~dp0rainydive.exe" --hands-free --compact
