# Usability findings, independent review of 2026-12-16

Working list. Whoever fixes a point marks it done with the proof; the critic repeats the tasks afterwards.

## Status Docs (office agent)

Proof is in `artifacts/design/office/stage2b-*.png`, the tests of the document editor of that time (73 pass; the part Wiki and Projects still use is in `server/resources/js/ui/RichText`), and the checks in the harness and in the real product (native binary, own database, Projektbrief.docx).

| Finding | Status | Proof |
|---|---|---|
| F05 dark mode | done | page and document colours are fixed light (`docs.module.css`, `DocsPage`), `stage2b-dunkelmodus.png` |
| F01 table | done except borders | floating bar (cell colour, vertical align, merge, split, header row, styles, delete), handles with plus buttons, column and row resize by drag, reorder by drag, tinted selected cells, right-click menu: `stage2b-tabelle-bearbeiten-rechtsklick.png`, `table/tableOps.test.ts`. Borders: the contract has no cell borders, so none are offered |
| F02 table entries | done | distinct icons for row/column insert and delete, GridPicker plus style pictures in Einfügen > Tabelle: `stage2b-tabelle-einfuegen.png`. No live preview on hover yet |
| F03 dropdowns | done for styles, fonts, lists, page size | `stage2b-stilmenue.png`, `stage2b-schriften.png` (31 families, grouped, search, loaded on demand), `stage2b-listenformate.png`. Alignment and zoom are still plain menus |
| F04 change all headings | done | style menu has "anwenden" and "an Auswahl anpassen" per style, "als Standard-Textformat speichern", "Alle Formate zurücksetzen"; styles are one stylesheet, so all paragraphs follow at once |
| F07 images | done except wrapping | inserted after the paragraph, frame with 8 handles (corners keep the ratio), bar with alignment, alt text, delete; undo restores the size: `stage2b-bild-rahmen-griffe.png`, `image/imageOps.test.ts`. Wrapping is not in the contract |
| F06 dead controls and file menu | partly | Share and star are hidden unless the page connects them; Datei has Neu, Kopie erstellen, Jetzt speichern, Herunterladen, Seite einrichten. Kopie and Herunterladen work as soon as `OfficePage` passes `actions.download` (=/files/{id}/content?download=1) and a parent id. Print, rename (needs parentId), history, move not done |
| F08 | partly | Seite einrichten (size, orientation, margins, picture): `stage2b-seiteneinrichtung.png`. Header, footer, page number, footnote, special characters, date not done |
| F09 lists | done except start value | gallery of 6 bullet and 6 number formats, "Nummerierung neu bei 1 beginnen"; start values need `start` in the list contract |
| F10 colour | partly | kit ColorPicker with document colours and own hex; recently used not done |
| F24 parents without icon | done | every Format parent has an icon |
| F25 find | not checked after the move to the kit |
| F26 right-click | done | cut, copy, link and table entries |
| F27 | not checked |
| F28 phone | not done |
| F29 | line spacing is in the toolbar; comment, print, spelling and paint format are hidden until they work |

Real product check: opens, edits and saves a Word file; found that the writer dropped leading spaces of runs (fixed by the framework change at 15:34).

## Findings, worst first

Severity: A blocks a daily task or looks broken, B is clumsy or unclear, C is polish.

**A. Blocks work or looks broken**

1. **F01 Table is inert (A, Docs).**
   - After Einfügen > Tabelle there is no table toolbar, no right-click menu and no row or column handles. Dragging across cells shows no selection. There is no column resize, cell colour, border, alignment, header row or style.
   - The only tools are nine text entries in Format > Tabelle, and only while the cursor is in a cell. The insert dialog is a modal 8x8 grid with no cancel button.
   - Google has a right-click menu, a toolbar with fill, border and alignment, drag handles, and a size grid in the Einfügen submenu. Word has the Tabellenentwurf and Layout tabs.
   - Proposal: a floating `FloatingBar` on the table (fill colour, border dropdown, 3x3 alignment grid, merge/split, row/column menu, header toggle). Add a right-click menu, tinted selected cells, resize handles and a hover grid in Einfügen.
   - Place: `features/office/docs/table/`, `commands/tables.ts`, `dialogs/TableDialog.tsx`, `shell/Toolbar.tsx`.
