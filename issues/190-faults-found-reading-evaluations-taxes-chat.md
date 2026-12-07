# #190 The faults found while the evaluations, the taxes and the chat were read are settled

**Goal:** Every place of the chat, the evaluations, the recurring payments, the salary, the hints, the taxes, the search and the export where #178 found wrong or doubtful behaviour is either proved right by a test or fixed, so that an amount of an answer is checked whole, a failed query is told, and a figure counts what the figures beside it count.
**Requirements**: FA-37, FA-38, FA-39, FA-42, FA-44, FA-45, FA-62, FA-80 · **Depends on**: #178

Found by #178 on 2026-12-07 while the core of the evaluations, taxes and the chat was read against `knowledge/decision-clean-code.md`. #178 changes nothing the app does, so every place stayed as it was and is named here. Each was seen in the code. None was run against real data, so each begins with a test that shows whether it is a fault.

## Required

1. **An amount without its point is checked as another.** The pattern of `src-tauri/src/chat/amounts.rs` reads "1234,56 €" from its second digit on, as "234,56 €". The answer is held against the wrong amount and passes where a lookup returned 234,56 €.
2. **A failed query is a bad answer of the model.** `Talk::look_up` in `src-tauri/src/chat.rs` hands an error of the database on as `ModelError::BadAnswer`, so the owner reads that the model answered badly. It is of the kind of #186.
3. **An answer on taxes without its notice.** Where the model wrote no text twice or kept writing amounts no lookup returned, the answer is `NO_SURE_NUMBERS` without `taxes::CHECK_NOTICE`, though a lookup touched taxes. And a model that wrote nothing at all is answered with a sentence about numbers.
4. **The "Aufstellung" of a month without a year.** `Asked.year` stays none for bookings searched in a month the model named without a year, where the lookup took the running year. Made anew in another year, the "Aufstellung" shows the month of that year. The line of steps also names the running year for the lookups that have none.
5. **A chat kept in two steps.** `add_answer` and `delete` in `src-tauri/src/chat/kept.rs` write twice without a transaction: a failure between leaves an answer without what proves it, or a chat without its messages.
6. **A year with nothing but an invoice paid outside.** `evaluations::years` reads the table `bookings`, the figures read the pieces, among them the invoices an account without statements paid. Such a year has figures and is missing from the list.
7. **Figures that count otherwise than the figure beside them.** `fixed` and `without_document` in `src-tauri/src/evaluations/steps.rs` read the table `bookings`: a transfer for an invoice someone else paid and an invoice paid outside count there as they do not count in "Ausgaben", and `fixed` does not leave out a move.
8. **"Ist keine" hangs on a word of the window.** `recurring::reject` stores the rhythm as `Rhythm::name`, the German word the window shows. A change of that word brings every payment back the owner said is none.
9. **The window of a payment after two missed.** `window_of` in `src-tauri/src/recurring.rs` knows one missed payment. After two the next one counts as months late, and `late` grows by them.
10. **The bookings of a month with two payslips.** `salary::months` adds the bookings of each payslip in turn, so they are the oldest first per payslip only, and a booking linked to both stands twice. A filed payslip whose month cannot be read counts nowhere and its month shows as missing.
11. **The category of a recurring payment.** `party_categories` in `src-tauri/src/hints.rs` takes the booking with the largest id for the last one. That is the last by day only where the statements were read in their order.
12. **A letter that cancels.** `cancellations` in `src-tauri/src/hints.rs` reads the letters of every state, also one that waits or was held back, drops a line it cannot read without a word, and takes the earliest letter of the party whatever run it belongs to: a letter of an earlier contract makes every payment of a later one "noch gezahlt". `shown_name` reads a query that fails as "no name". The last two are of the kind of #186.
13. **The year paid of a document.** `paid_document` in `src-tauri/src/taxes.rs` takes the earliest booking linked to it, also one another booking replaced. And a booking whose linked document is assigned is left out even where that document has no gross or no day and so counts nowhere itself.
14. **A year without values beside one with.** `beside` in `src-tauri/src/taxes/parts.rs` writes a lump sum of a year the app has no values for as 0, so the window shows a difference to nothing.
15. **Letters the quick search folds one way.** `fold` in `src-tauri/src/search/quick.rs` folds "À", "È", "Ó" and their like, the fold in SQL only the small ones and "Ä", "Ö", "Ü", "É". A party named "ÈVE" is not found by "eve". `search::documents` compares names, senders and numbers without a fold and reads a typed `_` as any letter, and its 2 000 lines are cut before they become documents, so many lines of new documents can hide an old one.
16. **An export that asks more than it needs.** `tax_year` in `src-tauri/src/export.rs` asks the name of a document also where its sender stands, and a failure of that query stops the export. A second export into a folder that is not empty numbers every original anew and keeps the first copies. `safe` lets a name stand that Windows reserves ("CON", "NUL").

