# Engines for office and PDF

Measured on 2026-12-23 and 2026-12-24.

Machine: Apple M4, 10 cores, 24 GB, macOS 26.2, rustc 1.99.0, wasm-bindgen 0.2.130, wasm-opt 133, Playwright 1.66.0 with its headless Chromium and WebKit. It was building and testing other things at the same time (load 12 to 31), so single numbers are upper bounds; the old and new PDF builds were compared alternating.

Every file measured was generated for this purpose. They are regular: one font, one layout, clean structure. Real documents from Word and Acrobat, with many fonts, tables, pictures, forms and damaged parts, have not been measured, and neither has Safari or a phone. The numbers decide between engines; they do not promise what a person's own file takes.

## Decisions

| App | Engine | Decision |
| --- | --- | --- |
| PDF | pdfcraft | Take it. One renderer for the first view and for editing: a view module of `pdfcraft-render` alone (1.7 MB) draws from the first page on, the full engine (5.9 MB) loads with the first edit. No server page images |
| Documents | wordcraft | Take it. Fast enough when built for speed, with no fork: 26 ms per key in 244 pages. Fonts move to the shared fonts; the plugin draws only the changed region |
| Sheets | gridcraft | Take it for model, calculation and XLSX. The grid is drawn by the plugin; the engine has no renderer for the web |
| Slides | deckcraft | Take it as it is. Media codecs are to be left out or loaded later |
| Reading DOCX, XLSX, PPTX on the server | `crates/office` | Stays for text extraction and previews. It saves DOCX only and lays nothing out, so it is no editor |

## Rules

- Engines live in the plugins repository as a shared kit, never in a.cloud. A plugin ships them as assets of its surface (32 MiB per asset, enough for all four).
- No ignored advisory. The one patch of the kit makes `pdfcraft-sign` an optional feature that is off, so that `rsa` is absent from what ships. See below.
- Fonts come from the shared fonts of the cloud (`surface.font`), not from the engine.
- Release builds of engine and raster crates use `opt-level = 3` and `-C target-feature=+simd128`; the rest may stay `z`.

## The patch for signing

| Question | Answer |
| --- | --- |
| Why | `pdfcraft-engine` depends on `pdfcraft-sign` and so on `rsa`, which has RUSTSEC-2023-0071, with no feature to leave it out |
| Source and version | `pdfcraft-engine` 0.23.1, `github.com/storytold/pdfcraft` at `9744bd9cede1912687605f296463d94954346440` |
| Change | `pdfcraft-sign` becomes `optional` in `crates/engine/Cargo.toml`; the code that names it is compiled only with the feature. 43 places in 10 files of `crates/engine`, and one in `crates/platform` to check |
| Proof that it worked | `cargo tree` of the built module shows no `rsa` |
| State | Not written yet. Kept as small as possible; offered upstream later by the owner |
| Open gap against Acrobat | No signing with a certificate and no checking of the signatures of others. A drawn signature is meant to stay; whether it does is checked when the patch is written |

`pdfcraft-render`, and with it the view module, does not contain `rsa`.

## Sources and licences

All engines are MIT OR Apache-2.0, from `github.com/storytold`. Their wrappers in the old office code are AGPL-3.0-or-later.

| Repository | Commit |
| --- | --- |
| wordcraft | `0d2bc699200f023be3fed56ebb86c69a76cd4d50` |
| gridcraft | `d7a994a35de978f65b665c9e8f7a1f7e03bbe370` |
| deckcraft | `92476e1c4eb05a5f6a1424f7d1fd01b460ee9114` |
| pdfcraft | `9744bd9cede1912687605f296463d94954346440` |
| craft-libs, patched over the engines' own | `c7f3ca30aba60683533097983e3a3a18eace6348` |
| winprint.rs, pdf only | `64e7afd4d1483512385012c340ecaaaf0f3beb7f` |

Dependencies are permissive, except `symphonia` (MPL-2.0) in slides. Embedded fonts are OFL. All build with `cargo --offline` from the cached sources.

