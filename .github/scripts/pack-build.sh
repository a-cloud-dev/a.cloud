#!/usr/bin/env bash
set -euo pipefail

archive=$1
cargo=${CARGO_HOME:-$HOME/.cargo}
registry=()
for part in registry/index registry/cache git/db; do
  if [ -d "$cargo/$part" ]; then registry+=("$part"); fi
done
tar --create --use-compress-program 'zstd -T0 -3' --file "$archive" \
  --exclude target/sdk --exclude target/release --exclude target/ci \
  --exclude target/page-probe/cli --exclude target/page-probe/wasm \
  --exclude target/page-probe/plugin/node_modules \
  target --directory "$cargo" "${registry[@]}"
ls -l --human-readable "$archive"
