#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$PWD/target"}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
guest=../embedded-runtime/Cargo.toml
cargo build --locked --manifest-path "$guest" --target wasm32-wasip2 -p vendor-catalog-provider-canary -p vendor-catalog-consumer-canary
cp "$CARGO_TARGET_DIR/wasm32-wasip2/debug/vendor_catalog_provider_canary.wasm" "$work/provider.wasm"
cargo build --locked --manifest-path "$guest" --target wasm32-wasip2 -p vendor-catalog-provider-canary --features wrong-shape
cp "$CARGO_TARGET_DIR/wasm32-wasip2/debug/vendor_catalog_provider_canary.wasm" "$work/wrong.wasm"
export VENDOR_PROVIDER="$work/provider.wasm"
export VENDOR_WRONG_PROVIDER="$work/wrong.wasm"
export VENDOR_CONSUMER="$CARGO_TARGET_DIR/wasm32-wasip2/debug/vendor-catalog-consumer-canary.wasm"
cargo test --locked external_vendor_pair_is_dispatched_only_under_current_authority -- --ignored --nocapture
