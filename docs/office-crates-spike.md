# The ArtCraft engines as pinned dependencies

Decision (owner): adopt the engines of `storytold/wordcraft`, `gridcraft`, `deckcraft` and `pdfcraft` whole, on one revision of `storytold/craft-libs`. Cherry-picked crates (numfmt wrapper, offcrypto) were removed again. This page is the state of step 1: the pins, what blocked putting them into the root workspace, the proof that each engine builds natively and for wasm32, and how to update.

## Structure: a workspace of its own

The engines cannot join the root `Cargo.lock`. Tested by resolving the four engines on their own and comparing with our lock (720 packages, 393 identical, 327 new):

| Blocker | Where | Why it blocks | Smallest workaround |
| --- | --- | --- | --- |
| `rsa =0.10.0-rc.18` | `pdfcraft-sign` | our `jsonwebtoken` resolves `rsa 0.10.0`; both are the `0.10` range, so cargo cannot hold both | own lock (done) |
| `icu_* ~2.3` | `craft-i18n` | our lock has 2.4.0 | own lock |
| `unicode-segmentation =1.13.3`, `ratex-* =0.1.14` | `gridcraft-engine`, `gridcraft-math` | exact pins below our versions | own lock |
| `[patch.crates-io]` for `hayro`, `krilla`, `linesweeper`, `vello_common`, `vello_cpu`, `kurbo`, `lopdf` | all four repos need these patches; a dependency's own `[patch]` is ignored, so the consumer must repeat them | would replace the `hayro 0.10` that `crates/render` uses | own lock |
| craft-libs revision | the four repos pin four different revisions (823197fc, c7f3ca30, d525cf04, 9888a585); types differ per revision | one revision only compiles all four: **c7f3ca30** (deckcraft's). `78a6d780` (HEAD) breaks deckcraft (`CodecConfig::Cinepak`), `823197fc` breaks deckcraft-pptx (new chart fields). The others compile on c7f3ca30 | `[patch]` in the engine workspace |
| cargo refuses to patch a git URL with another revision of the same URL (`patches must point to different sources`) | unification | | patch value URL is spelt `https://www.github.com/storytold/craft-libs` (same repository, different cargo source id) |

So (b): `crates/engines` is a workspace of its own (excluded in the root `Cargo.toml`), with its own `Cargo.lock`, `[patch]` and `deny.toml`, like `crates/mail/fuzz` and `crates/pdf/worker`. The other 21 packages that differ only by lock version are harmless.

Native editor linked into `acloud-office`: that is what the table rules out, a root workspace member cannot depend on the engines. Smallest workaround: the native side is a separate-workspace binary, `acloud-editor` (the child that already runs sandboxed), built by `cargo build --manifest-path crates/editor/Cargo.toml`, found by `acloud_sandbox::child_program` and run with the same Landlock, limits, timeout and output cap as `acloud-office`. `acloud-office` (root workspace) spawns it; nothing links. Alternative if linking is a must: align the root lock to the engines (move `jsonwebtoken` to the rc, drop `hayro 0.10` from `crates/render` for the patched `hayro 0.7`, accept `icu 2.3`), which makes every root dependency follow upstream's pins; not recommended.

The core agent's `crates/editor` should take `[workspace.dependencies]` and `[patch]` from `crates/engines/Cargo.toml` (or become the same workspace; the four probe crates under `crates/engines/*` are then deleted).

## Pins

| Repo | Rev (version) | Crate |
| --- | --- | --- |
| wordcraft | `0d2bc699200f023be3fed56ebb86c69a76cd4d50` (0.21.0) | `wordcraft-engine`, with `-layout`, `-docx`, `-docbin`, `-formats`, `-render`, `-pdf`, `-fonts`, `-doc`, `-geom` beneath |
| gridcraft | `d7a994a35de978f65b665c9e8f7a1f7e03bbe370` (0.20.0) | `gridcraft-engine` (numfmt, formula, functions, calc, model, xlsx, chart, pdf beneath) |
| deckcraft | `92476e1c4eb05a5f6a1424f7d1fd01b460ee9114` (0.20.0) | `deckcraft-engine` (model, pptx, ppt, render, text, pdf, media beneath) |
| pdfcraft | `9744bd9cede1912687605f296463d94954346440` (0.23.1) | `pdfcraft-engine` (cos, edit, annot, forms, organize, redact, sign, ...) |
| craft-libs | `c7f3ca30aba60683533097983e3a3a18eace6348` | 60 crates, all through `[patch."https://github.com/storytold/craft-libs"]` |

No GUI crate is in the graph (`egui`, `eframe`, `winit`, `wgpu`, `craft-ui` do not appear). Not skippable: `pdfcraft-engine` has no cargo features at all and lists `pdfcraft-ocr` (ocrs, rten) and `pdfcraft-js` (boa) as plain dependencies, and `pdfcraft-engine` re-exports modules over both, so they ship in the pdf module. Dropping them means a change upstream (an `ocr`/`js` feature), not a fork; ask upstream for it if the 5.5 MB brotli matters. Features needed: none (defaults), on native and wasm.

Third-party code that runs at build: nine `build.rs` (`craft-i18n`, `craft-proof`, `deckcraft-fonts`, `gridcraft-pdf`, `pdfcraft-fonts`, `pdfcraft-print`, `wordcraft-fonts`, `winprint` twice). Read: they only read `CRAFT_FONTS_DIR`, `CRAFT_I18N_DIR` and similar variables, write into `OUT_DIR`, and run no command and open no network. Without `CRAFT_FONTS_DIR` no fonts are embedded: the editor must supply fonts (we have Liberation Sans in `crates/office/fonts`).

Licences: all MIT OR Apache-2.0. `cargo metadata` shows extra licences in the engine graph: `IJG` (`jpeg-encoder`), `NCSA` (`libfuzzer-sys`, a feature-gated dependency), and `OFL-1.1` with `Ubuntu-font-1.0` (`epaint_default_fonts`, pulled by a deckcraft crate). They are allowed in `crates/engines/deny.toml`. `cargo deny` is not installed here, so that file is unverified; run `cargo deny --manifest-path crates/engines/Cargo.toml check` in CI. `NOTICE` lists every pin.

## Proof: native and wasm32

`crates/engines/{word,grid,deck,pdf}` are one cdylib probe each: they open a file, run a command and touch the layout or save path, so the engine's main code is reachable. Build flags: `--release --target wasm32-unknown-unknown`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, no debuginfo, then `wasm-bindgen --target web --remove-name-section --remove-producers-section` (CLI `0.2.130`, same as the crate). No `wasm-opt` here; it typically takes another 10 to 20 percent off. All four also pass `cargo check` natively in the same lock (first run 4 min including the download, 1 min with warm caches; wasm builds on this shared machine: word 6m23, grid 3m09, deck 2m46, pdf 4m23 plus incremental).

| Engine | wasm raw | gzip -9 | brotli -11 |
| --- | --- | --- | --- |
| wordcraft | 31.8 MB | 10.2 MB | 6.7 MB |
| gridcraft | 11.3 MB | 3.7 MB | 2.6 MB |
| deckcraft | 15.6 MB | 4.8 MB | 3.4 MB |
| pdfcraft | 23.0 MB | 7.5 MB | 5.5 MB |

Probes are a lower bound of what the editor reaches, and an upper bound for what dead code elimination cannot drop (the engine crate exports a wide `pub` surface). The editor adapter should expose only the editing path; measure again then. Sizes are served once per kind and cached; `crates/engines` is the place to re-run them (`cargo build --release --target wasm32-unknown-unknown -p acloud-engine-<kind>`).

Security: engines parse untrusted bytes. On the server that happens only in the sandboxed child; in the browser the wasm sandbox applies. The CSP needs only `'wasm-unsafe-eval'`.

## Update procedure and pin policy

1. One `rev` per repository and one craft-libs `rev`, full commit hashes, never branches. Everything lives in `crates/engines/Cargo.toml`; `NOTICE` repeats the hashes.
2. To update: read the upstream log of the repository (`git log <old>..<new>`), change the `rev`, and the craft-libs `rev` in every `[patch]` line. If a repository now pins a different craft-libs rev, test candidates between the four pins and pick the newest that compiles for all (the table above shows how: compile errors name the drifting API).
3. `cargo update --manifest-path crates/engines/Cargo.toml -p <crate>` only for registry crates; git pins move by editing `rev`. Then `cargo check --workspace` and the four wasm builds.
4. Gate: `crates/engines` check and wasm builds, the editor adapter tests (open, edit, save, round trip with package preservation, two-client convergence), size report per kind, `cargo deny` for the engine workspace, `cargo xtask verify`, clippy, and the web checks.
5. Upstream moves fast and its craft-libs revisions drift between repositories; update one engine at a time, and all four when craft-libs must move. Keep the previous revs in the git history: a pin keeps building as long as the upstream repository exists; mirror the repositories before the dependency is critical.

## CI

`cargo xtask ci` runs these checks locally (`docs/ci.md`); GitHub Actions is switched off, the workflows are kept for reactivation. For `crates/engines` and `crates/editor` (each a workspace of its own) it runs fmt, clippy with `-D warnings` and the root's lints (`unsafe_code` is not forbidden there because wasm-bindgen output needs it), tests and `cargo deny --manifest-path <dir>/Cargo.toml check`; then the wasm size budget, the four browser modules and the web tests on them. `crates/engines/size-budget.toml` records raw, gzip and brotli per engine; the step builds the four modules, prints the sizes and fails when one grows more than 10 percent over the record (with binaryen the modules shrink, so the record is conservative). Add `--skip-wasm-size` to leave the budget out (reported as NOT COVERED), `--skip-engines` or `--only-engines` to split the run, and `cargo xtask wasm-size` to run the budget alone. A missing cargo-deny, wasm-bindgen or wasm-opt fails the step and prints the install command. Re-record the budget file in the commit that grows an engine on purpose.

## What the evaluation found earlier (for the record)

IronCalc lacks 23 of 515 known functions (the useful ones: `FORECAST.ETS*`, `AGGREGATE`, `SHEETS`); gridcraft's engine implements 21 of them and is en-US only for formulas and formats (German input and output belong in the adapter). Native `gridcraft-calc` loaded 100,000 cells in 160 ms and recalculated in 147 ms; IronCalc wasm needed 700 to 820 ms and 50 ms. The old TS number format code lacks conditions, fractions, elapsed time and most colours that `gridcraft-numfmt` has. `craft-libs` also has `craft-offcrypto` (password-encrypted OOXML), `craft-xls`, `craft-ods`, `craft-rtf`, `craft-doc-binary`, `craft-ppt-binary`; the engines bring them in.
