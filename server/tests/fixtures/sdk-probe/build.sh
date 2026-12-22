#!/bin/sh
set -eu
sdk=$(cd "$1" && pwd)
out=$2
here=$(cd "$(dirname "$0")" && pwd)
plugin="$out/sdk-probe"
mkdir -p "$plugin" "$out/home"
cp -R "$here/src" "$here/migrations" "$here/assets" "$here/listing.toml" "$here/plugin.toml" "$plugin/"
sed "s|{{sdk}}|$sdk/crates/acloud|" "$here/Cargo.toml.in" > "$plugin/Cargo.toml"
CARGO_TARGET_DIR="$out/cli" cargo build --locked --manifest-path "$sdk/Cargo.toml" -p acloud-cli
cd "$plugin"
HOME="$out/home" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" \
    CARGO_TARGET_DIR="$out/plugin" "$out/cli/debug/acloud" package
echo "ACLOUD_SDK_PACKAGE=$plugin/target/acloud/sdk-probe-0.1.0.acpkg"
