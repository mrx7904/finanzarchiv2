# #102 A statement exported as CSV is shown as a table

**Goal:** Where a PDF statement shows its page, a statement exported as CSV shows its bookings as a formatted table, in Dokumente and in the detail of a booking under Konten.
**Requirements**: FA-26, FA-54 · **Depends on**: #21, #54

Found by the owner on 2026-12-01: "bei Konten wird die CSV mir nicht in der Vorschau gezeigt. Ich möchte, dass CSV-Kontoauszüge als formatierte Tabelle angezeigt werden." A CSV of layout B (#21) is kept as the lines of one page (`text_state` `table`), but nothing renders it: `page_image` renders a PDF or an image, so the page column of Dokumente, "Seite zeigen" in the detail of a booking and the small image in the list showed "Keine Vorschau" for it.

## Done when

- [x] One command of the core (`statement_table`, `src-tauri/src/commands/document_view/table.rs`) gives the head of a CSV statement (Kontoname, the IBAN in groups of four, the bank, "Zeitraum", "Saldo") and its bookings newest first with day, other side, kind, purpose, amount and balance in cents, read from the stored lines by `layout_b::table`, the one parser that `layout_b::read` now uses too. A document that is no CSV of layout B is "not found".
- [x] A row names the booking of the archive read from its line, or the booking that took it over (`replaced_by`, #21 and #97), so it can open it.
- [x] Dokumente shows the table in place of the page (`src/documents/StatementTable.tsx`), in the block `page`, scrolling inside the room the page had, at most `--row-most` wide; a row opens its booking in "Umsätze". The list shows a mark of a table in place of a first page, and "Groß lesen" is not offered for it.
- [x] The detail of a booking read from a CSV says "Auszug zeigen" in place of "Seite zeigen" and shows the table with the row of the booking marked and in view.
- [x] Narrow, the day stands above the other side and the balance under the amount; from 28rem the day has a column, from 36rem the balance. Money in carries a "+" (rule 13), the purpose stands muted under the other side and wraps.
- [x] The stand-in of the core has an invented CSV statement (document 7, January 2026) and `npm run check:views` opens it (`view=documents&focus=7`).

## Evidence

Built, 2026-12-01. `commands::document_view::tests` (2 new): an invented CSV gives its head (name, IBAN in groups of four, bank, period, closing 1.050,00 €) and its 2 rows newest first with a quoted purpose whole, a dash no purpose, and each row the booking of its line, a PDF is "not found"; a row a later export took over (#97) leads to the booking that counts. `src/documents/csvTable.test.ts` (2): the head and a row as the window words them. `node scripts/check.mjs` 0 errors: 332 core tests, 3 example tests, 277 window tests. In the stand-in of the core: document 7 shows 33 bookings, 31 of them lead to their booking, a click opens it in "Umsätze"; the detail of a booking of January shows the table with its row marked in the middle. Found on the way: `scripts/check.mjs` read the file `102-…` as #02 (it cut the first digit), so FA-04 and FA-05 failed; it now drops only leading zeros. `npm run check:views -- --self-test` passed (0 findings); the full `npm run check:views` found nothing on Dokumente or `focus=7`, its findings on `view=start&busy` and on the step at 1920 × 1080 are left to the run on the merged stack.

## Out of scope

- "Prüfen", the sources of the chat and the document beside Steuern still ask for a page: a CSV statement there shows "Keine Vorschau". A question of "Prüfen" carries no kind of file yet.
- The text of the page at L ("Text der Seite 1") shows the lines of the file as they are.
- Sorting or filtering the table: the bookings stand as the bank listed them, "Umsätze" filters them.
- UNVERIFIED in the Tauri window and on the owner's archive: seen in the stand-in of the core in Chromium.
