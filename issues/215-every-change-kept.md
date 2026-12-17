# #215 Every change is kept and can be taken back whole

**Goal:** Every change to the archive is kept with before, after, time and who made it, and every action the chat will be given can be taken back whole, from the window as well.
**Requirements**: FA-112 · **Depends on**: none

Cut from #211 on 2026-12-17 as its groundwork. It pays off without the agent: today a change made by mistake in the window cannot always be taken back, and nobody can tell who changed a name. The decision stands in `knowledge/decision-chat.md`, "The chat as an agent (#211)", section "Before it".

## What stands today

Read in the commands on 2026-12-17 (`src-tauri/src/commands/mod.rs`, 159 commands).

- **Separate traces, no common one.** Ways back exist one by one: `undo_filing`, `undo_correction`, `undo_link`, `undo_move`, `undo_party_change`, `undo_hand_change`, `undo_paid_by`, `undo_paid_outside`, `undismiss_hint`, `unassign_tax`. No table says what changed when and by whom.
- **No way back:** `recurring::not_recurring` ("ist keine wiederkehrende Zahlung"), `change_kind` and `change_kinds` ("Art ändern"), `orders::assign_order_invoice`. "Keine Umbuchung" is `undo_move` itself, and a move it undid cannot be made again. A booking given its own category cannot take its party's category again.
- **Verified in the code on 2026-12-17** (the claims of the inventory of the night, attachment of #211):
  - Confirmed: `set_party_category` (`parties/overview.rs`, and `choose_category` for the party) and `rename_party` overwrite the old value, `set_depot_value` overwrites it (`depot.rs`), and `rename_document` loses an own name (`naming.rs`).
  - Wrong in number: not six but these answered "ok" when nothing changed. Five dropped the `bool` the core returned: `undo_link`, `undo_move`, `undo_paid_by`, `undo_paid_outside`, `undo_filing`. The others never asked: `not_recurring`, `undismiss_hint`, `decline_depot_deposit`, `ask_depot_deposit_again`, `rename_party`, `rename_account`, `rename_category`, `set_opening_balance`, `rename_document`, `unassign_tax`, and `change_kind` / `change_kinds` to the same kind, which also ran the checks again.
  - "No way back" holds for `not_recurring`, `change_kind(s)` and `assign_order_invoice`, and also for `taxes::assign`, which overwrites.
  - "A move it undid cannot be made again" is only partly true: `move_to_hand_account` works again after `undo_move`, but a pair the rules made between two accounts with statements stays undone for good.
  - "A booking given its own category cannot take its party's category again" is confirmed.
  - Ways back that exist but are not whole: `undo_correction` loses an earlier value of the owner and leaves released links released; `undo_hand_change` drops `no_category` and the party; `undo_party_change` after a split leaves the new party; `undo_link` leaves the question answered; `unassign_tax` leaves the declined rule; `undismiss_hint` loses the earlier dismissal; `undo_move` after "Künftig immer" leaves the pairs the rule made. They stay as they are; "Rückgängig" of the log takes the change back whole.

## Required

1. **One log of changes** (a migration): one row per change with what it touched, before and after, the time, and who made it: the window, a rule of the app, or the chat on the owner's sentence, with that sentence. Each command that changes the archive writes its row in the same transaction.
2. **A way back for each action of the first stage** of `knowledge/decision-chat.md`, where it is missing: `not_recurring`, `change_kind`, `change_kinds`, `assign_order_invoice` and `taxes::assign`; a pair of the rules made again after "Keine Umbuchung"; a booking taking its party's category again; and the old value kept where a command overwrites it today (the name and category of a party, a depot value, an own name of a document).
3. **A way back restores the whole state**, every row the change touched, and is itself kept in the log.
4. **A command says whether it changed something.** "Nothing changed" is an answer of its own, never "ok".
5. **"Warum?"** at a booking or a document names its last change, when and by whom.

## Done when

- [x] The three claims "to be verified" are checked in the code, and the list of 2 is corrected to what was found. ("What stands today" and Required 2 above.)
- [x] For each action of the first stage a test on an invented archive: change, take back, and every table equal to before, compared row by row. (`changes::first_stage_tests`, 23 tests with `testing::every_row`.)
- [x] A test that a failing change writes no row of the log, and a failing log row undoes the change. (`changes::tests::a_failing_change_writes_no_row_of_the_log`, `a_failing_log_row_undoes_the_change`.)
- [x] A test for each command found answering "ok" without effect: it now says that nothing changed. (`changes::unchanged_tests`, 11 tests, and `commands::change::tests::with_change_answers_unchanged_as_its_own_kind`.)
- [x] A test of the migration on an archive of the version before. (`changes::tests::an_archive_of_version_48_keeps_its_rows_and_gains_the_log`.)
- [x] `knowledge/decision-data-model.md` says what the log holds and who writes it, and `knowledge/decision-checks.md` what "Rückgängig" covers now. ("The log of changes (#215)" and "Rückgängig for every change (#215)".)
- [x] The check passes: `node scripts/check.mjs`.

## Out of scope

- The chat changing anything: #216.
- The list "Vom Chat geändert" in the settings: #217.
- Restoring a deleted document or emptying the Papierkorb: the chat never deletes (`knowledge/decision-chat.md`).
