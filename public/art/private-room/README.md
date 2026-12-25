# Private room artwork · v1

Original artwork generated for Texas Poker LLM with OpenAI Image Generation using the [lobby](../../../docs/previews/private-room-lobby.png) and [table](../../../docs/previews/private-room-table.png) design studies. The project owner authorized new runtime artwork and attribution for this redesign. Distributed with the project under [AGPL-3.0-only](../../../LICENSE).

| WebP (quality 91) | PNG source and runtime dimensions | Source file size (rounded up) | Contents in reading order |
| --- | --- | --- | --- |
| lobby.webp | 1672 × 941 | 94 KiB | Lobby, lamp host and empty chair |
| room.webp | 1914 × 822 | 70 KiB | Empty room behind the players |
| cast-a.webp | 1254 × 1254 | 279 KiB | LP, MG, UM, AC |
| cast-b.webp | 1254 × 1254 | 297 KiB | KY, SP, CK, PN |

Dioxus re-encodes the WebP assets during the release build. See the [browser measurements](../../../docs/private-room-validation.zh-CN.md) for actual response sizes.

Each transparent cast sheet has four square cells. The client clips the selected cell using the code in the local character registry. Cards, bets and outcomes are rendered separately from game state.

## Table materials and motion · v2

The 160 × 160 tile in `felt.svg` is original procedural SVG for this project, authored with Codex and distributed under the same AGPL-3.0-only license. Its monochrome, stitched turbulence adds fine variation to the CSS cloth gradient. The leather edge, chips and lobby line icons are drawn in CSS and Rust RSX.

Each seated actor reuses the v1 sheet at its original resolution. Two clipped views share the same cell, with the pivot and contact offset set by character code in [table.css](../../../crates/poker-ui/src/room/club/table.css). No additional character artwork or remote fonts are loaded.
