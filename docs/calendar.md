# Calendar and contacts: iCalendar and vCard handling

a.cloud keeps its own lossless iCalendar and vCard tree editor in the crate `crates/ical` (`node.rs`, `line.rs`, `card.rs`), on purpose. The server has no calendar or contacts page: clients sync over CalDAV and CardDAV. `calcard` 0.3 is used for what it does better: time zones, occurrence expansion and time ranges, vCard extraction for search and the DAV index. Audited against calcard 0.3.14; do not retry the swap without changing the product rules below.

## The crate `crates/ical`

`acloud-ical` reads and writes the text and nothing else: no database, no HTTP, no clock, none of our other crates. It builds for `wasm32-wasip2` so that plugins can use it. Everything that needs time zones, expansion or the current time stays in `crates/core/src/calendar` (`range.rs`, `freebusy.rs`, `schedule`) and `crates/core/src/collections`.

## Why the tree in `node.rs` stays

- Every property keeps its original folded source and is re-emitted unless edited, so DAV GET and PUT return the stored text byte for byte. calcard rewrites lines: it reorders RRULE parts and escapes commas in `X-APPLE-STRUCTURED-LOCATION`.
- Unknown properties keep their value text. calcard splits unknown values at `;`.
- Limits run on the raw text before any parsing: nesting depth `MAX_DEPTH` 6, `MAX_LINES` 20,000 lines (`MAX_FEED_LINES` 400,000 for feeds), one root component, matching END. calcard has none of them.
- The editing API (`replace`, `remove`, `map_props`, `retain_props`) leaves untouched lines intact. calcard's builder cannot.

## Why `card.rs` stays

Contact edits run on the same tree so unknown properties and original lines survive. Custom fields (`X-ACLOUD-FIELD`), `X-ABLABEL` item-group labels, the `_$!<…>!$_` wrappers and starred-as-favorite are our mapping. calcard rewrites values on write: PHOTO becomes `data:image/png;base64\,…`, semicolons in the Android custom field are escaped, BDAY becomes `--04-12`, `CHARSET` handling changes.

## Tests that pin this

- `crates/ical/tests/calendar_differential.rs`: `ours_round_trips_every_fixture_byte_for_byte`, `calcard_splits_unknown_values_at_semicolons_and_ours_keeps_the_text`
- `crates/ical/tests/card_differential.rs`: `calcard_round_trips_keep_unknown_properties_but_change_values`
- `crates/ical/tests/hostile.rs`: exact limits, deep nesting, broken encoding, an endless recurrence, damaged files

## Limits calcard does not provide

Search text cap of 2048, `MAX_FEED_EVENTS`, `MAX_RANGE_SECONDS` and the occurrence caps in `range.rs` and `freebusy.rs`.
