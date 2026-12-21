#!/bin/sh
set -eu
cd "$(dirname "$0")"
root="$PWD"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$root/target"}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cargo build --locked --target wasm32-wasip2 -p acloud-projects-provider-canary -p acloud-projects-consumer-canary
cp "$CARGO_TARGET_DIR/wasm32-wasip2/debug/acloud_projects_provider_canary.wasm" "$work/provider.wasm"
cp "$CARGO_TARGET_DIR/wasm32-wasip2/debug/acloud-projects-consumer-canary.wasm" "$work/consumer.wasm"
cp Cargo.toml Cargo.lock "$work/"
for directory in provider consumer wit frozen-fixture; do cp -R "$directory" "$work/"; done
if [ -d native-consumer ]; then cp -R native-consumer wit-native "$work/"; fi
mkdir -p "$work/src"
touch "$work/src/main.rs"
sed 's/id: u32/id: u64/g' "$root/provider/src/lib.rs" > "$work/provider/src/lib.rs"
sed 's/id: u32/id: u64/g' "$root/wit/projects.wit" > "$work/wit/projects.wit"
CARGO_TARGET_DIR="$work/target" cargo build --manifest-path "$work/Cargo.toml" --locked --target wasm32-wasip2 -p acloud-projects-provider-canary
cp "$work/target/wasm32-wasip2/debug/acloud_projects_provider_canary.wasm" "$work/mismatched-provider.wasm"
cargo run --locked --bin check-types -- "$work/provider.wasm" "$work/consumer.wasm" "$work/mismatched-provider.wasm"
