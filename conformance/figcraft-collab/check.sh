#!/bin/sh
set -eu
source_dir=${1:?pass the path to the pinned FigCraft checkout}
revision=8484515ecdaaeb1da86e4a452cad52b4d9bd5857
[ "$(git -C "$source_dir" rev-parse HEAD)" = "$revision" ] || {
    printf '%s\n' 'FigCraft checkout does not match the reviewed pin' >&2
    exit 1
}
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$here/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
git clone --quiet --shared "$source_dir" "$tmp/source"
git -C "$tmp/source" checkout --quiet --detach "$revision"
mkdir -p "$tmp/source/crates/collab/tests"
cp "$here/authority.rs" "$tmp/source/crates/collab/tests/acloud_authority.rs"
mkdir -p "$tmp/source/crates/collab/tests/acloud_support"
cp "$here/durable.rs" "$tmp/source/crates/collab/tests/acloud_support/durable.rs"
export ACLOUD_FIGCRAFT_GATE="$repo/crates/core/src/editing/design_gate.rs"
cd "$tmp/source"
cargo test --locked -p figcraft-collab --test acloud_authority
