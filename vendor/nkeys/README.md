# Vendored nkeys

Upstream `nkeys` 0.6.0 (https://github.com/wasmcloud/nkeys), from the crates.io archive with SHA-256
`0b9437cfa5ef0a7d584c4d9df980aae9297fed0f41e33fe32ed22a2942f8c50c`, checked against the crates.io
index. Licence: Apache-2.0, see `LICENSE.txt`.

## Why

RUSTSEC-2026-0620 affects `curve25519-dalek` before 5. It reaches the server through
`wash-runtime` 2.14.0, `async-nats` 0.49.1, `nkeys` 0.4.5 and `ed25519-dalek` 2. `async-nats`
requires `nkeys ^0.4`, and its fix (nats.rs pull request 1713) is not released. The root
`[patch.crates-io]` entry replaces `nkeys` with this copy, which uses `ed25519-dalek` 3.

## Changes to upstream

- Version 0.6.0 is renamed to 0.4.6 so that it satisfies `^0.4`.
- Only the library is kept: `src/lib.rs`, `src/crc.rs`, `src/error.rs` and the licence.
- The `nk` binary, the `cli` feature and its dependencies are removed.
- The `xkeys` feature, `src/xkeys.rs` and the three lines in `src/lib.rs` that declare and export it
  are removed. `crypto_box` would bring back the affected `curve25519-dalek`.
- `Cargo.toml` is written by hand with the same dependency versions.

The Rust sources are otherwise unchanged, so `cargo xtask verify` exempts this directory from the
comment, size, lint silencing and dependency table checks.

## Removal

Delete this directory, the `[patch.crates-io]` entry, the workspace member and the exemption in
`xtask/src/repo.rs` once a released `async-nats` requires `nkeys >= 0.5`.
