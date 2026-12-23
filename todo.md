# TODO — Game state and UI coupling

Fix the confirmed resume bug first. The remaining items are refactoring proposals, ordered by priority. Keep the existing Rust workspace and preserve save v1 compatibility throughout.

## P0 — Prevent finished games from reopening

**Reproduced on `d497843` in Chromium**

1. Start a heads-up quick game with 200 chips per player, blinds of 200/400, instant speed and automatic next hand disabled.
2. After a decisive showdown, select **Home**. In the observed hand, the player had 0 chips and the opponent had 400.
3. Select **Resume game**. The same settlement screen opens again.

The [table](crates/poker-ui/src/room/table.rs) checks chip counts, while the [lobby](crates/poker-ui/src/room/home.rs) checks the phase. The [engine](crates/poker-core/src/flow.rs) sets `Phase::Finished` in `next_hand`, which the Home button bypasses.

- [ ] Define a shared rule for when a settled game can continue. Use it in the session, lobby, table navigation and automatic advancement.
- [ ] Test elimination, victory and split pots with a fixed deck. A player with zero chips during a pending all-in must still reach settlement.
- [ ] Verify that finished games stay closed after reload and import, that live games resume, and that the final hand remains in history exactly once.

## P1 — Move turn scheduling out of the table component

- [ ] Move AI turn eligibility, delay selection and automatic next-hand scheduling from [Table](crates/poker-ui/src/room/table.rs) into [poker-session](crates/poker-session/src/game.rs). Let the platform run timers through the existing clock interface.
- [ ] Use a fake clock to verify that suspension, cancellation, restart and late callbacks cannot advance the wrong hand or commit a turn twice.

## P2 — Separate Room responsibilities

- [ ] Extract AI request handling, save queue processing and presentation effects from [Room::send](crates/poker-ui/src/room/mod.rs). Keep navigation and display state in the UI.
- [ ] Test each handler independently. A failed save must preserve the newest snapshot for retry or export. Cancelling an animation must release the current turn without advancing a later one.

## P3 — Keep one authoritative live game

- [ ] Make `GameState` the source of live table state. Generate [save snapshots](crates/poker-session/src/save.rs) for persistence and export. Expose configuration through the session so views can stop reading `active_game` directly.
- [ ] Round-trip the [v1 fixtures](tests/fixtures/saves) and verify the next card, legal actions, stacks, speed, statistics and history after restoration.

## P4 — Give the API boundary typed responses

- [ ] Replace generic JSON responses for configuration, models and logs in [AiGateway](crates/poker-session/src/platform.rs) with typed results. Reuse the existing protocol types and decode responses in the [Web adapter](apps/web/src/gateway.rs).
- [ ] Verify that malformed responses produce a visible error in [settings](crates/poker-ui/src/room/settings.rs), while valid empty lists still render correctly.

## P5 — Separate animation events from replay storage

- [ ] Have engine transitions report ordered events for deals, actions, chip collection, board reveals and awards. Build presentation plans without comparing replay lengths.
- [ ] Verify multi-street all-ins and split side pots. Changing replay text or disabling animations must leave settlement, history and hidden-card visibility unchanged.

## P6 — Review prototype code and overlapping abstractions

- [ ] Trace uses of the [prototype](crates/poker-ui/src/prototype.rs) and [platform helpers](crates/poker-ui/src/platform.rs). Preserve shared behavior and useful tests before removing unused exports or duplicate adapters.
- [ ] Run the native and WASM checks in [AGENTS.md](AGENTS.md), then smoke-test a quick game and a tournament in the browser.
