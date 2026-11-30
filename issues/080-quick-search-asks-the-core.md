# #80 The quick search asks the core

**Goal:** The quick search finds every booking and every party of the archive, and opening it loads nothing the owner did not ask for.
**Requirements**: FA-80 · **Depends on**: #58, #62

Found by reading the code on 2026-11-28 and held against the archive of the Mac. Every time the quick search opens, `loadFindings` in `App.tsx` loads all documents, all accounts and the newest 2,000 bookings, shows 500 of them and takes the parties from those 2,000. The archive of the Mac holds 2,331 bookings after its first import, so the oldest bookings and the parties that occur only there cannot be found. The window filters and sorts them, which is a rule of the core (`knowledge/conventions.md`, "The UI holds no business rule").

## Done when

- [x] One command of the core answers the typed text with at most 20 hits per group: documents, accounts, parties and bookings. Nothing of the archive is loaded when the quick search opens, the views and actions show at once.
- [x] A party is found whichever booking carries it, by its name and by a spelling (FA-30). A booking is found by party, purpose and amount as typed ("34,12").
- [x] The search waits 150 ms after the last key, and an answer to an older text is thrown away (as #59 asks for "Umsätze").
- [x] A hit opens its place: a booking the one booking (#58), a party its bookings, a document the document.
- [x] Measured on a copy of the owner's archive and on 50,000 generated bookings: an answer in under 50 ms.
- [x] Tests in the core with invented data: a party that occurs only in the oldest booking, a hit by amount, the limit per group, umlauts and "ß".

## Evidence

Built on 2026-11-30 (`src-tauri/src/search/quick.rs`, the command `quick_search`).

- One command answers the text with at most 20 hits per group: documents (through the search of #62), accounts by name or IBAN, parties by name or any spelling with their count of bookings, bookings by party, other side, purpose or amount as typed, newest first. Opening the quick search loads nothing; the views and actions show at once.
- Names fold as typed: case, umlauts and "ß" do not matter. The folded text of a booking (other side and purpose) is kept once in `bookings.search_text` (migration 0031, with an index on `bookings.party_id`), filled for new bookings on the writing connection before a search, so no row is folded per search; a party is matched by its name and spellings and its bookings by id.
- The window asks 150 ms after the last key and throws away an answer to an older text. A hit opens a booking (#58), the bookings of a party (all of them, by `BookingFilter.party`), an account's bookings, or a document.
- Tests: `search::quick::tests` (a party only the oldest booking carries; "muller" finds "MÜLLER", "grosshandel" finds "Großhandel"; a booking by "34,12" and "45,90 €"; 20 per group, the newest first; no guessing of "ae" for "ä"; an IBAN; the signs of LIKE as plain text; nothing left to fold), `frame.test.tsx` (the core's hits pass the field's filter and open their place).
- Measured on 2026-11-30, release: 50,000 generated bookings, the slowest search **31.6 ms**. On the way: 100 ms with a fold of Rust per row, 130 ms with a chain of SQLite's `replace`, 110 ms where many parties matched before the index on `party_id`. On a copy of the owner's archive (2,331 bookings, 407 documents), read only, times only, the copy deleted: "Rechnung" 10.0 ms, "34,12" 7.6 ms, "xyz-nichts" 7.1 ms.
- Seen in the browser with the stand-in: "bäckerei" showed the party with its 300 bookings and the newest bookings.

UNVERIFIED in the Tauri window.

## Out of scope

- Finding a document by the text of its pages: #62, whose hits this command passes on.
