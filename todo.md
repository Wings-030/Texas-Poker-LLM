# TODO — Game state and UI coupling

The private room is the default Web build on `Rust-remake`. See [browser measurements and outstanding checks](docs/private-room-validation.zh-CN.md). Keep save v1 and the legacy build available.

## P0 — Prevent finished games from reopening

**Reproduced on `d497843` in Chromium**

1. Start a heads-up quick game with 200 chips per player, blinds of 200/400, instant speed and automatic next hand disabled.
2. After a decisive showdown, select **Home**. In the observed hand, the player had 0 chips and the opponent had 400.
3. Select **Resume game**. The same settlement screen opens again.

The original lobby checked only the phase. The shared [engine predicate](crates/poker-core/src/flow.rs) now recognizes a terminal settlement before the next deal.

- [x] Define a shared rule for when a settled game can continue. Use it in the session, lobby, table navigation and automatic advancement.
- [x] Test elimination, victory and split pots with a fixed deck. A player with zero chips during a pending all-in must still reach settlement.
- [x] Verify that finished games stay closed after reload and import, that live games resume, and that the final hand remains in history exactly once.

## P1 — Move turn scheduling out of the table component

- [x] Move AI turn eligibility, delay selection and automatic next-hand scheduling from [Table](crates/poker-ui/src/room/table.rs) into [poker-session](crates/poker-session/src/game.rs). Let the platform run timers through the existing clock interface.
- [ ] Exercise the timer adapter with a fake clock. Session ownership and delayed commands already have [coverage](crates/poker-session/tests/compat.rs). Verify that suspension, cancellation, restart and late callbacks cannot advance the wrong hand or commit a turn twice.

## P2 — Separate Room responsibilities

- [x] Extract AI request handling, save queue processing and presentation effects from [Room::send](crates/poker-ui/src/room/mod.rs). Keep navigation and display state in the UI.
- [ ] Test each handler independently. A failed save must preserve the newest snapshot for retry or export. Cancelling an animation must release the current turn without advancing a later one.

## P3 — Keep one authoritative live game

- [x] Make `GameState` the source of live table state. Generate [save snapshots](crates/poker-session/src/save.rs) for persistence and export. Expose configuration through the session so views can stop reading `active_game` directly.
- [x] Round-trip the [v1 fixtures](tests/fixtures/saves), compare legal actions and check settled statistics.
- [ ] Add a direct next-card assertion after restoration.

## P4 — Give the API boundary typed responses

- [x] Replace generic JSON responses for configuration, models and logs in [AiGateway](crates/poker-session/src/platform.rs) with typed results. Reuse the existing protocol types and decode responses in the [Web adapter](apps/web/src/gateway.rs).
- [x] Verify that malformed log responses produce a visible error in [settings](crates/poker-ui/src/room/settings.rs) and that an empty log list renders correctly.

## P5 — Separate animation events from replay storage

- [x] Have engine transitions report ordered events for deals, actions, chip collection, board reveals and awards. Build presentation plans without comparing replay lengths.
- [ ] Verify multi-street all-ins and split side pots. Changing replay text or disabling animations must leave settlement, history and hidden-card visibility unchanged.

## P6 — Review prototype code and overlapping abstractions

- [x] Trace uses of the [prototype](crates/poker-ui/src/prototype.rs) and [platform helpers](crates/poker-ui/src/platform.rs). Preserve shared behavior and useful tests before removing unused exports or duplicate adapters.
- [x] Run the native and WASM checks in [AGENTS.md](AGENTS.md), then smoke-test a quick game and a tournament in the browser.

Production starts at `apps/web/src/main.rs` through `PokerApp`. The public `PokerPrototypeApp` and the older platform traits remain exported by `poker-ui`. Review downstream users before removing them.

## Private room follow-up

- [x] Enable `private-room` by default and verify the `--no-default-features` build.
- [x] Cycle focus in all-in confirmation, support Escape and return focus on cancellation.
- [x] Check 2–9 seats in both languages, including the 390 px four-player layout.
- [x] Tie thinking, betting and folding gestures to public state and motion batches. Keep static fallback and reduced motion.
- [x] Capture the running lobby and tables and document browser measurements.
- [ ] Author separate forearm and hand poses for chip pushes and checks. Review joint seams on real displays.
- [x] Check nine seats and keyboard focus at 200% browser zoom in Chromium.
- [ ] Finish physical touch, screen-reader, audio and physical 60 Hz display checks.
