# Texas Hold’em LLM

English | [简体中文](README.zh-CN.md)

A single-player No-Limit Texas Hold’em game with a private poker-room aesthetic. Sit down with 1–8 computer opponents, play a quick game or a single-table tournament, and review each hand afterward. Connect an optional LLM API to give the opponents distinct personalities, playing styles, and table talk.

Play in your browser or run the project on your own machine. No API key is required to play with built-in strategies. All chips are virtual; there are no real-money transactions or multiplayer games.

## Preview

An emerald felt table, champagne-gold accents, custom card backs, and eight illustrated character icons carry the visual theme from the lobby to the table. The layout adapts to desktop and mobile screens.

**Lobby**

![Lobby with game modes, opponent selection, and poker artwork](docs/previews/lobby.jpg)

**At the table**

![Nine-player table with community cards, chips, and betting controls](docs/previews/table.jpg)

## Features

- **No-Limit rules:** blinds, minimum raises, all-ins, showdowns, split pots, and multi-player side pots.
- **Two ways to play:** quick games with fixed blinds, or single-table tournaments with rising blinds and player elimination.
- **Your table, your pace:** choose 1–8 opponents, starting chips, blinds, AI difficulty, and game speed.
- **Optional LLM opponents:** enable model decisions per character and customize their personality, playing style, and additional prompt. Built-in heuristic strategies are also available.
- **Statistics and replay:** track VPIP, PFR, WTSD, W$SD, net chips, streaks, and starting-hand results; replay each action while keeping unshown opponent cards hidden.
- **Automatic saves:** retain the active game and up to 300 hands in the browser, with JSON import and export.
- **Chinese and English:** switch languages in the header, with responsive layouts, animations, sound effects, and optional beginner assistance.

## Run locally

Install Rust via [rustup](https://rustup.rs/). Run these commands from the repository root. The toolchain file pins Rust 1.100.1 and the WASM target. The first build downloads dependencies and Dioxus tools.

```sh
rustup show
cargo install dioxus-cli --version 0.7.10 --locked
```

Run `./start.sh` on Linux or macOS, or `start.bat` on Windows. The script builds Dioxus Web and starts Axum. Open http://127.0.0.1:3000/ and stop the server with Ctrl+C. No Node.js installation is needed.

## Connect an LLM

The backend supports the OpenAI Chat Completions protocol. Supply a compatible provider’s base URL, API key, and model name.

1. Open **Preferences → AI API Settings**.
2. Enter the connection details, such as a base URL ending in `/v1`.
3. Click **Get Models** to save the current connection details and fetch models immediately, even with a blank model field. Select a model, then test the connection; tests also save the current form first. If discovery is unavailable, enter the model name manually.
4. Open **Character AI** to enable LLM decisions and set additional prompts for individual opponents.
5. Use **Default Prompts** to edit each character’s personality and playing style.

**API connection, model, and sampling settings are shared by the characters in your browser’s configuration.** The per-character controls select whether to use the model and how the character is prompted; they do not select separate models.

Model actions are checked against the rules engine. Missing configuration, failed requests, or invalid responses lead to a legal fallback action; malformed responses may also be retried or repaired. LLM quality and speed depend on the provider. API calls, including connection tests, use your provider account and may incur charges.

## Saves and recovery

IndexedDB stores the game, preferences, statistics and latest 300 hands per browser origin. Keep the same scheme, host and port across upgrades. Legacy localStorage saves migrate only when the database has no record. Before changing devices or clearing site data, export v1 JSON from Statistics. Import it on the new device to resume. Retry a failed read before clearing anything. If a write fails, retry or export the current game before closing the tab.

Same-origin tabs share a random visitor credential in localStorage. Provider settings and API keys live in server memory and must be reentered after a restart. Save exports omit both the visitor credential and API keys. Per-visitor logs remain on the server and detailed logs may include game content. Restrict filesystem access.

## Development and deployment

`apps/web` hosts the WASM browser adapters. `apps/server` serves HTTP and SSE. The engine, AI, protocol, session, UI and provider crates live in `crates/`. Check native and browser targets separately, then build the release.

```sh
cargo test --locked --workspace --exclude poker-web
cargo check --locked -p poker-web --target wasm32-unknown-unknown
dx build --package poker-web --platform web --release --locked
cargo build --locked --release -p poker-server
```

When starting the binary directly, set `POKER_DIST` to `target/dx/poker-web/release/web/public` (default directory `dist`). The server binds to 127.0.0.1. `PORT` defaults to 3000 and `AI_LOG_DIR` to `logs`. `DEBUG_AI=true` enables the health endpoint’s debug flag. Deploy behind an HTTPS reverse proxy with buffering disabled for SSE.

For trusted local testing, run `cargo run --locked -p poker-mock-provider` and start `AI_ALLOW_PRIVATE_ENDPOINTS=true ./start.sh` in another terminal. Enter `http://127.0.0.1:3999/v1`, a dummy key and model `mock-stream`. Enable streaming. Keep private endpoints disabled on public servers because the switch grants all visitors access to internal destinations.

## License and Artwork

Copyright (c) 2026 Texas Hold’em LLM contributors.

Released under the [GNU Affero General Public License version 3](LICENSE) (AGPL-3.0-only). See [Art Direction](docs/ART_DIRECTION.md) for visual assets, the generated lobby artwork’s prompt, and verification notes.
