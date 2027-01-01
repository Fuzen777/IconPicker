@echo off
rem Checks the app (icon-picker): formatting, lint and tests of its Rust code, then types, lint and tests of its UI. Stops at the first failure.
rem Passed or not, it then deletes old builds of our own crates from the build folder it used (Prune-Build.ps1), which
rem would otherwise grow by gigabytes a day. Its exit code stays the checks'.
setlocal
cd /d "%~dp0..\icon-picker" || exit /b 1
call :checks
set "RESULT=%ERRORLEVEL%"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Prune-Build.ps1"
exit /b %RESULT%

:checks
cargo fmt --all --check || exit /b 1
cargo clippy --workspace --all-targets -- -D warnings || exit /b 1
cargo test --workspace || exit /b 1
call npm run check || exit /b 1
exit /b 0