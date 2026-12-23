@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>&1 || goto prerequisites
where dx >nul 2>&1 || goto prerequisites
dx build --package poker-web --platform web --release --locked || exit /b 1
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=target"
set "POKER_DIST=%CARGO_TARGET_DIR%\dx\poker-web\release\web\public"
for %%F in (index.html cards\Back-Club.svg art\poker-room.png) do (
  if not exist "%POKER_DIST%\%%F" (
    echo Missing %POKER_DIST%\%%F
    exit /b 1
  )
)
if not defined AI_ALLOW_PRIVATE_ENDPOINTS set "AI_ALLOW_PRIVATE_ENDPOINTS=true"
if "%AI_ALLOW_PRIVATE_ENDPOINTS%"=="true" echo Local mode allows private API addresses. Do not expose this server publicly.
echo click http://127.0.0.1:3000/ to start.
cargo run --locked --release -p poker-server
exit /b %errorlevel%

:prerequisites
echo Install Rust via rustup and dioxus-cli 0.7.10 ^(see README.md^).
pause
exit /b 1
