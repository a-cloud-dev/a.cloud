#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$PWD/target"}"
cargo build --locked --target wasm32-wasip2 -p acloud-projects-provider-canary -p acloud-projects-consumer-canary
cargo run --locked -- "$CARGO_TARGET_DIR/wasm32-wasip2/debug/acloud_projects_provider_canary.wasm" "$CARGO_TARGET_DIR/wasm32-wasip2/debug/acloud-projects-consumer-canary.wasm"
