# #189 The faults found while the accounts and the parties were read are settled

**Goal:** Every place of the parties, the categories by the model and the bookings by hand where #177 found wrong or doubtful behaviour is either proved right by a test or fixed, so that a failed query is told, "Rückgängig" of a join gives back all the join took, and a refusal says what was wrong.
**Requirements**: FA-30, FA-46, FA-68 · **Depends on**: #177

Found by #177 on 2026-12-06 while the core of statements, accounts and parties was read against `knowledge/decision-clean-code.md`. #177 changes nothing the app does, so every place stayed as it was and is named here. Each was seen in the code. None was run against real data, so each begins with a test that shows whether it is a fault.

## Required

1. **A pass that cannot keep its answer.** `in_the_archive` in `src-tauri/src/categorize.rs` drops the error of the database, and `pass` drops the answer of `keep`. A party whose category cannot be kept stays waiting, `pass` still answers how many it asked, and the loop of `start` runs the next pass at once: the model is asked for the same party again and again without a pause. A failed read ends the pass like a model that did not answer, and nothing is written to the log.
2. **A reply that is no answer.** `ask` in `src-tauri/src/categorize/question.rs` reads a reply that is no JSON, or names no category, as "keine": the party is marked as asked and gets no category. `knowledge/decision-parties.md`, "Rules keep their categories, an error of the model is no answer", wants an unusable reply to leave the party waiting. Whether `ollama` already refuses such a reply before `ask` sees it was not read.
3. **The direction of a party, counted three ways.** `context_of` counts the bookings that count (`replaced_by IS NULL`) and takes an amount of 0 as money in. `rules_over_model`, `ask_again_once` and `ask_other_again_once` in `src-tauri/src/categorize/again.rs` count every booking, also one another booking replaced, and take 0 as neither. A rule that fits one direction only can so answer otherwise at the start than in a pass.
4. **"Rückgängig" of a join gives back a part.** `merge` in `src-tauri/src/parties/joins.rs` moves the spellings, bookings and documents and also the invoices a person paid (`paid_by`), the rules of "Künftig immer" (`move_rules`), "Braucht keinen Beleg" and "ist keine" (`recurring_none`). `undo` gives back the first three only. A correction whose detail cannot be read is marked as taken back though nothing moved.
5. **A name of the owner the app may write over.** `named_by_app` in `src-tauri/src/parties/near.rs` reads a query that fails as "not the owner's name", so `merge_alike`, `name_by_use` and `name_chains` may rename a party the owner named. It is of the kind of #186.
6. **A refusal that says the wrong thing.** `validate`, `Stood::record`, `undo` and `move_to` in `src-tauri/src/hand.rs` refuse a day that is none and a change that cannot be read as `HandError::NotFound`, so the owner reads "Nicht gefunden.".
7. **"Für alle von …" without a party.** `choose_category` in `src-tauri/src/parties/categories.rs`, asked for the whole party of a booking that has none, changes that one booking and says nothing.
8. **A name taken twice.** `taken` in `src-tauri/src/parties/categories.rs` reads one row. When a name is the name of one category and the key of another, only the first is held against the category that is renamed.

## Done when

- [x] Each of the eight points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
  - Every test was committed before its fix (the commits `test(#189): ..`). All eight points were faults, none was proved right. The tests of the session ran once, at its end, so no test was run on the commit before its fix. Where the fix brought a new name or type (`categorize::passes`, `pass` answering a `Result`, `UndoError`), the test does not compile on that commit. The tests of points 2, 3, 5, 6, 7 and 8 compile there and fail by what they assert.
  1. `categorize::pass_tests::a_category_that_cannot_be_kept_ends_the_pass_as_a_failure`, `a_pass_that_cannot_read_the_archive_fails` and `the_passes_stop_at_a_category_that_cannot_be_kept_and_ask_no_party_twice`: a temporary trigger refuses every change of a party, a temporary table hides the categories.
  2. `categorize::question::tests::a_reply_that_names_no_category_of_the_list_is_no_answer` and `a_party_the_model_gave_a_reply_that_is_no_json_waits_to_be_asked`. `ollama` does not refuse such a reply before `ask` sees it: `Ollama::ask_keeping` hands on `message.content` as text, whatever it holds.
  3. `categorize::again::tests::a_booking_another_replaced_turns_no_party_against_its_rule_at_the_start` and `an_amount_of_0_is_neither_money_in_nor_money_out`.
  4. `parties::joins::tests::rueckgaengig_of_a_join_gives_back_all_the_join_took` and `a_join_whose_record_cannot_be_read_is_not_taken_back`.
  5. `parties::tests::a_name_whose_owner_cannot_be_read_is_no_name_of_the_app`: a temporary table hides the parties, so the query of `name_by_owner` fails while the spellings are read.
  6. `hand::tests::a_day_that_is_none_is_refused_as_no_day`, `a_change_whose_record_cannot_be_read_is_refused_as_unreadable` and `a_booking_of_a_statement_whose_day_is_none_is_refused_as_unreadable_when_moved`. The fourth place, `Stood::record`, cannot fail for a `Booking` of texts and numbers, so no test reaches it.
  7. `parties::tests::fuer_alle_von_a_booking_without_a_party_is_refused_and_changes_nothing`. The window offers "Für alle von …" only for a booking with a party, so the owner meets it only when the party went meanwhile.
  8. `parties::tests::a_name_that_is_the_key_of_a_category_and_the_name_of_another_is_taken`. No change of the window gives a name that is the key of another category, so the test writes it.
