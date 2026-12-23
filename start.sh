#!/bin/sh
set -eu
cd "$(dirname "$0")"
command -v cargo >/dev/null && command -v dx >/dev/null || {
    echo "Install Rust via rustup and dioxus-cli 0.7.10 (see README.md)." >&2
    exit 1
}
dx build --package poker-web --platform web --release --locked
export POKER_DIST="${CARGO_TARGET_DIR:-target}/dx/poker-web/release/web/public"
for file in index.html cards/Back-Club.svg art/poker-room.png; do
    test -s "$POKER_DIST/$file" || { echo "Missing $POKER_DIST/$file" >&2; exit 1; }
done
export AI_ALLOW_PRIVATE_ENDPOINTS="${AI_ALLOW_PRIVATE_ENDPOINTS:-true}"
if [ "$AI_ALLOW_PRIVATE_ENDPOINTS" = true ]; then
    echo "Local mode allows private API addresses. Do not expose this server publicly."
fi
exec cargo run --locked --release -p poker-server
