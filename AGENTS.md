# AGENTS.md — Texas Hold’em LLM (Rust + Dioxus Refactor)

Repository-level engineering constraints. Every agent working in this repository MUST follow these rules strictly.

## 1. Scope & Sources of Truth

- **Goal**: Refactor the single-player No-Limit Texas Hold’em app **Texas Hold’em LLM** into a 100% pure Rust codebase shared across **Web (WASM)** and **Windows Desktop**.
- **Authoritative Docs**: Follow `docs/RUST_DIOXUS_REFACTOR.md` for overall architecture and contracts, `docs/phases/README.md` and `docs/phases/P0-*.md`–`P7-*.md` for phase-by-phase execution scope and acceptance gates, and `docs/ART_DIRECTION.md` for visual/asset standards. If legacy `README` files conflict with source code (e.g., visitor keys stored in memory only), follow the source code and `docs/RUST_DIOXUS_REFACTOR.md`.
- **Product Boundary**: Keep single-player virtual-chip gameplay (1–8 AI opponents; Quick Game and Single-Table Tournament). Do not introduce real-money gambling or authoritative multiplayer poker servers.
- **License**: `AGPL-3.0-only`. Never alter the license, strip copyright notices, or add license-incompatible dependencies or unlicensed assets.
- **Legacy Code Protection**: Until migration sign-off is complete, existing `src/`, `server/`, and `package.json` are read-only behavioral references and fixture sources. **Do not modify or prematurely delete legacy source files** unless explicitly instructed by the user.

## 2. Hard Stack Rules: 100% Pure Rust

1. **No JS / TS / Node Mixing**:
   - Do not add new `.js`, `.ts`, `.tsx`, or `.jsx` source files, handwritten JS bridge scripts, or new `npm` dependencies.
   - Reuse existing static assets only (`src/styles.css`, `public/art/`, `public/cards/`, `shared/ai-characters.json`). Web WASM loader glue is generated solely by `dx` / `wasm-bindgen` at build time and must not be hand-edited.
2. **Fixed Stack Choices**:
   - **UI & Clients**: Dioxus Web (WASM) + Dioxus Desktop (Windows WebView2).
   - **Backend & LLM**: Axum + Tokio + Reqwest + Rustls.
   - **Windows Storage**: **SQLite** with transactional commits (manage SQLite schema version independently from external `SaveData v1`).
   - **Web Storage**: Pure Rust WASM crates (`rexie` / `indexed_db_futures` + `serde-wasm-bindgen`) directly accessing the existing IndexedDB (`solo-texas-holdem`, v1, object store `saves`, key `solo-texas-holdem-save`) as native JS objects.
   - **Animations & Audio**: Measure layout rectangles via Dioxus `MountedEvent::get_client_rect()`; render card/chip flights declaratively in RSX + CSS custom properties / `@keyframes` (animate `transform` and `opacity` only); synthesize the 6 sound effects via `web-sys` (Web Audio) on Web and pure Rust native audio (`rodio`) on Windows.
   - **Mock LLM Provider**: Implement pure Rust `crates/poker-mock-provider` (Axum) in the workspace to replace `server/mockProvider.js`.
3. **Architecture & Dependency Boundaries**:
   - Strictly unidirectional: `apps/*` → `crates/*`. `poker-ui` depends on platform traits only and must never depend on `apps/web` or `apps/desktop`.
   - Enable platform-specific Dioxus features only in `apps/web` and `apps/desktop`, and check/build them separately to prevent Cargo workspace feature unification from leaking native-only dependencies (`tokio`, SQLite, `rustls`, `rodio`) into `wasm32-unknown-unknown`.
   - `poker-core` must remain 100% pure and side-effect-free: no system clock, global RNG, env vars, network, filesystem, or UI access. Inject deck order, timestamps, and IDs from upper layers.
   - Never hold Dioxus `Signal` read/write guards or SQLite transaction locks across `.await` points.

## 3. Domain & Security Invariants (Non-Negotiable)

### 3.1 Poker Rules & Data Contracts
- **Chip Semantics & Conservation**: Chips are non-negative integers and net deltas are signed integers, all checked for overflow and bounded within JS safe integer limits (`±(2^53 - 1)`). Strictly distinguish `RaiseTo` targets from incremental deductions. Every state transition must satisfy conservation assertions (pre-settlement: remaining stacks + pot == pre-hand total; post-settlement: sum of stacks == pre-hand total and sum of net deltas == 0; display-only `potTotal` must not be double-counted).
- **Information Visibility**: Never reveal opponent hole cards on uncontested wins; expose only eligible hands at showdown. Build replay and LLM payloads via dedicated allowlist projections—never leak hidden opponent cards or remaining deck order.
- **Single-Commit Ownership & Deduplication**: Guard action commits with local session `generation` + `gameId / handId / turnId / characterId / requestId` so a turn executes at most once. Deduplicate completed hands by `{gameId}-hand-{handNumber}`; cap stored history at the latest 300 hands while updating cumulative statistics independently.
- **SaveData v1 Compatibility**: Preserve exact `SaveData v1` field names and shapes (camelCase, `all-in`, string ranks, millisecond timestamps) across round-trips. On load failure, never silently overwrite existing data with a fresh empty save. On write failure, retain the in-memory snapshot and keep retry + JSON export available.

