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

- [ ] Each of the eleven points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
- [ ] A point the test proves a fault is fixed, and its test fails on the commit before the fix.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The faults of #186 to #190, which #174 to #178 found.
- Faults of the other sections: #180 to #184 each name what they find.
- The shape of what the window calls and takes, which #179 kept (a kind as text, 0 for "none", a flag of a command): #185.
- The rules themselves: #173.
