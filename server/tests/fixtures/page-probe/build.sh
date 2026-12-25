#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
main=$(dirname "$(cd "$root" && git rev-parse --path-format=absolute --git-common-dir)")
sdk=${ACLOUD_SDK:-$main/../sdk}
if [ ! -f "$sdk/crates/acloud/Cargo.toml" ]; then
    echo "no SDK at $sdk: clone https://github.com/a-cloud-dev/sdk there or set ACLOUD_SDK" >&2
    exit 1
fi
sdk=$(cd "$sdk" && pwd)
out=${CARGO_TARGET_DIR:-$root/target}/page-probe
ui=$(ls "$here"/../../../vendor/a-cloud-ui-*.tgz)
plugin="$out/plugin"
mkdir -p "$plugin" "$out/home"
cp -R "$here/src" "$here/page" "$here/migrations" "$here/assets" "$here/listing.toml" "$plugin/"
sed "s|{{sdk}}|$sdk/crates/acloud|" "$here/Cargo.toml.in" > "$plugin/Cargo.toml"
sed "s|{{ui}}|$ui|" "$here/package.json.in" > "$plugin/package.json"
CARGO_TARGET_DIR="$out/cli" cargo build --locked --manifest-path "$sdk/Cargo.toml" -p acloud-cli
cd "$plugin"
pnpm install --prefer-offline --ignore-workspace --no-frozen-lockfile
HOME="$out/home" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" \
    CARGO_TARGET_DIR="$out/wasm" "$out/cli/debug/acloud-plugin" package
