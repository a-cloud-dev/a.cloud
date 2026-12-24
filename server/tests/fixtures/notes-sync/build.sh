#!/bin/sh
set -eu
sdk=$(cd "$1" && pwd)
out=$2
here=$(cd "$(dirname "$0")" && pwd)
plugin="$out/notes-sync"
mkdir -p "$plugin" "$out/home"
cp -R "$here/src" "$here/migrations" "$here/assets" "$here/listing.toml" "$here/plugin.toml" "$plugin/"
sed "s|{{sdk}}|$sdk/crates/acloud|" "$here/Cargo.toml.in" > "$plugin/Cargo.toml"
CARGO_TARGET_DIR="$out/cli" cargo build --locked --manifest-path "$sdk/Cargo.toml" -p acloud-cli
cd "$plugin"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
HOME="$out/home" CARGO_TARGET_DIR="$out/plugin" "$out/cli/debug/acloud-plugin" package
echo "ACLOUD_SERVE_PACKAGE=$plugin/target/acloud/notes-sync-0.1.0.acpkg"
