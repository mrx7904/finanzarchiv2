# #191 The faults found while the commands were read are settled

**Goal:** Every place of the commands the window calls where #179 found wrong or doubtful behaviour is either proved right by a test or fixed, so that a failed query is told and never read as "none", a sentence of an error fits the command that says it, and what the window sends wrong is refused.
**Requirements**: FA-31, FA-38, FA-59, FA-67, FA-68, FA-69, FA-90 · **Depends on**: #179

Found by #179 on 2026-12-07 while `src-tauri/src/commands/` was read against `knowledge/decision-clean-code.md`. #179 changes nothing the app does, so every place stayed as it was and is named here. Each was seen in the code. None was run against real data, so each begins with a test that shows whether it is a fault.

## Required

1. **A sentence that names another command.** `CommandError::archive_not_ready` in `src-tauri/src/commands/mod.rs` says "Das Archiv ist nicht bereit, deshalb wurde nichts importiert." for every command, also for one that only reads or that exports. `CommandError::not_found` says "Das Dokument oder die Seite gibt es nicht." also where an export has no folder to show, where "Beobachten" finds no folder that waits and where a tax assignment names neither a document nor a booking.
2. **The move of a booking that could not be read is no move.** `move_of` in `src-tauri/src/commands/money/page.rs` and `pair_of` and `brief_of` in `src-tauri/src/commands/money/detail.rs` read every failure of their query as "no move" (`.ok()`), so a booking that is half of a move shows as none, and no line of the log says so. It is of the kind of #186.
3. **A booking that could not be read is "not found".** `head_of` in `src-tauri/src/commands/money/detail.rs` answers every failure of its query with `not_found`, also a fault of the database, which the owner reads as a booking that is gone.
4. **Candidates that cannot be read are none.** `candidate_cards` in `src-tauri/src/commands/money/detail.rs` reads a stored list of candidates that is no list as empty, and `party_year` a day whose year is no number as the year 0.
5. **The category of a recurring payment that could not be read is none.** `category_of_party` in `src-tauri/src/commands/recurring.rs` reads a failed query as "no category". It is of the kind of #186.
6. **An "Aufstellung" that drops what it cannot read.** `booked` in `src-tauri/src/commands/breakdown.rs` reads a failed count as 0, and `category_asked` and `party_asked` leave out a row that cannot be read (`filter_map(Result::ok)`), so of two categories that match the wrong one can be taken, or none. It is of the kind of #186.
7. **Jobs that could not be counted are none.** `model_settings` in `src-tauri/src/commands/settings.rs` shows 0 documents that wait for the model where the count failed.
8. **A day the window sends wrong is an internal fault.** `balance_days` in `src-tauri/src/commands/evaluations.rs` answers a day that is none with `CommandError::internal`, "Bitte starte Finanzarchiv neu", where every other command refuses what it cannot read.
9. **A kind of account that is none is "other".** `create_hand_account` in `src-tauri/src/commands/hand.rs` takes every text but "cash" and "depot" as `HandKind::Other`, so a kind the window spells wrong makes an account of another kind without a word.
10. **A folder the dialog cannot name is "cancelled".** `export_tax_year` and `save_as` in `src-tauri/src/commands/export.rs` and `pick` in `src-tauri/src/commands/folders.rs` read a pick whose path cannot be used as no pick, so the owner sees nothing happen.
11. **A model taken unchecked.** `choose_model` in `src-tauri/src/commands/settings.rs` holds the choice to the models of this machine only where Ollama answers. Where it does not, any name is kept, also that of a remote model. `knowledge/decision-model.md` says the remote ones are left out, and says nothing of this case.

## Done when

- [x] Each of the eleven points has a test that shows the behaviour named, written before the fix (commit `84a8f57`, after `6fa0dfe` opened the seams the tests call without changing what the app does). No point was proved right: each was a fault.
- [x] A point the test proves a fault is fixed, and its test fails on the commit before the fix. Every point is fixed, see "How it was settled". That each test fails before its fix was reasoned from the code, not run: the owner's rule for this session allowed one run of the tests, at its end. Every test compiles on the commit before the fix.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (496 files, 0 errors) and `npm test` (50 files, 376 tests) passed. `cargo test`: 683 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed by name as uid 65534. Every test of this issue and `bindings_are_current` passed.
  - `npm run check:views` ran once: 4 findings, the same 4 as on `main` (Konten and Gehalt at 960 × 600, #193), no other.

## How it was settled

1. `CommandError` stands in `commands/error.rs`. `archive_not_ready` says "Das Archiv ist nicht bereit.", and `not_found` takes the sentence of its command: the booking, the mail, the page, the table of a statement, the order, the folder that waits for the export or for "Beobachten", the export not made yet, the folder not watched, the downloads of the system, the place of the log. `joined_of` and a tax assignment that name both or neither of a document and a booking, and the rhythm and the day of "ist keine", are refused, as what the window sends wrong.
2. `move_of`, `pair_of` and `brief_of` tell a failed query from none. `pair_of` read the other half as a number, so a half alone, whose other half no statement holds yet, showed no move in the detail of a booking while the list showed it. Its other half is `None` now, as in the list (`a_half_alone_shows_its_move_in_the_detail_as_in_the_list`).
3. `head_of` answers `not_found` only where the booking is not there.
4. A stored list of candidates that is no list, and a day whose year is no number, are a fault of the app.
5. `category_of_party` answers a `Result`.
6. `booked` answers a `Result`, `category_asked` and `party_asked` read every row or fail, and `most_booked` takes the match with the most bookings, the last of equals as before.
7. `model_settings` hands on a failed count.
8. `balance_days` refuses with "Dieser Zeitraum ist kein Zeitraum von Tagen.", as `period_of` does for months.
9. `create_hand_account` takes "cash", "depot" and "other" and refuses any other kind.
10. `commands::dialog::picked_path` refuses a pick that names no path of this machine, for the export, "Als Tabelle exportieren …" and the folders.
11. `held_to_this_machine` refuses a name while Ollama cannot list the models of this machine (`knowledge/decision-model.md`, "A model is chosen only while Ollama can list it", decided on the owner's behalf). The window offers no name without an answer of Ollama, so this costs the owner nothing.

## Found beside the issue, settled

The sessions of #189 and #190 named two faults of the commands beside their issues, and the steering session handed them here with point 7:

- `undo_party_change` answered success for a correction that is none or was taken back already, so "Rückgängig" said nothing. It is refused now with "Diese Korrektur ist schon zurückgenommen." (`rueckgaengig_of_a_correction_already_taken_back_is_refused_and_not_done`).
- `commands::chat::keep` wrote the chat, its range, the question and the answer separately. They are written in one transaction now (`a_question_whose_answer_cannot_be_kept_is_not_kept_either`).

## Out of scope

- The faults of #186 to #190, which #174 to #178 found.
- Faults of the other sections: #180 to #184 each name what they find.
- The shape of what the window calls and takes, which #179 kept (a kind as text, 0 for "none", a flag of a command): #185.
- The rules themselves: #173.
