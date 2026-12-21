#!/bin/sh
set -eu
source_dir="$(cd "$1" && pwd -P)"
revision=03be5f514e0cab99a5c59805eb07d12e5d0da5e1
test "$(git -C "$source_dir" rev-parse HEAD)" = "$revision"
cd "$(dirname "$0")"
tmp="$(mktemp wit/projects-read.wit.XXXXXX)"
trap 'rm -f "$tmp"' EXIT
git -C "$source_dir" show "$revision:plugins/projects/contracts/projects-read.wit" > "$tmp"
mv "$tmp" wit/projects-read.wit
