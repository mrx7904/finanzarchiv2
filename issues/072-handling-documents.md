# #72 Handling documents: the drop, the keys, several at once

**Goal:** The owner sees where a dropped file lands, moves through the lists by the keyboard, opens a document in the system's program and acts on several documents at once.
**Requirements**: FA-72 · **Depends on**: #46, #48, #61

Found by reading the code on 2026-11-27. A file dragged over the window gets no sign that it may be dropped: the drop is taken in the core (`lib.rs`) and the window draws nothing. A document can be shown in its folder but not opened. Dokumente, "Umsätze" and "Bestellungen" choose one row at a time, so deleting ten wrong imports is ten dialogs. 1.0 had keys for almost every action.

## Done when

- [x] While files are dragged over the window, every view shows one calm mark "Hier ablegen", and after the drop the line of the intake says how many files were taken. A file that is refused is named there with its reason, as today.
- [x] The menu of a document has "Öffnen" (Enter on the chosen row): the original opens in the program of the system. To verify: the opener plugin of Tauri 2 and the narrowest permission that allows only files inside the archive folder, at v2.tauri.app on the day of the work.
- [x] In every list with detail the arrow keys move the choice, Pos1 and Ende jump to the ends, and the list scrolls with it. "Entf" asks to delete the chosen document. Strg+F (⌘F) puts the cursor into the search of the view.
- [x] Einstellungen › Über lists every key of the app, from one table in the code that the handlers read too, so the list cannot go stale.
- [x] In Dokumente, Strg+click and Umschalt+click choose several rows. The detail then shows the count and the actions that fit all of them: "Löschen …", "Für die Steuer …" and "Art ändern …" (#61). The dialog of deleting names the count and what goes.
- [x] In "Umsätze" several chosen bookings take one category at once.
- [x] An action on several rows is one decision that "Rückgängig" undoes as a whole, where the single action can be undone.
- [x] Tests cover the choice by Strg and Umschalt, the keys of the lists and the table of the keys. `npm run check:views` shows the drop mark in light and dark with 0 findings.

## Evidence

Built on 2026-11-30.

- The drop: the core sends `DropHover` when files enter or leave the window and `Dropped` with the count the intake took (`lib.rs`). Every view shows "Hier ablegen" over the whole window, letting every click through, and after the drop one line "n Dateien in den Eingang" for 4 s. A refused file is named under "Eingang" with its reason, as before.
- "Öffnen" in the menu of a document and Enter on the chosen row: `open_document`, without the opener plugin and without a permission of the window (`decision-app-shell.md`, "Permissions"). Checked at v2.tauri.app/plugin/opener on 2026-11-30: the plugin's way would be `opener:allow-open-path` with a path glob.
- Keys: one table `src/keys.ts` that the handlers of the app, the quick search, Prüfen and Dokumente ask (`isKey`), listed under Einstellungen › Über with Strg or ⌘. Strg+F (⌘F) puts the cursor into the search of Dokumente, Umsätze and Partner (`data-search`). The arrows, Pos1 and Ende move the choice and scroll as before (#60), Entf (⌫ on the Mac) asks to delete the chosen documents.
- Several at once: Strg+click (⌘) and Umschalt+click in Dokumente (`documents/pick.ts`); the column of values then shows the count with "Für die Steuer …", "Art ändern …" and "Löschen …", the dialog naming the count and what goes (`delete_documents`, one call). In Umsätze several bookings take one category at once.
- "Rückgängig": deleting, the kind, a tax assignment and a category have no "Rückgängig" for one row either, so the actions on several rows have none. A kind that a document refuses (a statement with bookings) is counted in one line.
- Tests: `commands::document_view::tests::several_documents_are_deleted_at_once`, `src/documents/pick.test.ts` (Strg, Umschalt either way, a reload), `src/keys.test.ts` (the modifiers, Strg and ⌘ alike, the names for Windows and the Mac, every entry with what and where), `src/intake/DropMark.test.ts`.
- Seen on 2026-11-30 in the browser with the stand-in at 1440 × 900: a click and an Umschalt+click chose three documents, the panel showed "3 Dokumente", Entf asked "3 Dokumente löschen?", the drop mark. The first try found the choice reset by the focus the view reported to the app itself; fixed. `npm run check:views` opens the mark (`view=documents&drop`) in light and dark at the three sizes: 0 findings.

UNVERIFIED in the Tauri window: a real drag of files, "Öffnen" with the program of the system, the keys on the Mac.

## Out of scope

- Dragging a document out of the window.
- Printing.
