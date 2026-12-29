@echo off
rem Starts Icon Picker Dev beside the daily Icon Picker, with its own data: the UI reloads live, and Rust changes rebuild and restart the app.
cd /d "%~dp0..\icon-picker" || exit /b 1
call npm run tauri dev -- --config src-tauri/tauri.dev.conf.json