## First measurement: size-optimised builds

`opt-level = "z"`, no SIMD. Headless Chromium and WebKit through Playwright, one thread, files from localhost. Small and large are generated files: DOCX 5 and 2200 paragraphs (244 pages), XLSX 20 x 5 and 20000 x 10, PPTX 3 and 200 slides, PDF 2 and 200 pages.

| Engine | wasm MB after wasm-opt / Brotli | Ready ms | Open small / large ms | Key to drawn ms, small / large | Memory MB |
| --- | --- | --- | --- | --- | --- |
| wordcraft | 28.5 / 7.1 | 86 to 192 | 172 / 1449 | 122 / 275 | 23 / 93 |
| gridcraft | 10.1 / 2.8 | 51 to 98 | 53 / 1245 | edit and recalculation under 1, not drawn | 3 / 69 |
| deckcraft | 13.9 / 3.6 | 64 to 115 | 27 / 86 | 47 / 45 | 7 / 14 |
| pdfcraft | 20.6 / 5.7 | 73 to 148 | 32 / 49 | 798 / 815 | 16 / 17 |
| `crates/office` | 1.15 / 0.37 | 16 to 69 | 20 / 84 (DOCX), 15 / 774 (XLSX) | no editing | 1 / 78 |

What makes them large: wordcraft embeds 16 font faces (1.4 MB of the 7.1 after Brotli), then serde and serde_json, SIMD dispatch, TIFF and image codecs. pdfcraft carries a JavaScript interpreter (boa, 1.6 MB of code) and 1.9 MB of codecs. No engine has features to leave formats out.

## PDF built for speed

Same files, `opt-level = 3` for engine and raster crates, `simd128`. Old and new build alternating in the same browser and minute, ten pages each, time from drawing to pixels on a canvas, load 13 to 20. Both builds give the same pixels.

| Page | Chromium old, median / slowest ms | Chromium new | WebKit old | WebKit new |
| --- | --- | --- | --- | --- |
| Text | 658 / 714 | 15 / 45 | 532 / 538 | 18 / 39 |
| Scan, 2480 x 3508 JPEG | 914 / 1108 | 89 / 161 | 779 / 846 | 100 / 185 |
| 20000 vector paths | 5485 / 5603 | 215 / 252 | 3838 / 4351 | 209 / 227 |

A CPU profile of a text page shows path filling, clipping and strips in `vello_common`; copying to the canvas takes under 1 ms. Size after Brotli: 5.70 before, 5.94 after. A key stroke (text added, parsed again, the changed region of 438 x 38 pixels drawn) takes 9 ms in the 200 page file, 11 in WebKit.

A page with very many paths takes 0.2 s: the plugin draws it in tiles or shows a small picture first.

### What a person waits for

200 page file, five runs each, median, load 17 to 30. The network is modelled in the test server as 20 Mbit/s and 40 ms per request.

| Time to the first visible page, ms | Full engine, 5.9 MB | View module, 1.7 MB |
| --- | --- | --- |
| Chromium, localhost, empty cache | 285 | 112 |
| Chromium, localhost, filled cache | 187 | 67 |
| Chromium, 20 Mbit/s, empty cache | 2765 | 904 |
| Chromium, 20 Mbit/s, filled cache | 220 | 107 |
| WebKit, localhost, empty cache | 250 | 106 |
| WebKit, 20 Mbit/s, empty cache | 2783 | 902 |

The headless WebKit of Playwright fetched again on reload, so it gives no number for a filled cache. In Chromium the slowest run with an empty cache is left out: it held the one-time compression in the test server.

Drawing all 200 pages one after another: 15 ms per page (slowest 47), WebAssembly memory 17 MB with the full engine and 12 MB with the view module, the same after page 1 and page 200.

The view module is `PageRenderer` of `pdfcraft-render` behind two functions, `open` and `page`. It is the renderer the full engine draws with, so there is one renderer and no change of look when editing starts.

## Documents built for speed

