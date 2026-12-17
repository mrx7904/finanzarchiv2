# #215 Every change is kept and can be taken back whole

**Goal:** Every change to the archive is kept with before, after, time and who made it, and every action the chat will be given can be taken back whole, from the window as well.
**Requirements**: FA-112 · **Depends on**: none

Cut from #211 on 2026-12-17 as its groundwork. It pays off without the agent: today a change made by mistake in the window cannot always be taken back, and nobody can tell who changed a name. The decision stands in `knowledge/decision-chat.md`, "The chat as an agent (#211)", section "Before it".

## What stands today

Read in the commands on 2026-12-17 (`src-tauri/src/commands/mod.rs`, 159 commands).

- **Separate traces, no common one.** Ways back exist one by one: `undo_filing`, `undo_correction`, `undo_link`, `undo_move`, `undo_party_change`, `undo_hand_change`, `undo_paid_by`, `undo_paid_outside`, `undismiss_hint`, `unassign_tax`. No table says what changed when and by whom.
- **No way back:** `recurring::not_recurring` ("ist keine wiederkehrende Zahlung"), `change_kind` and `change_kinds` ("Art ändern"), `orders::assign_order_invoice`. "Keine Umbuchung" is `undo_move` itself, and a move it undid cannot be made again. A booking given its own category cannot take its party's category again.
- **To be verified at the start**, found in the inventory of the night of 2026-12-17 (attachment of #211) and not each run: that `set_party_category`, `rename_party` and `set_depot_value` overwrite the old value, that an own name of a document is lost by `rename_document`, and that six commands answer "ok" when nothing changed.

## Required

1. **One log of changes** (a migration): one row per change with what it touched, before and after, the time, and who made it: the window, a rule of the app, or the chat on the owner's sentence, with that sentence. Each command that changes the archive writes its row in the same transaction.
2. **A way back for each action of the first stage** of `knowledge/decision-chat.md`, where it is missing: the four above, a move made again, a booking taking its party's category again, and the old value kept where a command overwrites it today.
3. **A way back restores the whole state**, every row the change touched, and is itself kept in the log.
4. **A command says whether it changed something.** "Nothing changed" is an answer of its own, never "ok".
5. **"Warum?"** at a booking or a document names its last change, when and by whom.

## Done when

- [ ] The three claims "to be verified" are checked in the code, and the list of 2 is corrected to what was found.
- [ ] For each action of the first stage a test on an invented archive: change, take back, and every table equal to before, compared row by row.
- [ ] A test that a failing change writes no row of the log, and a failing log row undoes the change.
- [ ] A test for each command found answering "ok" without effect: it now says that nothing changed.
- [ ] A test of the migration on an archive of the version before.
- [ ] `knowledge/decision-data-model.md` says what the log holds and who writes it, and `knowledge/decision-checks.md` what "Rückgängig" covers now.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- The chat changing anything: #216.
- The list "Vom Chat geändert" in the settings: #217.
- Restoring a deleted document or emptying the Papierkorb: the chat never deletes (`knowledge/decision-chat.md`).
