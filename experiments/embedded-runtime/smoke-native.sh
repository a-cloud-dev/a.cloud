#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$PWD/target"}"
cargo build --locked --target wasm32-wasip2 -p acloud-projects-native-consumer-canary
cargo run --locked --bin native_callback -- "$CARGO_TARGET_DIR/wasm32-wasip2/debug/acloud-projects-native-consumer-canary.wasm"
