# Usability findings, independent review of 2026-12-16

Working list for files, account and administration. The findings have not been re-checked since the date above. Whoever fixes a point removes it and names the proof; the reviewer repeats the tasks afterwards.

Findings about the document editor of that time and the built-in calendar and contacts pages went with that code.

Severity: B is clumsy or unclear, C is polish.

## Findings

- **F11 Share dialog (A, ui + Files).**
    - Both selects are native browser `<select>` (`ui/Fields.tsx`), with grey system popups and no descriptions.
    - The role select appears before anyone is added.
    - "Link läuft ab am" is a raw date field with the English placeholder `dd.mm.yyyy` in a German UI.
    - The dialog opens empty and jumps about 55 px once content loads.
    - "Link kopieren" appears only after choosing "Jeder mit dem Link". Google always shows it at the bottom left.
    - Place: `ui/access/LinkAccess.tsx`, `AddAccess.tsx`.
- **F14 Admin protocol shows IDs (A, Admin).**
    - "Element freigegeben — Objekt: 3". Store and show the file name and write a sentence ("anna hat ‚Notiz.txt‘ freigegeben").
    - The Aktion filter has about 40 flat entries, so group them.
    - Place: `features/audit/AuditView.tsx`, `crates/core`.
- **F15 Files multi-select (B, Files).** With two or more files selected, Herunterladen and Freigeben vanish silently. Google offers a zip download. Place: `files/SelectionBar.tsx`.
- **F17 Files inconsistencies (B, Files).** The sidebar shows "0 B belegt" until reload after uploads. The details panel shows "Erstellt 11:43" later than "Geändert 11:42".
- **F18 Move dialog (B, Files).** It is a one-level list with no breadcrumb or "Neuer Ordner". The primary button is disabled and stacked above "Abbrechen". Place: `files/TransferDialog.tsx`, `ui/FilePicker.tsx`.
- **F19 Wording (C).** "Als markiert hinzufügen" should be "Zu Markiert hinzufügen" (`i18n/de/files.ts`).
- **F20 Dialog fields (B, ui).** The floating label of the first field is clipped in "Neuer Ordner" and "Benutzer hinzufügen". In "Benutzer hinzufügen" the fields touch with zero gap. Place: `ui/Dialog.tsx`, `admin/UserDialogs.tsx`.
- **F21 Admin users (B, Admin).**
    - Quota is free text in GB.
    - The name shows twice in the table.
    - There is a Status column but no "Sperren" in the row menu.
    - The dashboard has two cards while the side navigation has six places, and a "Version" tile.
- **F22 Account (B).**
    - Jargon: "Richtlinie: optional", "Agenten", "Verbundene Apps", "Authenticator-App".
    - A passkey needs a name typed before its button works.
    - Password fields have no show/hide eye.
    - There is no phone-connection wizard with QR code.
- **F23 Login (C).** "Angemeldet bleiben" is pre-ticked. The error message itself is clear.

## Components

- **Selects:** there are three different looks (native, MUI popover, custom). Use one kit `Select` with no native selects anywhere.
- **Focus:** the Files row focus ring is too heavy.
- **Empty states:** Groups and team folders have no button inside the empty state.
- **Phone:** the Files sort chip has an overlapping glyph.

## Tasks (steps compared with Google)

OK means done in about the same steps. Friction means it works but needed reading or extra steps. Missing means it cannot be done. Not run means only the entry point was seen.

### Files

| # | Task | Steps here | Google or Word | Status and notes |
|---|---|---|---|---|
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

### Account and administration

| # | Task | Steps here | Google or Word | Status and notes |
|---|---|---|---|---|
| 55 | Change password | Security page, three fields, no eye | Same | Friction (F22) |
| 56 | Two-factor | Button "Authenticator-App einrichten" | Same | Not run to the end |
| 57 | Connect a phone | No wizard or QR code found | Nextcloud and Google have one | Missing (F22) |
| 58 | Add a person | Dialog works, snackbar | Same | Friction (F20, F21) |
| 59 | Quota | Free-text GB | Select or number plus unit | Friction (F21) |
| 60 | Group | Empty state, dialog with one field | Same | Not run to the end |
| 61 | Team folder | Dialog with name and quota | Same | Not run to the end |
| 62 | Who did what | Protocol shows "Objekt: 3" | Names | Friction (F14) |