## Done when

- [x] Each of the sixteen points has a test that shows the behaviour named, written before the fix (commit `794d82d`). A point the test proves right is marked so here with the name of the test, and nothing of it changes.
  - Point 9 is right: `recurring::tests::a_payment_after_two_missed_begins_a_new_run_and_widens_no_window`. A chain links payments one rhythm or one missed rhythm apart only, so after two missed the payment begins a new run, and `window_of` never sees two missed.
  - The second part of point 16 is what the owner decided: `export::tests::a_second_export_into_its_folder_numbers_the_new_copies_and_keeps_the_first_as_decided`. `knowledge/decision-taxes.md` ("Export") says a file of the same name gets a number, and the dialog "Der Ordner ist nicht leer" tells the owner so.
- [x] A point the test proves a fault is fixed, and its test fails on the commit before the fix. Every other point, and every other part of points 9 and 16, was a fault and is fixed, see "How it was settled". That each test fails before its fix was reasoned from the code, not run: the owner's rule for this session allowed one run of the tests, at its end. Three tests do not compile before their fix, as the fix changes what the code answers (points 10, 12 and 14).
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (494 files, 0 errors) and `npm test` (50 files, 376 tests) passed. `cargo test`: 659 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed by name as uid 65534. Every test of this issue and the test of the bindings passed.

## How it was settled

1. The amounts of an answer read their euros whole, with their points or without, and are compared as `Cents` writes them (`chat::amounts`).
2. A lookup the archive cannot run ends with `ChatError::Archive`, which the command logs and answers as a fault of the app (of the kind of #186).
3. Every answer after a lookup that touched taxes carries the notice, also `NO_SURE_NUMBERS` and `NO_TEXT`, the new answer for a model that wrote no text twice.
4. `Tool::year_searched` gives the year a lookup searched in: bookings of a month without a year are searched and kept with the running year, and the line of steps names no year for a lookup without one.
5. `add_answer` keeps an answer and its proof in one row, `delete` removes a chat and its messages in one transaction.
6. `evaluations::years` reads `PIECES`.
7. "Fixkosten" and "Ohne Beleg" are summed from the pieces of `steps::counted`, by the rules of "Ausgaben" (`knowledge/decision-evaluations.md`, decided on the owner's behalf).
8. `recurring_none` stores a code of the rhythm, migration 42 rewrote the rows kept by the word.
9. Right as it was, see above.
10. The bookings of a month are read once for all its payslips, each once, the oldest first. A filed payslip whose month cannot be read still counts in no month, and the page "Gehalt" names it and opens it (`knowledge/decision-salary.md`, decided on the owner's behalf).
11. `party_categories` takes the last booking of the run, which stands by day.
12. Only a filed letter dated on or after the first payment of a run cancels it. A line that cannot be read fails the hints, and `shown_name` answers a `Result`.
13. `paid_document` takes no booking its twin replaced, and `paid_booking` leaves a booking out only where its document counts itself.
14. A lump sum of a year without values, and the sum of its group, is `None` beside the other year, and the window writes "keine Werte".
15. One table of folded letters for Rust and SQL, both cases replaced. `search::documents` compares folded and escaped, and the index answers with one line per document.
16. A document's name is asked only without a sender, and a device name of Windows gets a "_" before it. The numbered copies stay, as decided.

## Found beside the issue, not fixed

- `commands::chat::keep` keeps the question, the range and the answer in separate writes, so a failure between leaves a question without its answer. It is the kind of point 5 one step up, in the commands.
- The window sends the rhythm of "ist keine" as the German word, which `Rhythm::from_name` reads (D2). The stored row no longer depends on it, the command still does.

## Out of scope

- The faults of #186 to #189, which #174 to #177 found.
- Faults of the other sections: #179 to #184 each name what they find.
- The rules themselves: #173.