`opt-level = 3` for engine and raster crates, `simd128`, only the changed region of the page drawn (the changed paragraph, 794 x 95 pixels). Text typed at the start of the document, median of seven keys, load about 20.

| wordcraft | size-optimised | speed, Chromium | speed, WebKit |
| --- | --- | --- | --- |
| Size after Brotli, MB | 7.07 | 8.02 | |
| Key to drawn, 1 page, ms | 111 to 122 | 2 | 3 |
| Key to drawn, 244 pages, ms | 234 to 275 | 26 | 25 |
| of that: edit / layout / raster / copy | | 0.2 / 24 / 1 / under 0.1 | under 1 / 23 / 2 / under 1 |
| Whole page drawn, ms | 195 to 290 | 9 | 15 |
| Open, 244 pages, ms | 1167 to 1449 | 851 | 731 |

For the performance pass, not now: style resolution is what a key still costs (most of the 24 ms of layout). The CPU profile of a key in the large file: 53 % `wordcraft_doc` (copying paragraph properties and resolving styles, `ParaProps`, `StyleSheet::resolve_para_in`), 19 % `wordcraft_layout`, 7 % allocation, 2 % raster. Layout grows with the length of the document; at about 500 pages it would pass 50 ms, and the place to fix that is style resolution upstream. A whole page is path filling and strips in `vello_common`. `vello_cpu` starts every draw with new resources, so glyphs are not cached between draws; at these times that needs no change.

The renderer is called through `render_area` of `wordcraft-render`; which region changed is found by comparing the paragraph layouts before and after.

## How to repeat

Everything is rebuilt from the cached sources; nothing is downloaded.

1. A workspace with one `cdylib` crate per engine at the commits above, the craft-libs patches of the old office code, and for release `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`. For the speed numbers add `opt-level = 3` per package for `wordcraft-{engine,layout,render,doc,geom,fonts}`, `pdfcraft-{engine,render}`, `hayro`, `hayro-interpret`, `hayro-syntax`, `vello_cpu`, `vello_common`, `fearless_simd`, `kurbo`, `peniko`, `skrifa`, `read-fonts`, `harfrust`, `miniz_oxide`, `zune-jpeg`, `craft-text`.
2. `RUSTFLAGS="-C target-feature=+simd128" cargo build --offline --release --target wasm32-unknown-unknown` (through the build queue).
3. `wasm-bindgen --target web --remove-name-section --remove-producers-section`, then `wasm-opt -Os` with the bulk-memory, mutable-globals, nontrapping-float-to-int, sign-ext, reference-types, multivalue and simd features. Sizes are Brotli quality 11. For a profile keep the names (`--keep-debug`, `wasm-opt -g`).
4. The wrappers are a few functions each:

| Module | Functions |
| --- | --- |
| word | `open(name, bytes)`; `frame()`: `render_page` at 96 / 72; `key()`: `text.insert`; `dirty()`: lays out and returns the rectangle of the paragraphs that moved or changed; `region(x, y, w, h)`: `render_area` |
| pdf | `open`; `page(n)` and `region`: `PageRenderer`, kept while the bytes are the same, `RenderRequest` with a `Tile` for a region; `key()`: `Edit::AddText` on page 1 |
| view | `open(bytes)` and `page(n)` on `PageRenderer` alone |

5. A static server on localhost sends the module (Brotli, `immutable`) and the files. The model of a slow line waits `40 ms + bytes / 20 Mbit/s` before each answer.
6. The page draws with `putImageData` and reads one pixel back, so the time includes the copy. Keys: median of 7. Pages: median and slowest of 10, old and new build alternating. First page: 5 new browser contexts, reload once for an empty cache and again for a filled one. Memory: `memory.buffer.byteLength` after pages 1, 50, 100 and 200.

Files: DOCX with 5 and 2200 paragraphs of 40 words; PDF with 2 and 200 pages of 48 text lines in Helvetica, ten one-page variants, one page with a 2480 x 3508 JPEG of generated text with noise, one page with 20000 random curves.
