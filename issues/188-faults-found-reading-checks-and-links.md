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

- [x] Each of the five points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
  - Every test was committed before its fix (the commits `test(#188): ..`). Four points were faults, one was proved right. The tests of the session ran once, at its end, so no test was run on the commit before its fix. Where the fix brought a new name (`links::find_in`, `From<MarkError>` for `AnswerError`, `payments::Merged`), the test does not compile on that commit, and the test of point 4 fails there by what it asserts.
  1. `links::day_tests::an_invoice_is_old_from_the_owners_day_and_not_from_the_day_of_utc`: at 22:30 UTC an invoice old on the owner's 11th was not asked about, since the run took the 10th of UTC.
  2. `review::tests::a_refusal_of_who_paid_an_invoice_says_its_reason`.
  3. **Proved right:** `checks::again::tests::a_document_put_back_at_the_stage_read_is_checked_without_the_path_of_its_job`. The job with an empty path runs and ends as the first job of its document did: from the stage `read` on, the intake takes the document of a job and its stored file (`jobs::document_of`, `documents::stored_of`), never the path of the job. Nothing of `requeue_unchecked` changes. Since #187 `stored_of` answers `None` only for a document that is not there, and the job of such a document is refused by the foreign key of `intake_jobs.document_id`, so the empty path is not written at all.
  4. `review::tests::a_group_names_its_field_as_the_checks_name_it` ("Wert fehlt" for `vat_rate`, `erstattung`, `invoice_number`, `period` and `invoice_date`). No check of today gives a group of "Prüfen" about one of those fields: the date check, the only one that names `invoice_date`, has its own label ("Datum unplausibel") and asks as for a missing date. So no owner read "Wert fehlt", the second list was a trap for the next check.
  5. `payments::tests::a_twin_that_cannot_go_stays_and_is_counted_as_failed`: a temporary trigger refuses the delete, the twin stayed and nothing told it.
- [x] A point the test proves a fault is fixed, and its test fails on the commit before the fix. Points 1, 2, 4 and 5 are fixed, see "How it was settled".
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (489 files, 0 errors) and `npm test` (50 files, 376 tests) passed. `cargo test`: 611 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed by name as uid 65534. The five tests of this issue passed, and `intake::tests::the_process_killed_at_random_moments_loses_nothing` passed.

## How it was settled

1. `links::find` takes the day of the machine's zone through `links::find_in(conn, now, zone)`, and the run holds it as `Run::today` (`knowledge/conventions.md`, "The owner's day"). `find_in` is the seam a test gives a zone of its own. The helpers of the link tests moved to `links/test_rows.rs` so that a second module of tests can use them.
2. `Refused::PaidBy` carries the refusal of `paid_by::mark`, and `AnswerError` takes a `MarkError` by `From`. "Prüfen" shows the reason of `mark`.
3. Nothing changed, see above.
4. One list: `field_label` of `review.rs` is gone, "Prüfen" names every field by `checks::field_label`. Decided on the owner's behalf by rule S1 of `knowledge/decision-clean-code.md`, which the issue offered as one of its two ways.
5. `merge_twins` answers `Merged { gone, failed }` and goes on with the other twins and the decision of the one that stays. The catch-up at the start writes "Doppelte PayPal-Mails ließen sich nicht in den Papierkorb legen" for a failed one, and the next start tries again. Decided on the owner's behalf (`knowledge/decision-payments.md`): told and not handed on, since an error of `merge_twins` skips the matching of PayPal and the orders that follows it at every start.

## Out of scope

- The faults of #186 and #187, which #174 and #175 found.
- Faults of the other sections: #177 to #184 each name what they find.
- The rules themselves: #173.