2. **F02 Table entries say nothing (A, Docs + ui).**
   - No table styles exist. The four "insert row/column" entries have near-identical icons, and "Zeile löschen" and "Spalte löschen" share one trash icon.
   - Proposal: a gallery of 6 to 8 style thumbnails (`GridPicker` with a preview slot). Row and column icons should show the target in a grid, and delete icons the grid with it crossed out. Text becomes the tooltip.
3. **F03 Every dropdown is a text list (A, ui + Docs).**
   - Paragraph styles all render in the same UI font, and the toolbar field truncates to "Normaler T…".
   - Alignment is four words with no icons, while the trigger shows an icon (Google uses four icons in a row).
   - Line spacing has no check mark, no custom value and no paragraph spacing, and is only in the Format menu.
   - The font list has five fonts in plain text. Zoom is a plain list.
   - Proposal: `SegmentedIcons` for alignment. A kit `Select` with a preview slot for styles and fonts, a check on the current entry, width by content, and the full value in the trigger.
   - Place: `docs/toolbar.ts`, `shell/ToolItems.tsx`, `ui/kit/Select.tsx`.
4. **F04 No way to change all headings (A, Docs).**
   - Google has "Überschrift 2 an Auswahl anpassen". Word has right-click on the style > Ändern. Here the style menu is flat.
   - Proposal: a submenu per style with "An Auswahl anpassen" and "Zurücksetzen". Mark paragraphs that differ from their style.
   - Place: `docs/commands/styles.ts`, `docs/toolbar.ts`.
5. **F05 Dark mode makes document text invisible (A, Docs).**
   - The page goes dark but the text stays `#1f1f1f`, so only the table border shows (`dk-docs.png`).
   - Cause: `docs/docs.module.css` line 9, plus other hard-coded greys and blues.
   - Fix: keep the page white as Google does, or map "automatic" to `currentColor`. Use theme tokens.
6. **F06 Dead controls and missing everyday commands (A, Docs).**
   - In the preview, Teilen, its split arrow, Versionsverlauf, Verschieben, the star and a click on the title give no reaction at all.
   - Datei has only Jetzt speichern, Teilen, Verschieben, Versionsverlauf. Missing: Herunterladen, Drucken, Umbenennen, Kopie, Neu, Seiteneinrichtung and Papierkorb.
   - Print, spelling and paint-format buttons are pruned. Strg+P prints the page chrome.
7. **F07 Images have no selection or tools (A, Docs).**
   - A 400x300 image dropped inside a word and split the line.
   - Clicking it shows no frame, no handles and no toolbar, so there is no resize, wrap, alt text or delete.
   - Proposal: an 8-handle frame with locked ratio and a floating bar (inline, wrap left/right, break text, replace, alt text, delete). Insert after the paragraph, not inside a word.
   - Place: `docs/schema/nodes.ts`, `dialogs/ImageDialog.tsx`.
8. **F08 No header/footer, page numbers, margins, page size, footnote or special characters (A, Docs).** Einfügen has only Bild, Tabelle, Link and Seitenumbruch. Google has them under Einfügen and Datei > Seiteneinrichtung; Word under Einfügen and Layout.
9. **F09 Lists have one bullet and one number type (B, Docs).** No dropdown arrow on the toolbar buttons, no marks (●, ○, ■, –, a., i.), no "Nummerierung neu beginnen". Proposal: a 3x3 preview grid, as in Google. Place: `docs/commands/lists.ts`.
10. **F10 Colour picker has no custom colour (B, ui).** No hex or "+", no recently used row and no swatch tooltips. The "Zurücksetzen" chip is the only text. Move `office/shell/ColorMenu.tsx` to `ui/kit/ColorPicker.tsx` for all apps.

