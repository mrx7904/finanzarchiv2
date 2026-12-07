# Decision: the quick search folds in SQLite, and a list writes the date it shows

**Decided:** 2026-12-07 (#178, FA-80, FA-62), written down from comments of `src-tauri/src/search/quick.rs` and `src-tauri/src/export.rs`, where it stood alone since #80, #141 and #120 · applies to `src-tauri/src/search/quick.rs`, `src-tauri/src/search.rs`, `src-tauri/src/export.rs`

The search of "Dokumente" by the text of the pages is decided in [`decision-archive-file.md`](decision-archive-file.md), "The search of Dokumente". This file holds what #178 found in comments and in no decision. It was moved here on the owner's behalf, as [`decision-clean-code.md`](decision-clean-code.md), "A decision that lives only in a comment", asks.

## Decision

- **The quick search folds in SQL, never by a function of Rust per row (#80).** Names fold as the owner types them: case, umlauts and "ß" do not matter. The fold is SQLite's own `replace` with the case-blind `LIKE` (`folded` in `search/quick.rs`). A function of Rust called per row took 40 ms for 50 000 bookings, more than the whole search may take.
- **A booking keeps its folded text (#80).** `bookings.search_text` holds the other side and the purpose folded by `fold`, written once by `quick::fill` on the writing connection before a search. A reading never changes the two, so the text is never written anew.
- **The fold in SQL holds the letters of `fold` (#141).** A letter `fold` folds and the SQL does not makes a name that is typed exactly miss itself: "Crème" did not find a party named so. A letter added to one is added to the other. The two lists are not one today, and #190 names the capital letters the SQL leaves out.
- **No guess of "ae" for "ä".** The quick search folds the dots away and guesses no other spelling.
- **A list that goes out writes the date the list shows (#120, #141).** `export::documents` writes for each document the date of its invoice, else of a paper, else the end of a statement, else the first day of a payslip's month, the same order the list of "Dokumente" shows.

## The faults #178 found, settled (#190, 2026-12-07)

- **One table of folded letters** (`quick::FOLDS`) for `fold` and for its SQL, which replaces each letter in both its cases, since `LIKE` folds the case of ASCII alone: "ÈVE" is found by "eve".
- **`search::documents`** compares names, senders and numbers folded, with the escaped pattern of the quick search, so a typed "_" or "%" is that letter.
- **No line hides a document:** the index answers with the first matching line of each document, the newest first, at most as many documents as asked, no longer 2 000 lines of which many can be of one new document.
