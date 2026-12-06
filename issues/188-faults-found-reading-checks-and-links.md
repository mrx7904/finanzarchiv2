# #188 The faults found while the checks and the links were read are settled

**Goal:** Every place of the checks, of "Prüfen" and of the links where #176 found wrong or doubtful behaviour is either proved right by a test or fixed, so that the owner's day counts, a refusal says why and no job is made that cannot run.
**Requirements**: FA-21, FA-22, FA-29, FA-36, FA-97 · **Depends on**: #176

Found by #176 on 2026-12-06 while the core of checks, review and links was read against `knowledge/decision-clean-code.md`. #176 changes nothing the app does, so every place stayed as it was and is named here. Each was seen in the code. None was run against real data, so each begins with a test that shows whether it is a fault.

## Required

1. **The day an invoice is old from.** `Run::today` in `src-tauri/src/links/run.rs` takes the day of UTC from the moment of the run. `knowledge/conventions.md`, "The owner's day", wants the owner's local day (`days::local_today`). Between midnight and one or two in the night an invoice without a means of payment is asked against the settlements of a credit card a day late (`parameters::OLD_AFTER`).
2. **A refusal that says why.** `Answered::paid_by` in `src-tauri/src/review/answers.rs` answers every refusal of `paid_by::mark` as `Refused::Mismatch`. The owner reads "Diese Antwort passt nicht zu der Frage." where `mark` said that the invoice is paid already, that the party is no private person or that a transfer no longer fits.
3. **A job without a path.** `checks::requeue_unchecked` in `src-tauri/src/checks/again.rs` writes a job at the stage `read` with an empty path when `documents::stored_of` knows no file of the document. Whether that job can run, or fails at once and shows in the queue, is to be proved.
4. **Two lists of the German names of a field.** `checks::field_label` and `field_label` in `src-tauri/src/review.rs` name the same fields. The second knows fewer and answers "Wert" for a rate, a date, an invoice number and a month, so a group or a question of "Prüfen" about one of them would read "Wert fehlt". One list, or a test that shows no question is asked about those fields.
5. **A twin that cannot go.** `payments::merge_twins` in `src-tauri/src/payments.rs` drops the error of `documents::delete`. The twin stays a document of its own, is not counted and nothing is written to the log.

## Done when

- [ ] Each of the five points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
- [ ] A point the test proves a fault is fixed, and its test fails on the commit before the fix.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The faults of #186 and #187, which #174 and #175 found.
- Faults of the other sections: #177 to #184 each name what they find.
- The rules themselves: #173.