**B. Other apps and details**

11. **F11 Share dialog (A, ui + Files).**
    - Both selects are native browser `<select>` (`ui/Fields.tsx` line 67), with grey system popups and no descriptions.
    - The role select appears before anyone is added.
    - "Link läuft ab am" is a raw date field with the English placeholder `dd.mm.yyyy` in a German UI.
    - The dialog opens empty and jumps about 55 px once content loads.
    - "Link kopieren" appears only after choosing "Jeder mit dem Link". Google always shows it at the bottom left.
    - Place: `features/share/LinkAccess.tsx`, `AddPeople.tsx`.
12. **F12 Calendar has no reminder (A, Calendar).** Nothing named Erinnerung, Benachrichtigung or Alarm exists in `features/calendar` or `i18n`. There is also no per-event colour and no conferencing link. Check `crates/api` first (VALARM).
13. **F13 Calendar editor is a nine-field form (B, Calendar).**
    - The full editor stacks nine outlined fields, where Google uses icon rows.
    - The repeat list is dialog-wide with seven generic entries, and "Wöchentlich" does not say on which day.
    - Date and time use native browser inputs (`EditorDialog.tsx` lines 49–54). The "Ganztägig" switch touches its label.
    - "Anzeigen als" and "Art" are jargon in the main form.
14. **F14 Admin protocol shows IDs (A, Admin).**
    - "Element freigegeben — Objekt: 3". Store and show the file name and write a sentence ("anna hat ‚Notiz.txt‘ freigegeben").
    - The Aktion filter has about 40 flat entries, so group them.
    - Place: `features/audit/AuditView.tsx`, `crates/core`.
15. **F15 Files multi-select (B, Files).** With two or more files selected, Herunterladen and Freigeben vanish silently. Google offers a zip download. Place: `files/SelectionBar.tsx`.
16. **F16 Files "Neu" has no Dokument, Tabelle or Präsentation (B, Files).** My binary may predate the office feature, so check this. Place: `files/NewMenu.tsx`.
17. **F17 Files inconsistencies (B, Files).** The sidebar shows "0 B belegt" until reload after uploads. The details panel shows "Erstellt 11:43" later than "Geändert 11:42".
18. **F18 Move dialog (B, Files).** It is a one-level list with no breadcrumb or "Neuer Ordner". The primary button is disabled and stacked above "Abbrechen". Place: `files/TransferDialog.tsx`, `ui/FilePicker.tsx`.
19. **F19 Wording (C).** "Als markiert hinzufügen" should be "Zu Markiert hinzufügen" (`i18n/de/files.ts` line 18). "Wiederholt sich" should be "Jede Woche am Mittwoch" (`i18n/de/calendar.ts` line 37).
20. **F20 Dialog fields (B, ui).** The floating label of the first field is clipped in "Neuer Ordner" and "Benutzer hinzufügen". In "Benutzer hinzufügen" the fields touch with zero gap. Place: `ui/Dialog.tsx`, `admin/UserDialogs.tsx`.
21. **F21 Admin users (B, Admin).**
    - Quota is free text in GB.
    - The name shows twice in the table.
    - There is a Status column but no "Sperren" in the row menu.
    - The dashboard has two cards while the side navigation has six places, and a "Version" tile.
22. **F22 Account (B).**
    - Jargon: "Richtlinie: optional", "Agenten", "Verbundene Apps", "Authenticator-App".
    - A passkey needs a name typed before its button works.
    - Password fields have no show/hide eye.
    - There is no phone-connection wizard with QR code.
