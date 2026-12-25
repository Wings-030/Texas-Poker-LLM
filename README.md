# Texas Hold’em LLM

**English** · [简体中文](README.zh-CN.md)　|　[Run locally](#run-locally) · [Connect an LLM](#connect-an-llm) · [Saves and recovery](#saves-and-recovery)

Play no-limit Texas Hold’em in your browser against 1–8 computer opponents. Choose a quick game with fixed blinds or a single-table tournament with rising blinds. **You can play without an API key.** This is a single-player game with virtual chips.

![Six players on the flop, with 300 chips in the pot and action on the player](docs/previews/table-en.jpg)

## Run locally

The game runs in your browser as a Rust WebAssembly app built with Dioxus. A local Axum server delivers the page and handles model requests. You do not need Node.js or npm.

### First-time setup

1. Install [Git](https://git-scm.com/downloads) and [Rustup](https://rustup.rs/). On Windows, follow Rustup’s prompts to install the MSVC C++ build tools. Reopen your terminal after installation.
2. Run the commands below. If you downloaded the source ZIP from GitHub, extract it, open a terminal in the folder containing `Cargo.toml`, and start with `rustup show`.

```sh
git clone https://github.com/Wings-030/Texas-Poker-LLM.git
cd Texas-Poker-LLM
rustup show
cargo install dioxus-cli --version 0.7.10 --locked
```

The [toolchain file](rust-toolchain.toml) selects Rust 1.100.1 and the `wasm32-unknown-unknown` target. The first installation and build need internet access and may take several minutes.

### Start the game

| System | From the repository root |
| --- | --- |
| Windows | Double-click `start.bat` or run `.\start.bat` in PowerShell. |
| macOS / Linux | Run `./start.sh`. If the extracted script lacks execute permission, run `sh start.sh`. |

When the terminal shows `Running` and `poker-server`, **open [http://127.0.0.1:3000/](http://127.0.0.1:3000/) in your browser**. Keep the terminal open while playing. Press Ctrl+C to stop the server. Opening `index.html` directly will not start the game.

**Local API access.** Both launch scripts allow private model endpoints and Clash/Mihomo Fake-IP addresses by default. Keep TUN routing active when using Fake-IP. Every visitor who can reach the server can use it to contact private addresses. Before sharing the server or using a reverse proxy, set `AI_ALLOW_PRIVATE_ENDPOINTS=false` and restart. The standalone server binary restricts requests to public addresses by default.

<details>
<summary>Trouble opening the page?</summary>

- If the shell cannot find `dx`, reopen the terminal and run `dx --version`. Check that Cargo’s bin directory is on your PATH.
- Open the [health endpoint](http://127.0.0.1:3000/api/health). A running server returns JSON containing `"ok":true`. If the connection fails, look for the first error in the terminal.
- If port 3000 is busy, run `PORT=3001 sh start.sh` on macOS or Linux. In PowerShell, run `$env:PORT = "3001"` followed by `.\start.bat`. Open [http://127.0.0.1:3001/](http://127.0.0.1:3001/). Your browser keeps separate saves for each port.

</details>

## Your first hand

Select **EN** in the header, choose **Quick Game** and keep the default 5,000 chips and 25/50 blinds. Click character cards to add or remove opponents, then select **Take a Seat**. The lobby below shows the default six-player setup.

![Lobby with game modes on the left and controls for blinds, difficulty, speed and opponents on the right](docs/previews/lobby-en.jpg)

- **Table** enables legal actions as the hand progresses. When several players go all-in, the game settles each side pot separately.
- **Preferences** controls sound, animation, automatic advancement and beginner assistance.
- **Stats** tracks hands played, VPIP, preflop raises and net chips. **Replays** lets you step through the action while keeping unshown opponents’ cards hidden.

## Connect an LLM

Optionally connect a provider that supports OpenAI Chat Completions. **Connection tests and model decisions may incur charges.**

1. Open **Preferences** and select the fourth tab, **AI API 设置**. Enter your API base URL, usually ending in `/v1`, and your API key.
2. Choose **Load Model List** or enter a model name manually. Select **Test Connection** to verify it. Both actions save the current form first.
3. Under **Character AI**, check **Use model** for each opponent you want to connect. Turn it off for the others. Characters share a provider connection and can have different personalities, playing styles and prompts.

Built-in strategies take over when the provider is unavailable. You can also cancel a pending decision. **Provider settings and keys live in server memory** and must be entered again after a restart. Same-origin tabs share a visitor credential. The server stores logs per visitor, and detailed logs may contain hand data.

## Saves and recovery

IndexedDB stores the current game, preferences, lifetime stats and latest 300 hands. Open the same browser at the same address and choose **Resume game**. Keep the scheme, hostname and port unchanged across upgrades. Browsers keep separate saves for `localhost` and `127.0.0.1`.

- Before changing devices or clearing site data, open **Stats** and select **导出存档** (export). Use **导入存档** (import) to restore the v1 JSON file. Exports omit the API key and visitor credential.
- The app migrates a legacy localStorage save only when IndexedDB has no record. If a read fails, retry before clearing any data. If autosave fails, retry or export your current progress before closing the tab.

## Development and deployment

The [Web client](apps/web) handles browser storage, audio and network requests. The [Axum server](apps/server) serves static files and the API. The [workspace crates](crates) implement the poker engine, local AI, model protocol, session and UI.

The [Private Room frontend proposal (in Chinese)](FRONTEND.zh-CN.md) covers the lobby and first-person table concepts, component boundaries and rollout criteria. The screenshots above show the current release.

```sh
cargo test --locked --workspace --exclude poker-web
cargo check --locked -p poker-web --target wasm32-unknown-unknown
dx build --package poker-web --platform web --release --locked
cargo build --locked --release -p poker-server
```

When launching the server binary directly, set `POKER_DIST` to `target/dx/poker-web/release/web/public`. The launch scripts set this for you. The server binds to `127.0.0.1`. `PORT` defaults to `3000` and `AI_LOG_DIR` to `logs`. Set `DEBUG_AI=true` to enable the health endpoint’s debug flag. For public deployments, use an HTTPS reverse proxy, disable response buffering for SSE and restrict access to the log directory.

### Local mock provider

Run `cargo run --locked -p poker-mock-provider` in a separate terminal alongside the game started with the local script. Enter `http://127.0.0.1:3999/v1`, a dummy key and model `mock-stream`, then enable streaming.

## License and artwork

Copyright (c) 2026 Texas Hold’em LLM contributors.

Licensed under [GNU AGPL-3.0-only](LICENSE). The [lobby artwork](public/art/poker-room.png) was generated with OpenAI’s image generation tool.

[Private room artwork and credits](public/art/private-room/README.md).