- [x] A point the test proves a fault is fixed, and its test fails on the commit before the fix. All eight are fixed, see "How it was settled".
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (494 files, 0 errors) and `npm test` (50 files, 376 tests) passed. `cargo test`: 626 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed by name as uid 65534. The fifteen tests of this issue passed, and `intake::tests::the_process_killed_at_random_moments_loses_nothing` passed.

## How it was settled

1. `pass` answers `rusqlite::Result<Option<usize>>`: `Ok(None)` is still "the archive is not open or the model did not answer", an error of reading or keeping ends the pass. `passes` runs them until none waits and hands the error on, and `start` writes "Die Kategorien der Partner ließen sich nicht lesen oder behalten" to the log and waits `PASS_EVERY`, as for a model that did not answer. So a party whose category cannot be kept is asked once in ten minutes, not again and again.
2. `chosen_in` takes only a category of the list or "keine". A reply that is no JSON, names no category or one outside the list is `ModelError::BadAnswer`, so the pass ends and the party is asked at the next one (`knowledge/decision-parties.md`, "Rules keep their categories, an error of the model is no answer").
3. `question::Directions` counts once, from the bookings that count, and takes an amount of 0 as neither, for `context_of` and for the three queries of `again.rs` (`Asked::all_of`). Decided on the owner's behalf: a booking of 0 moves no money either way, so it is neither, as the start already took it.
4. The record of a merge or a split is the type `joins::Moved`. A merge keeps in it the rows of `paid_by` and `move_rules` it moved, the "ist keine" the merged party did not hold yet and whether "Braucht keinen Beleg" came with it, and `undo` gives each back. A record that lacks these, as every merge before this change wrote it, gives back its spellings, bookings and documents as before: what those merges moved besides was not recorded and stays where it went. A record that cannot be read is `UndoError::Unreadable`: the correction stays, and "Rückgängig" shows "Was diese Änderung verschoben hat, lässt sich nicht lesen. Sie bleibt, wie sie ist."
5. `named_by_app` hands a failed query on, as #186 settled it for a setting. `merge_alike`, `name_by_use` and `name_chains` end with it, and the catch-up at the start writes "Doppelte Partner ließen sich nicht zusammenführen" as for any error of those steps.
6. `HandError::Day` ("Bitte ein Datum wählen.", the text the commands gave for a day of their own, which now take it from there), `HandError::UnreadableDay` ("Der Tag dieser Buchung lässt sich nicht lesen.") and `HandError::UnreadableChange` ("Diese Änderung lässt sich nicht lesen und nicht zurücknehmen."). `Stood::record` hands an error of `serde_json` on as an error of the archive, which the window shows as an internal error.
7. `choose_category` refuses with `CategoryError::NoParty` ("Diese Buchung hat keinen Partner, die Kategorie lässt sich nur für sie wählen.") and changes nothing, and the command shows it as a refusal.
8. `taken` asks whether any category other than the one renamed has the name or the key.

The helpers of the tests of `categorize` moved to `categorize/test_rows.rs`, so that the three new modules of tests use them without a copy, and `categorize/tests.rs` fell from 1 056 to 1 017 lines, and its row of "What stays over a threshold" in `knowledge/decision-clean-code.md` followed it down. `ready`, `bookings` and `party` of `parties::tests` are shared with `parties::joins::tests`.

## Out of scope

- The faults of #186, #187 and #188, which #174, #175 and #176 found.
- Faults of the other sections: #178 to #184 each name what they find.
- The rules themselves: #173.