### 3.2 HTTP API, Visitor Isolation & Security
- **13 `/api/*` Endpoints**: Match `server/server.js` paths, status codes, JSON/SSE shapes, and error types. Preserve `X-Request-ID`, 2 MiB JSON body limit, and `Cache-Control: no-store` (plus `no-transform` for SSE streams).
- **Visitor & Credential Isolation**: Enforce a 64-char lowercase hex `X-Poker-Client-Token` on all `/api/*` routes except `/api/health`, deriving `scope = SHA-256(token)` to isolate in-memory configs, request coordinators, and log directories. Never log, return, or persist raw tokens or full API keys. API keys live in process memory only and are never written to disk.
- **SSRF & Transport Safety**: Allow public unicast IPs only by default. Validate **every** resolved IP for a target hostname, connect strictly to validated addresses while preserving original-hostname TLS verification, explicitly disable environment proxy bypass, and refuse 3xx redirects. `AI_ALLOW_PRIVATE_ENDPOINTS=true` is for trusted local testing only; desktop local-endpoint toggles must never be altered by imported saves.
- **Concurrency Coordination**: Atomically register and release `(scope, gameId, characterId)` and `(scope, requestId)` across all return, error, panic, and cancellation paths. Return HTTP 409 `CONCURRENT_REQUEST` on conflicts.
- **No Paid External API Calls**: Automated tests and local verification must use dummy tokens and `poker-mock-provider` only.

## 4. Engineering & Build Discipline

- **Phase-Driven Development Protocol (Mandatory)**:
  1. **Execute Strictly in Order (`P0 → P7`)**: Follow the phase roadmap in `docs/phases/README.md`. Never skip prerequisites or start the next phase until the current phase passes all automated gates and receives explicit user (PM) sign-off.
  2. **Read Before Coding**: Before writing code for any phase, read its dedicated specification (`docs/phases/P<n>-*.md`) in full and confirm its **In Scope**, **Out of Scope**, and **Verification Gates**.
  3. **Strict Scope Containment**: Deliver only the current phase (or a user-scoped sub-task within it). Never silently implement future-phase features or dump thousands of unverified lines across multiple phases.
  4. **Mandatory Phase Exit Loop**: At the end of every phase: (a) run all automated gates listed in that phase's spec, (b) present a clear report separating automated results from the PM manual acceptance checklist, (c) update the phase status and commit hash in `docs/phases/README.md` upon completion, and (d) wait for user sign-off before advancing to `P<n+1>`.
- **Differential & Contract Testing**: Generate static fixtures from the legacy implementation first, then verify Rust against them. When behavior diverges, never silently weaken assertions—record the reproduction input and both outputs for the user to adjudicate.
- **Build Hygiene**:
  - Configure root `Cargo.toml` `[profile.dev]` to trim debug symbols (e.g., `debug = "line-tables-only"`) and enable `[profile.dev.package."*"] opt-level = 1` to control `target/` growth and link times.
  - Starting from `P0`, verify both Web (WASM) and Windows Desktop targets compile after every change.
- **Required Phase Verification Gates (run before every commit)**:
  ```sh
  cargo fmt --all -- --check
  cargo clippy --locked -p poker-core -p poker-ai -p poker-session -p poker-protocol -p poker-llm -p poker-server -p poker-mock-provider --all-targets -- -D warnings
  cargo test --locked -p poker-core -p poker-ai -p poker-session -p poker-protocol -p poker-llm -p poker-server -p poker-mock-provider
  cargo check --locked -p poker-web --target wasm32-unknown-unknown
  cargo check --locked -p poker-desktop
  ```
  (Before all crates exist in early phases, run the corresponding subset for existing crates.)
- **Honest Verification Reporting**: For UI, animation, audio, IndexedDB, or Windows packaging changes, explicitly separate automated checks passed from manual checks requiring user confirmation. Never claim unexecuted checks.

## 5. Git & Collaboration Rules

- **Branching**: Make small, milestone-scoped commits on `Rust-remake` (or the user-specified feature branch).
- **Commit Messages**: Use English Conventional Commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `chore:`).
- **Restricted Actions**: Never run `git push`, `git reset --hard`, force-push, or clean untracked files without explicit user approval. Never commit runtime configs, secrets, temporary logs, or build artifacts.
