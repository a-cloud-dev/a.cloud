#!/usr/bin/env bash
set -euo pipefail

archive=$1
cargo=${CARGO_HOME:-$HOME/.cargo}
find . -path ./.git -prune -o -exec touch --no-dereference --date=@1 {} +
mkdir -p "$cargo"
tar --extract --use-compress-program zstd --file "$archive" --directory "$cargo" --exclude target
tar --extract --use-compress-program zstd --file "$archive" target
rm "$archive"
