@echo off
rem Starts the newest unpacked build with the software renderer (run run.cmd once first).
rem Slower, but it works when the graphics driver fails or there is no usable GPU.
cd /d "%~dp0"
if not exist "app\kopercad.exe" goto missing
start "" "app\kopercad.exe" --safe-graphics
exit /b 0
:missing
echo app\kopercad.exe is missing: run run.cmd once first (it unpacks kopercad-latest.zip).
pause
exit /b 1
