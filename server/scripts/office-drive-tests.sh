#!/usr/bin/env bash
set -euo pipefail

if [[ ${E2E_REAL:-} != 1 || -v E2E_BASE_URL || ${E2E_REUSE:-} == 1 ]]; then
  echo "Use a fresh real local Drive instance for Office acceptance." >&2
  exit 1
fi

shopt -s nullglob
specs=(
  resources/e2e/editor.spec.ts
  resources/e2e/editor-deck-real.spec.ts
  resources/e2e/editor-sheet-real.spec.ts
  resources/e2e/drive-journeys.spec.ts
  resources/e2e/editor-{word,document,sheet,deck}-*-drive.spec.ts
)

for spec in "${specs[@]}"; do
  test -s "$spec"
done
exec pnpm exec playwright test --project=chromium "${specs[@]}"
