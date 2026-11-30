# #62 Finding a document by what stands in it

**Goal:** The owner finds a document by a word of its text, its sender, its number or its amount, narrows by time and sorts the list.
**Requirements**: FA-62 · **Depends on**: #46

As of 0.7.0 the search of Dokumente and the quick search look at the name and the original file name only (`filterRows` in `src/documents/describe.ts`). The text of every page is in the archive since #06, and 1.0 had a full-text search (`docs/analyse-finanzarchiv-1.0.md`, "Archiv"). The list has no period and one fixed order.

## Done when

- [x] The search of Dokumente finds by the text of the pages, the sender, the invoice number, the order number and the amount as the owner types it ("119", "119,00"). The core searches, the window only shows.
- [x] To decide and record in `knowledge/decision-archive-file.md` before the work: FTS5 of the bundled SQLite or a plain query, measured on the owner's archive. To verify: FTS5 is compiled into `rusqlite` with the feature `bundled` (the documentation of `rusqlite` on the day of the work).
- [x] A row found by its text shows the line that matched under its name, with the word marked. Opening it turns to the page of the match.
- [x] A filter "Zeitraum" (year, month, from and to) by the date of the document, with the day it came as the fallback.
- [x] The list sorts by "Neueste zuerst", "Datum des Dokuments", "Name" and "Betrag". The choice is kept as the widths are (#53).
- [x] The filter "Art" lists every kind the archive holds, "Art offen" included.
- [x] The quick search finds documents by sender and number too, at most 20 hits of the text search. (#80, 2026-11-30: `quick_search` passes on `search::documents` with its limit of 20.)
- [x] Measured on a copy of the owner's archive: a search answers in under 100 ms.
- [x] Tests in the core with invented documents: a hit by text, by number, by amount, no hit, umlauts and "ß".

## Evidence

- FTS5 decided and recorded in `decision-archive-file.md`, its presence in the bundled SQLite read in `libsqlite3-sys` 0.40.0. Migration 28 with its triggers. `search::tests`: a hit by a word of a page with its page and line, by the invoice number, by the sender, by the amount typed as "119" and "119,00 €", umlauts folded both ways ("muller", "brotchen"), "Musterstraße", no hit, and a deleted line leaves the index.
- The window: `search_documents` on the reading connection, 200 ms after the last key; a row found by its text shows its line with the words marked, and the page view opens on the page of the match. "Zeitraum" by year and month of the date of the document, else the day it came; "Reihenfolge" kept as the widths are; "Art" from the kinds the archive holds. `describe.test.ts` (4 new). The quick search finds a document by its sender and its number (`frame.test.tsx`).
- Seen on 2026-11-29 in the browser with the stand-in: "gitarre" left the one invoice with "Pos. 1 Gitarrensaiten" and "Gitarre" marked.
- Closed on 2026-11-30: "Zeitraum" has "Von … bis …" with two days, either end open, by the date of the document and else the day it came (`inPeriod`, `src/documents/describe.test.ts`); the text hits reach the quick search through #80. The decision of FTS5 stands in `decision-archive-file.md` (2026-11-29). Measured on 2026-11-29 on a copy of the owner's archive (407 documents, 35,152 lines), read only, the copy deleted afterwards: "Rechnung" 1.7 ms, "Rechnung 2025" 0.6 ms, "100" 1.1 ms. UNVERIFIED in the Tauri window.

## Out of scope

- Searching inside the open document: a requirement of its own, as in #54.
- Saved views, as 1.0 had: decided when the owner asks for it.
