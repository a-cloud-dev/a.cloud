#!/bin/sh
# Local acceptance fixture only; no registry, publishing keys or production accounts.
set -eu
dist=$(realpath "${1:?expected the already-built native engine dist directory}")
package=$(realpath -m "${2:?expected a local test-only package output path}")
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$root"
test -s "$dist/design-worker.js"
test -s "$dist/acloud_design_engine.js"
test -s "$dist/acloud_design_engine_bg.wasm"
test -d "$dist/figcraft-licenses"
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT HUP INT TERM
# The CLI supplies the standard minimal plugin ABI. The browser assets below
# are the exact WASM and Worker from the same commit, not a mock editor.
cargo plugin init "$temp" --id design --name 'Design (CI only)' --zone public
cat > "$temp/plugin.toml" <<'MANIFEST'
id = "design"
name = "Design (CI only)"
version = "0.1.0"
description = "Disposable fixture for real native Design collaboration tests."
category = "editors"
runtime = "wasm"
entry = "plugin.wasm"
icon = "assets/icon.svg"

[network]
default_min_zone = "public"

[[contributes.editors]]
id = "design"
title = "Design"
extensions = [".figcraft"]
mime_types = ["application/vnd.figcraft+zip"]
mode = "engine"
entry = "assets/design-worker.js"
capabilities = ["view", "edit", "acloud-design-engine-v1", "acloud-design-engine-live-v1"]
MANIFEST
cp "$root/server/tests/fixtures/design/blank.figcraft" "$temp/assets/"
cp "$dist/design-worker.js" "$dist/acloud_design_engine.js" "$dist/acloud_design_engine_bg.wasm" "$temp/assets/"
cp -R "$dist/figcraft-licenses" "$temp/assets/"
# The Playwright spec signs the archive with a fresh in-memory key immediately
# before uploading it to its private test server.
cargo plugin build "$temp" --out "$package"
cargo plugin verify "$package"
