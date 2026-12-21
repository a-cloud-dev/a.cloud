#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$PWD/target"}"
cargo build --locked --target wasm32-wasip2 -p acloud-laravel-projects-guest
export PROJECTS_CANARY_COMPONENT="$CARGO_TARGET_DIR/wasm32-wasip2/debug/acloud-laravel-projects-guest.wasm"
cargo test --locked --features wasm-canary --test authorized_read
