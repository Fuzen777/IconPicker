@echo off
rem Builds Icon Picker Dev as an optimized app in D:\Dev\Apps\Icon Picker Dev and opens it. The daily Icon Picker keeps running, untouched.
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\..\Publish-Portable.ps1" -Project "%~dp0.." -AppName "Icon Picker" -Dev -Destination "%~1"
exit /b %errorlevel%
