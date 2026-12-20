#!/bin/sh
set -eu
# Use a standalone target/lockfile so this optional engine is not in ordinary a.cloud builds.
source_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=${1:-"$source_dir/dist"}
mkdir -p "$out"
out=$(CDPATH= cd -- "$out" && pwd)
cd "$source_dir"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$source_dir/target"}
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-} -C link-arg=--max-memory=805306368"
fonts_rev=24784f1552471dad877558495d2f3acfc50430c5
if [ -z "${CRAFT_FONTS_DIR:-}" ] || [ "$(git -C "$CRAFT_FONTS_DIR" rev-parse HEAD 2>/dev/null)" != "$fonts_rev" ]; then
    echo "Set CRAFT_FONTS_DIR to the clean Storytold craft-fonts checkout at $fonts_rev" >&2
    exit 1
fi
if [ -n "$(git -C "$CRAFT_FONTS_DIR" status --porcelain --untracked-files=no)" ]; then
    echo "Refusing locally modified Craft Fonts" >&2
    exit 1
fi
export CRAFT_FONTS_REQUIRED=1
test "$(wasm-bindgen --version)" = "wasm-bindgen 0.2.129" || { echo "Install wasm-bindgen-cli 0.2.129" >&2; exit 1; }
cargo build --release --locked --target wasm32-unknown-unknown
wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir "$out" \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/acloud_design_engine.wasm"
cp design-worker.js "$out/design-worker.js"
# The Cargo checkout is content-pinned in Cargo.lock; ship the corresponding upstream terms.
cargo_home=${CARGO_HOME:-"$HOME/.cargo"}
figcraft=$(find "$cargo_home/git/checkouts" -type d -path '*/figcraft-*/8484515' -print | head -n 1)
if [ -z "$figcraft" ]; then
    echo "Missing pinned FigCraft checkout for attribution" >&2
    exit 1
fi
mkdir -p "$out/figcraft-licenses"
cp "$figcraft/LICENSE-APACHE" "$figcraft/LICENSE-MIT" "$figcraft/NOTICE" "$out/figcraft-licenses/"
fonts_licenses="$out/figcraft-licenses/fonts"
mkdir -p "$fonts_licenses"
cp "$CRAFT_FONTS_DIR/ATTRIBUTION.md" "$fonts_licenses/CRAFT-FONTS.md"
for family in "$CRAFT_FONTS_DIR"/fonts/*/; do
    set -- "$family"OFL* "$family"LICENSE* "$family"COPYING*
    for notice in "$@"; do
        if [ -f "$notice" ]; then
            subdir="$fonts_licenses/$(basename "$family")"
            mkdir -p "$subdir"
            cp "$notice" "$subdir/"
        fi
    done
done
cp ATTRIBUTION.md "$out/figcraft-licenses/ACLOUD.md"