23. **F23 Login (C).** "Angemeldet bleiben" is pre-ticked. The error message itself is clear.
24. **F24 Format menu parents have no icon (C, Docs).** Text, Absatzformate, Ausrichten, Zeilenabstand, Aufzählung and Tabelle have none, while their children do. `sub()` in `docs/menus.ts` takes no icon.
25. **F25 Find (B, Docs).** The replace chevron has no label or tooltip, and the count reads "10 von 18" before any selection. Place: `docs/FindBar.tsx`.
26. **F26 Right-click in the document (B, Docs).** It shows the browser's own menu. Google and Word offer cut/copy/paste, link and comment.
27. **F27 Tooltips (C).** The Versionsverlauf tooltip overlaps the Bearbeiten button.
28. **F28 Docs on a phone (C).** At 390 px the menu row is cut at "Ein", so Einfügen, Format and Tools are unreachable, and the page shrinks to 5 px text.
29. **F29 Toolbar parity (C).** Line spacing, comment, print, spelling and paint-format are absent, so line spacing takes 3 clicks (Google needs 2).

**Components**

- **Selects:** there are three different looks (native, MUI popover, custom). Use one kit `Select` with no native selects anywhere.
- **Popovers:** the Calendar event card covers its own event.
- **Focus:** the Files row focus ring is too heavy, and the Calendar scope dialog has a ring on its container.
- **Contrast:** hour labels and helper texts are small and light grey.
- **Empty states:** Groups and team folders have no button inside the empty state.
- **Phone:** the Files sort chip has an overlapping glyph.
- **Dark mode:** Files, Calendar, Admin and Account are fine. Only Docs is broken (F05).

**Already good (skip):** the Files list, context menu, details panel and trash undo. In Calendar, the scope dialog for repeating events, and natural-language entry ("Wöchentliches Meeting jeden Mittwoch 14 Uhr" created a weekly event). Also the Account popover and the empty states in Files.


## Tasks (steps compared with Google or Word)

Status: OK means done in about the same steps as Google. Friction means it works but needed reading or extra steps. Missing means it cannot be done. Not run means I only saw the entry point.

