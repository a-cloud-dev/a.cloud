#!/bin/sh
set -eu
sdk=$(cd "$1" && pwd)
out=$2
here=$(cd "$(dirname "$0")" && pwd)
ui=$(ls "$here"/../../../vendor/a-cloud-ui-*.tgz)
plugin="$out/page-probe"
mkdir -p "$plugin" "$out/home"
cp -R "$here/src" "$here/page" "$here/migrations" "$here/assets" "$here/listing.toml" "$plugin/"
sed "s|{{sdk}}|$sdk/crates/acloud|" "$here/Cargo.toml.in" > "$plugin/Cargo.toml"
sed "s|{{ui}}|$ui|" "$here/package.json.in" > "$plugin/package.json"
CARGO_TARGET_DIR="$out/cli" cargo build --locked --manifest-path "$sdk/Cargo.toml" -p acloud-cli
cd "$plugin"
pnpm install --prefer-offline --ignore-workspace
HOME="$out/home" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" \
    CARGO_TARGET_DIR="$out/plugin" "$out/cli/debug/acloud-plugin" package
echo "ACLOUD_PAGE_PACKAGE=$plugin/target/acloud/page-probe-0.1.0.acpkg"
