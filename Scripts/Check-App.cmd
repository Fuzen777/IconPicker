@echo off
rem Checks the Rust app (icon-picker): formatting, lint and tests of its Rust code, then types, lint and tests of its UI. Stops at the first failure.
setlocal
cd /d "%~dp0..\icon-picker" || exit /b 1
cargo fmt --all --check || exit /b 1
cargo clippy --workspace --all-targets -- -D warnings || exit /b 1
cargo test --workspace || exit /b 1
call npm run check || exit /b 1