| # | Task | Steps here | Google or Word | Status and notes |
|---|---|---|---|---|
| **Docs** | | | | |
| 1 | Heading | Style dropdown, pick "Überschrift 1" | Same, but styles shown in their own look | Friction (F03) |
| 2 | Change look of all headings | No way | Right-click style > Ändern / "an Auswahl anpassen" | Missing (F04) |
| 3 | Table 3x4 | Einfügen > Tabelle > modal grid > click | Einfügen > Tabelle > hover grid | Friction (modal, no cancel) |
| 4 | Colour header row | Nothing | Select row, fill colour in toolbar | Missing (F01) |
| 5 | Add column | Format > Tabelle > Spalte rechts einfügen (4 identical icons) | Right-click > Spalte einfügen | Friction (F02) |
| 6 | Move column | No way | Drag, or cut and paste | Missing |
| 7 | Delete column | Format > Tabelle > Spalte löschen | Right-click > Spalte löschen | Friction |
| 8 | Resize column | No handle | Drag border | Missing (F01) |
| 9 | Merge cells | Selection not visible, then Format > Tabelle | Right-click > Zellen verbinden | Friction, selection invisible |
| 10 | Table style | No styles | Tabellenentwurf (Word) / properties (Google) | Missing (F02) |
| 11 | Borders | None | Toolbar border icons | Missing |
| 12 | Cell alignment | None | Toolbar/Layout | Missing |
| 13 | Lists and marks | Toggle button works, one mark only | Dropdown with marks | Friction (F09) |
| 14 | Checklist | Toolbar button | Same | OK |
| 15 | Line spacing | Format > Zeilen- und Absatzabstand > Doppelt (3 clicks), no custom | Toolbar button, 2 clicks | Friction (F29) |
| 16 | Alignment | Dropdown with words | Icons | Friction (F03) |
| 17 | Image insert | Toolbar > file chooser, lands mid-word | Same, after paragraph | Friction (F07) |
| 18 | Image resize | No handles | Handles | Missing (F07) |
| 19 | Image beside text | None | Wrap icons | Missing (F07) |
| 20 | Link | Toolbar or Strg+K, dialog with Link/Adresse | Same | OK (dialog label "Link" and "Link-Adresse" duplicate) |
| 21 | Page break | Strg+Enter / Einfügen | Same | OK |
| 22 | Header and footer | None | Einfügen | Missing (F08) |
| 23 | Page margins | None | Seiteneinrichtung | Missing (F08) |
| 24 | Find and replace | Strg+F, chevron to reveal replace | Same | Friction (F25) |
| 25 | Paste from Word | Pasting bold text, lists and tables worked in a synthetic paste | Same | OK, colour not verified |
| 26 | Undo | Button or Strg+Z | Same | OK |
| 27 | Print | None; Strg+P prints the page chrome | Datei > Drucken | Missing (F06) |
| 28 | Rename document | Click on title does nothing | Click on title | Missing or preview limit |
| 29 | Share | Button does nothing in preview | Dialog | Preview limit, unknown |
| **Files** | | | | |
| 30 | Upload | Neu > Datei hochladen, panel shows progress | Same | OK |
| 31 | New folder | Neu > Neuer Ordner, dialog, Enter | Same | OK (clipped label F20) |
| 32 | Rename | F2 or right-click > Umbenennen | Same | OK |
| 33 | Move | Toolbar > dialog, one level | Breadcrumb in dialog | Friction (F18) |
| 34 | Copy | Context menu > Kopie erstellen | Same | OK, not run to the end |
| 35 | Share with a person | Freigeben > add person > role | Role after adding | Friction (F11) |
| 36 | Share by link with password | Switch to "Jeder mit dem Link", then password row "Ändern" | Same, "Link kopieren" always visible | Friction (F11) |
| 37 | Find a file | Search box, Enter | Same | OK |
| 38 | Restore | Papierkorb > right-click > Wiederherstellen; undo snackbar | Same | OK |
| 39 | Versions | Details panel > Versionen tab | Same | Not run to the end |
| 40 | Select several | Cmd-click | Same | Friction (F15) |
| 41 | Preview | Double-click, full-screen overlay | Same | OK (page shows through) |
| 42 | Download | Toolbar or row icon | Same | OK for one file, missing for several |
| **Calendar** | | | | |
| 43 | Create | Click grid, type, Speichern | Same | OK |
| 44 | Change time by dragging | Drag, then scope dialog | Same | OK |
| 45 | Repeat | Edit form, 7-entry list | Dropdown with weekday wording | Friction (F13) |
| 46 | Change one of a series | Scope dialog | Same | OK |
| 47 | Reminder | None | Notification row | Missing (F12) |
| 48 | Invite | "Gäste" combobox in the full editor | Same | Friction |
| 49 | Colour | Per calendar only | Per event | Missing (F12) |
| 50 | Other view | Dropdown "Woche" | Same | OK |
| 51 | Go to a date | Mini-month click | Same | OK |
| 52 | Delete and undo | Popover trash, snackbar | Same | OK |
| 53 | Natural-language entry | Quick create parsed a weekly event | Google has it | OK |
| 54 | Phone 390 px | Day view, FAB, no horizontal scroll | Same | OK |
| **Account and Admin** | | | | |
| 55 | Change password | Security page, three fields, no eye | Same | Friction (F22) |
| 56 | Two-factor | Button "Authenticator-App einrichten" | Same | Not run to the end |
| 57 | Connect a phone | No wizard or QR code found | Nextcloud and Google have one | Missing (F22) |
| 58 | Add a person | Dialog works, snackbar | Same | Friction (F20, F21) |
| 59 | Quota | Free-text GB | Select or number plus unit | Friction (F21) |
| 60 | Group | Empty state, dialog with one field | Same | Not run to the end |
| 61 | Team folder | Dialog with name and quota | Same | Not run to the end |
| 62 | Who did what | Protocol shows "Objekt: 3" | Names | Friction (F14) |



