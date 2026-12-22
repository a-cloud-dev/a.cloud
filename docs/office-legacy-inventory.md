# Legacy docs and slides editors: what exists today

Purpose: the engine-based editors that replace `features/office/docs` and `features/office/slides` must be held to equal tests. Feature ids are from `docs/feature-map.toml`.

## Slides (`features/office/slides`, `crates/office/src/pptx`)

| Feature id | What the user can do | Tests |
| --- | --- | --- |
| office.slides-open-save | open, edit, save as PPTX, new ids mapped | `server/tests/office/slides.rs::an_edited_presentation_saves_reopens_and_maps_new_slide_ids`, `crates/office/tests/slides_editor.rs::an_edited_deck_with_a_new_two_column_slide_shapes_background_and_notes_saves_and_reopens` |
| office.slides-filmstrip | select, add, duplicate, delete, hide, reorder slides | `slides_editor.rs::reordering_duplicating_and_deleting_slides_survives_a_save` |
| office.slides-shapes, -text, -layout, -history, -present, -access | shapes and arrange, text formatting, layouts and background, undo and redo, present mode, phone read-only | `ops/ops.test.ts`, `edit/gestures.test.ts`, `edit/textRoundTrip.test.ts`, `crates/office/tests/slides.rs` |
| office.slides-tables | tables shown, new tables written | `slides_editor.rs::a_new_table_is_written_as_a_graphic_frame_and_reopens_with_its_cells` |
| office.slides-table-edit | table size picker, cell editing with Tab, add and delete rows and columns (tables without merged cells) | `crates/office/tests/slides_tables.rs::rows_and_columns_can_be_inserted_in_the_middle_and_deleted`, `ops/tableOps.test.ts` |
| office.slides-arrange | group resize and rotate, align, distribute, outline weight and dash, shadow, slide sorter | `edit/groupTransform.test.ts`, `ops/ops.test.ts::arrange ops`, `slides_tables.rs::a_shadow_is_written_read_back_and_removed` |
| office.slides-picture-fill | picture fills resolved and drawn | `slides_tables.rs::a_picture_fill_resolves_its_image_and_survives_a_save` |
| office.slides-move-media | shapes with images and links move between slides | `slides_editor.rs::a_picture_moves_to_another_slide_and_keeps_its_image_part` |
| office.slides-master-text, -links-fonts | master text styles, hyperlinks, font family | `slides_editor.rs::master_text_styles_and_layout_overrides_are_part_of_the_model` |
| office.slides-libreoffice | saved decks open in LibreOffice | `crates/office/tests/libreoffice_slides.rs` |

Also present, no own feature id: resizable speaker notes pane (height kept per browser), print one slide per page (`ui/print.css`, `ui/PrintDeck.tsx`).

Package-preserving property to keep: unknown parts and attributes survive a save (`roundtrip.rs`, `slides.rs`, `slides_more.rs`, corpus in `crates/office/tests/corpus/pptx`).

## Documents (`features/office/docs`, `crates/office/src/docx`)

The frontend half is removed. What Wiki and Projects use moved to `ui/RichText` with its tests; the tests named `docs/…` below went with the code they covered, unless they are listed there.

| Feature id | What the user can do | Tests |
| --- | --- | --- |
| office.docs-headers-footers | headers, footers, page numbers, different first page | `crates/office/tests/features.rs::headers_and_footers_can_be_created_with_page_numbers_edited_and_removed`, `docs/engine/extras.test.ts` |
| office.docs-comments | comments with replies, resolve, delete, edit | `crates/office/tests/comments.rs` (three tests), `docs/engine/extras.test.ts` |
| office.docs-find-replace | find and replace, match case, whole word | `docs/find/search.test.ts` |
| office.docs-structure | tables with size picker, merge, resize, header row, images with wrapping, page breaks, word count, outline | `docs/table/tableOps.test.ts`, `docs/image/imageOps.test.ts`, `features.rs` (image wrapping, page break), `docs/stats.test.ts`, `docs/schema/imageWrap.test.ts` |

Other unit tests: `docs/pageSetup.test.ts`, `docs/table/templates.test.ts`.

## Not built in either editor

Slides: line spacing and superscript UI, group editing, charts and SmartArt editing, transitions and animations (kept in the file, not editable), moving shapes with chart relationships, text in a table with merged cells for row and column changes, comments, master editing. Documents: table of contents field, footnotes and endnotes (placeholders), columns, tracked changes, spell-check language attribute, text boxes, several sections of headers.

## Open from this pass

Print: `ui/print.css` prints the deck but Chromium emits one trailing blank page; cause not found (a zero-height section after the shell at the page boundary is suspected).

## Crate evaluation (deckcraft, craft-libs)

`deckcraft-pptx` and `craft-pptx` read into a model and write a new package; unknown parts are skipped on import (`deckcraft-pptx` doc comment) and only charts keep their original parts. That breaks the package-preserving gate, so nothing was adopted for the PPTX writer.
