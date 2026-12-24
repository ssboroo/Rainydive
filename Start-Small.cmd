@echo off
setlocal
cd /d "%~dp0"
if not exist "ggml-small.bin" (
 echo Copy ggml-small.bin from the previous Rainydive Offline folder into this folder.
 pause
 exit /b 1
)
set "RAINY_WHISPER_MODEL=%~dp0ggml-small.bin"
start "" "%~dp0rainydive.exe" --hands-free