## Contacts (contacts agent)

Fifteen everyday tasks, steps counted in clicks and entries. Google means contacts.google.com. Proof of the web steps is `server/resources/e2e/contacts.spec.ts` against the real server and the pictures in `artifacts/ui/contacts`.

| # | Task | Steps here | Google Contacts | Status and notes |
|---|---|---|---|---|
| 1 | Create a contact with name, email and phone | Kontakt erstellen, first and last name, Add email, type, Add phone, type, Speichern (7) | Same, plus a click on the second create entry (8) | OK, one step fewer |
| 2 | Find a contact | Type in the central search, results as you type | Same | OK |
| 3 | Change a phone number | Hover the row, pencil, change, Speichern (4) | Same | OK |
| 4 | Delete a contact and take it back | Row menu, Löschen, Rückgängig in the snackbar (3); Ctrl+Z works too | Same, plus a trash with 30 days | OK for undo, Google keeps a trash and we do not |
| 5 | Put several contacts in a label | Tick two avatars, Labels, pick or create (4) | Same | OK |
| 6 | Create an empty label | Plus next to Labels, name (3) | Same | Friction: a label with no contact exists only in this browser until it is used, because the card format stores labels on contacts |
| 7 | Rename and delete a label | Sidebar menu of the label (3 each) | Same | OK, undo for both |
| 8 | Merge duplicates | Zusammenführen und korrigieren, Zusammenführen (2) | Same, Google lets you edit the result first | Worse: no choice per field, the suggestion is taken whole, undo repairs mistakes |
| 9 | Import a vCard file | Importieren, Datei auswählen, file (3), the result lists created, skipped and failed cards | Importieren, dialog, choose file, Importieren (4) | OK, big files are cut into parts of 1000 cards |
| 10 | Export some contacts | Tick contacts, Auswahl exportieren (2) | Tick, three dots, Exportieren, format dialog, Exportieren (5) | OK, fewer steps, vCard only, no CSV |
| 11 | Add a photo and crop it | Edit, camera, Foto hinzufügen, file, crop with drag and zoom, Foto verwenden, Speichern (7) | Edit, avatar, upload dialog, crop, Speichern (6) | Friction: one more menu step |
| 12 | Add a second address, a birthday, a date and an own field | Edit, Adresse hinzufügen, Geburtstag, Datum hinzufügen, Feld hinzufügen (all visible, no "more fields" step) | Edit, Mehr Felder anzeigen, pick each field | OK |
| 13 | Star a contact | Hover the row, star (1); in a shared address book the snackbar says everyone sees the star | Same | OK |
| 14 | Mail or call from the detail page | Open contact, E-Mail or Anrufen (2) | Same | OK, copy button on every value |
| 15 | Someone changed the card while I edit | Save shows a notice, my input stays, Trotzdem speichern applies only my changes on top of the newer card | The last save wins silently | Better than Google |
| 16 | Edit a card that a phone wrote with unknown properties | Edit and save; unknown properties, title and social profiles stay in the card | Not visible to users | Proven through CardDAV in the e2e test |
| 17 | Share an address book | Sidebar menu of the book, Adressbuch teilen | Google has no sharing of contacts | Extra |
| 18 | Work with 10,000 contacts | Open the list, scroll to the end, search; only visible rows are in the page, pages of 100 come from the server | Same | OK, see the report for timings |

What is worse than Google Contacts: no Häufig (we have no data on how often someone writes to a contact), no trash with 30 days (undo and Ctrl+Z only, until the change expires on the server), no choice per field when merging, no CSV, no "interactions" or profile photos from other services, no labels without contacts across devices, and the list sorts by full name only.
