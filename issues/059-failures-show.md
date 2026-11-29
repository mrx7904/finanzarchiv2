# #59 Failures show, and an answer that is overtaken does not count

**Goal:** When the core refuses or fails, the owner reads it at the place of the action, and a view never shows the answer to a question it no longer asks.
**Requirements**: FA-59 · **Depends on**: #46, #48

Found by reading the code on 2026-11-27. Many calls drop an error without a word, some views show an older answer over a newer one, and one rule lives in the window.

## Done when

- [x] Every call of a command in `src/` handles `status: "error"`. A check in `scripts/check.mjs` fails on a call whose error branch is missing, with its probe in `CODE_STEPS`.
- [x] These failures show their message where the owner acted: deleting a document, loading the values of a document, loading and paging "Umsätze", choosing a category, linking and unlinking a document, undoing a move, deleting a chat, "Rückgängig" of a filing.
- [x] "Start" tells a failed lookup from a zero: a step whose source failed reads "ließ sich nicht prüfen", and the sentence on top never says that nothing waits while a lookup failed.
- [x] In "Umsätze" the search waits 200 ms after the last key, and an answer to an older search, year or category is thrown away. The same holds for the questions of "Prüfen" and the values of a document. A test answers two requests in the wrong order and expects the newer one on the screen.
- [x] Choosing a category in "Umsätze" keeps the rows already loaded and the place scrolled to.
- [x] The "×" of the mark of a jumped text clears the text only, the "×" of the mark of a period or category clears that only.
- [x] Typing in the search of "Umsätze" while a jumped text stands replaces the jumped text.
- [x] Which account misses a statement comes from the core as a field of the account, not from the word "fehlt" in a sentence (`Start.tsx`, the rule "The UI holds no business rule" of `knowledge/conventions.md`).
- [x] "Bestellungen" reloads when the intake changed, as the other lists do.
- [x] The focus of "Prüfen" ends when the owner leaves "Prüfen", and the keys of "Prüfen" do nothing while a dialog is open.

## Evidence

- `scripts/check-errors.mjs`, the step "errors" of `node scripts/check.mjs`: 64 calls of 0.7.0 did not read their failure, none does now. A call passes when the answer it is held in reads its error, an `else` follows its test for "ok", it is handed to a helper of the same file that reads it, or a comment `// failure: …` says what a failure leaves (12 such places, each a count or a hint that keeps its value or a command that has no failure). Its probe in `CODE_STEPS` is a call that reads only "ok".
- Seen on 2026-11-29 in the browser with `?mock=error`: Start reads "Nicht alles ließ sich prüfen." with "Prüfen ließ sich nicht prüfen", "Die Konten ließen sich nicht prüfen" and "Die Bestellungen ließen sich nicht prüfen" as steps, where 0.7.0 read "Nichts wartet."; Prüfen shows the message where 0.7.0 showed "Nichts zu prüfen"; "Umsätze", Konten and "Bestellungen" show the message in place of the list.
- Five keys typed into the search of "Umsätze" within 250 ms made one request of `list_bookings`, after the rest of 200 ms. `answers.test.ts` answers two searches in the wrong order and keeps the newer.
- Not seen in the browser, built by reading only: the failures of deleting a document, linking, unlinking, undoing a move, deleting a chat and "Rückgängig", since the stand-in does not fail these commands. The scroll position after choosing a category: the rows loaded are loaded again as many as they were, not measured. UNVERIFIED in the Tauri window.

## Out of scope

- A log of what failed: #70.
