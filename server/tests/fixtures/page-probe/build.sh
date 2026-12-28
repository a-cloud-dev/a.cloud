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
installed="$root/server/node_modules/@a-cloud/ui"
if [ ! -f "$installed/package.json" ]; then
    echo "the page tools are not installed: run pnpm install --frozen-lockfile in $root/server" >&2
    exit 1
fi
ui=$(cd "$installed" && pwd -P)
plugin="$out/plugin"
rm -rf "${plugin:?}/node_modules" "${plugin:?}/surface"
mkdir -p "$plugin/node_modules/@a-cloud" "$out/home"
cp -R "$here/src" "$here/page" "$here/migrations" "$here/assets" "$here/surface" "$here/listing.toml" "$here/plugin.toml" "$plugin/"
sed "s|{{sdk}}|$sdk/crates/acloud|" "$here/Cargo.toml.in" > "$plugin/Cargo.toml"
cp "$here/package.json" "$plugin/"
cp -R "$ui" "$plugin/node_modules/@a-cloud/ui"
for needed in "$ui"/../../* "$root/server/node_modules/typescript"; do
    name=$(basename "$needed")
    if [ "$name" != "@a-cloud" ]; then ln -s "$(cd "$needed" && pwd -P)" "$plugin/node_modules/$name"; fi
done
CARGO_TARGET_DIR="$out/cli" cargo build --locked --manifest-path "$sdk/Cargo.toml" -p acloud-cli
cd "$plugin"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
HOME="$out/home" CARGO_TARGET_DIR="$out/wasm" "$out/cli/debug/acloud-plugin" package
