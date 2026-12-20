#!/bin/sh
set -eu
source_dir=${1:?pass the path to the pinned FigCraft checkout}
target=${2:?pass a trusted output binary path}
revision=8484515ecdaaeb1da86e4a452cad52b4d9bd5857
[ "$(git -C "$source_dir" rev-parse HEAD)" = "$revision" ] || exit 1
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
target=$(realpath -m "$target")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
git clone --quiet --shared "$source_dir" "$tmp/source"
git -C "$tmp/source" checkout --quiet --detach "$revision"
cd "$tmp/source"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$tmp/target"}"
cargo build --locked --release -p figcraft-collab -p figcraft-format --lib \
    --message-format=json-render-diagnostics > "$tmp/build.jsonl"
python3 - "$tmp/build.jsonl" "$here/native-worker.rs" "$tmp/acloud-figcraft-authority" <<'PY'
import json
from pathlib import Path
import subprocess
import sys

names = ("figcraft_collab", "figcraft_format", "serde", "serde_json")
candidates = {name: [] for name in names}
for line in Path(sys.argv[1]).read_text().splitlines():
    event = json.loads(line)
    name = event.get("target", {}).get("name")
    if event.get("reason") != "compiler-artifact" or name not in candidates:
        continue
    for filename in event["filenames"]:
        if filename.endswith(".rlib") and (
            name != "serde" or "derive" in event["features"]
        ):
            candidates[name].append(filename)
externs = {}
for name, files in candidates.items():
    exact = list(set(files))
    if len(exact) != 1:
        raise SystemExit(f"expected exactly one pinned native {name} library, got {exact}")
    externs[name] = exact[0]
paths = {str(Path(filename).parent) for filename in externs.values()}
subprocess.run(
    ["rustc", "--edition=2024", "-C", "opt-level=1", "-C", "strip=debuginfo"]
    + [arg for path in sorted(paths) for arg in ("-L", f"dependency={path}")]
    + [arg for name, path in externs.items() for arg in ("--extern", f"{name}={path}")]
    + ["-o", sys.argv[3], sys.argv[2]],
    check=True,
)
PY
install -m 0755 "$tmp/acloud-figcraft-authority" "$target"
