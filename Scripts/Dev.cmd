@echo off
rem Starts Icon Picker Dev beside the daily Icon Picker, with its own data: the UI reloads live (with local Fuzen-Kit JS/CSS), and Rust changes rebuild and restart the app. Pass -LocalRust for local Fuzen-Kit Rust crates.
if exist "%~dp0..\..\Start-Dev.ps1" (
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\..\Start-Dev.ps1" -Project "%~dp0.." -AppName "Icon Picker" %*
    exit /b %errorlevel%
)
cd /d "%~dp0..\icon-picker" || exit /b 1
call npm run tauri dev -- --config src-tauri/tauri.dev.conf.json
