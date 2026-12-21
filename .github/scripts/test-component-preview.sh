#!/usr/bin/env bash
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
: "${DATABASE_URL:?Run a disposable PostgreSQL instance and set DATABASE_URL}"

guest=experiments/embedded-runtime
test -z "$(git status --porcelain --untracked-files=all -- "$guest")"
printf 'Harness commit: %s\n' "$(git rev-parse HEAD)"
expect_object() {
  local path=$1 expected=$2 actual
  actual="$(git rev-parse "HEAD:$path")"
  printf '%s: %s\n' "$path" "$actual"
  if [[ "$actual" != "$expected" ]]; then
    printf 'Pinned synthetic guest source changed (expected %s)\n' "$expected" >&2
    return 1
  fi
}
expect_object "$guest/frozen-fixture" b8f21b47322c2b3a8666cb6b1a49d2758f6fac20
expect_object "$guest/Cargo.toml" a7a87ec490a2759390b6c8236a940f556b39d490
expect_object "$guest/Cargo.lock" 1aff2498ea29be008208c73cfbc889287108da10

target=${CARGO_TARGET_DIR:-"$PWD/target"}
export CARGO_TARGET_DIR="$(realpath -m "$target")"
cargo build --locked --manifest-path "$guest/Cargo.toml" --target wasm32-wasip2 \
  -p vendor-catalog-provider-canary -p vendor-catalog-consumer-canary

guest_bin="$CARGO_TARGET_DIR/wasm32-wasip2/debug"
export VENDOR_PROVIDER="$guest_bin/vendor_catalog_provider_canary.wasm"
export VENDOR_CONSUMER="$guest_bin/vendor-catalog-consumer-canary.wasm"
sha256sum "$VENDOR_PROVIDER" "$VENDOR_CONSUMER"
if cmp -s "$VENDOR_PROVIDER" "$VENDOR_CONSUMER"; then
  printf 'Provider and consumer guest fixtures are identical\n' >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
test_route() {
  local target=$1 required_test=$2
  cargo test --locked -p acloud --features component-runtime --test "$target" \
    -- --include-ignored | tee "$work/$target.log"
  grep -Fx "test $required_test ... ok" "$work/$target.log"
}
test_route component_registry_install authenticated_registry_stages_two_independent_components_without_grants
test_route component_vertical signed_install_link_and_invoke_obey_current_binding
