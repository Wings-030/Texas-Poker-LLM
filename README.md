# Texas Hold’em LLM

**English** · [简体中文](README.zh-CN.md)　|　[Run locally](#run-locally) · [Connect an LLM](#connect-an-llm) · [Saves and recovery](#saves-and-recovery) · [Development](#development-and-deployment)

Play no-limit Texas Hold’em against **1–8 computer opponents** in a private room in your browser. Use character prompts to encourage Lamp to bluff on the river while Mug plays cautiously, or play the whole table with built-in strategies. **No API key is required to play.** This is a single-player game with virtual chips.

![A six-seat game on the flop. Umbrella, Mug, Lamp, Alarm Clock and Key have checked. The pot is 300 and the player holds the five of clubs and seven of diamonds.](docs/previews/table-en.jpg)

[The lobby](docs/previews/lobby-en.jpg) · [Heads-up](docs/previews/heads-up.jpg) · [Nine seats](docs/previews/nine.jpg) · [Mobile layout](docs/previews/mobile.jpg)

## Run locally

Install [Git](https://git-scm.com/downloads) and [Rustup](https://rustup.rs/). On Windows, follow Rustup’s prompts for the MSVC C++ build tools, then reopen your terminal. The project uses Rust and WebAssembly. No Node.js setup is required.

### 1. Get the source

```sh
git clone https://github.com/Wings-030/Texas-Poker-LLM.git
cd Texas-Poker-LLM
```

To run the `Rust-remake` preview before it lands on `main`, run `git switch Rust-remake` after cloning. If you downloaded a ZIP, extract it and open a terminal in the folder containing `Cargo.toml`.

### 2. Install the build tools once

```sh
rustup show
cargo install dioxus-cli --version 0.7.10 --locked
```

The [toolchain file](rust-toolchain.toml) selects Rust 1.100.1 and the `wasm32-unknown-unknown` target. The first install and build require internet access and can take several minutes.

### 3. Launch the game

| System | Run from the repository root |
| --- | --- |
| Windows | Double-click [start.bat](start.bat) or run `.\start.bat` in PowerShell |
| macOS or Linux | Run `sh start.sh` using [start.sh](start.sh) |

Once Cargo shows `Running` for `poker-server`, open **[http://127.0.0.1:3000/](http://127.0.0.1:3000/)**. Keep the terminal open while playing. Press Ctrl+C to stop the server.

> [!WARNING]
> Both scripts allow model requests to private network addresses, including Clash/Mihomo Fake-IP destinations. Keep the server local. Before exposing it through a proxy, set `AI_ALLOW_PRIVATE_ENDPOINTS=false` and restart. Otherwise, visitors could use the server to reach your private network.

<details>
<summary>If the game does not open</summary>

- **Missing dx** — Run `dx --version`. If it fails, reopen your terminal and check that Cargo’s bin directory is on your PATH.
- **Connection refused** — Check [server health](http://127.0.0.1:3000/api/health) for `"ok":true`. If it fails, check the first error in the launch terminal. Opening `index.html` directly bypasses the server.
- **Port in use** — Run `PORT=3001 sh start.sh` on macOS or Linux. In PowerShell, run `$env:PORT = "3001"` followed by `.\start.bat`. Open [port 3001](http://127.0.0.1:3001/). Changing the port gives you a separate browser save.
- **Fake-IP routing** — Keep TUN routing active when using Clash or Mihomo in Fake-IP mode.

</details>

## Your first hand

Use **中 / EN** in the lobby to switch languages. Choose a seat or set up a custom game.

| Lobby action | Starting chips per player | Table rules |
| --- | ---: | --- |
| **Quick seat** | 5,000 | Fixed at 25/50 on the default six-seat table |
| **Table Settings** | Custom | Choose the stakes, speed and opponents, then select **Take a Seat** |
| **Tournament** | 10,000 by default | Start at 50/100 and rise every five hands by default |

The underline marks the active seat. **Game Info** shows the action history and how each pot was awarded. The slider and presets only change the amount. The **Raise to** amount includes the chips you already put in on this street. If you already put in 50 and raise to 150, you add 100 chips. All-in requires confirmation. Press Esc to cancel.

Open **Preferences → Table Settings** to adjust sound, animation and automatic advancement. To see **Hints** on your turn, enable both **Beginner Assistant** and **Show hints**. Instant speed and the system reduced-motion setting skip character gestures and card and chip flights.

After the hand, open **Replays** to step through decisions or **Stats** to check your net chips, VPIP and preflop raise rate. Replays keep unrevealed opponent cards hidden.

## Connect an LLM

The game supports OpenAI-compatible Chat Completions services. **Connection tests and model decisions may incur charges.** To try the controls without a paid provider, use the [local mock](#local-mock-provider).

1. Open **Preferences → API connection**. Enter the provider’s base URL, usually ending in `/v1`, and your API key.
2. Choose **Load Model List** or type a model ID directly. **Test Connection** sends a short chat request, even if the provider does not list that model. Both buttons use the draft and leave your saved connection unchanged.
3. Open **Characters & prompts**. Turn **Enable model** off for opponents that should use built-in strategies. All characters share the connection. Each has its own personality, playing style and additional instructions.
4. Preview the system prompt, then select **Save changes** to apply all tabs. **Cancel** or closing the dialog discards edits. Clearing logs takes effect immediately.

![Lamp’s character editor with the eight opponents, personality, playing style and additional instructions](docs/previews/characters-en.png)

For example, try giving one opponent this instruction, then review their river decisions in **Replays**.

> On the river, bluff less often against players who call frequently. Keep your table talk short.

The preview excludes live hand data. During play, the model receives the acting character’s cards, public information and legal actions. A failed request falls back to a legal action. You can also cancel a pending model decision.

## Saves and recovery

| Data | Where it lives | What to expect |
| --- | --- | --- |
| Game, preferences, character prompts, lifetime stats and the last 300 hands | Browser IndexedDB | Return in the same browser at the same address and select **Resume game** |
| Model connection and key | Server process memory, scoped to a browser visitor | Re-enter after a server restart or an endpoint change. Same-origin tabs share the configuration |
| Request logs | Server disk, separated by visitor | **Debug & Logs** lets you inspect, download or clear logs. Detailed logs can include prompts and hand data |

Before moving devices, open **Stats → 导出存档** to export a v1 JSON save. Use **导入存档** to import it. Confirming the import replaces your current game, history and preferences. The file excludes API credentials but includes your character instructions.

If a save appears missing, check the scheme, host and port first. `localhost` and `127.0.0.1` have separate storage. The app migrates an older localStorage save only when IndexedDB has no record. Retry a failed read before clearing data. If autosave fails, retry or export before closing the tab.

## Development and deployment

The [Dioxus Web client](apps/web) runs the [poker engine](crates/poker-core) and [session](crates/poker-session) in WebAssembly. The [Axum server](apps/server) serves the app and handles [model requests](crates/poker-llm). The [UI](crates/poker-ui) and server share the [prompt and API contracts](crates/poker-protocol).

```sh
cargo test --locked --workspace --exclude poker-web
cargo check --locked -p poker-web --target wasm32-unknown-unknown
dx build --package poker-web --platform web --release --locked
cargo build --locked --release -p poker-server
```

### Local mock provider

Start the game with the local launch script. In a second terminal run `cargo run --locked -p poker-mock-provider`. Set the base URL to `http://127.0.0.1:3999/v1`, enter a dummy key, choose `mock-stream` and enable streaming under **Model parameters**. Use **Test Connection** to verify the setup.

<details>
<summary>Server options and previous layout</summary>

The server binds to `127.0.0.1`. When running the binary directly, point `POKER_DIST` at the build output. The launch scripts do this automatically.

| Variable | Default for the standalone binary | Purpose |
| --- | --- | --- |
| `POKER_DIST` | `dist` | For the release build above, use `target/dx/poker-web/release/web/public` |
| `PORT` | `3000` | HTTP port |
| `AI_LOG_DIR` | `logs` | Keep request logs outside the public directory |
| `AI_ALLOW_PRIVATE_ENDPOINTS` | `false` | Both local launch scripts default to `true` |
| `DEBUG_AI` | `false` | Enables the debug flag in the health response |

For a shared deployment, use an HTTPS reverse proxy, disable buffering for server-sent events and restrict access to logs. Keep private endpoints disabled.

To build the previous layout, run `dx build --package poker-web --platform web --release --locked --no-default-features` and serve its output directly. Both layouts use v1 saves. Export a backup first and keep the same browser origin. Running a launch script rebuilds the default private room.

</details>

[Frontend design (Chinese)](FRONTEND.zh-CN.md) · [Browser validation (Chinese)](docs/private-room-validation.zh-CN.md) · [Contributor guidelines](AGENTS.md)

## License and artwork

Copyright (c) 2026 Texas Hold’em LLM contributors.

Licensed under [GNU AGPL-3.0-only](LICENSE). See the [private room artwork credits](public/art/private-room/README.md) for the cast, room and table materials. The [original lobby image](public/art/poker-room.png) was generated with OpenAI Image Generation.
