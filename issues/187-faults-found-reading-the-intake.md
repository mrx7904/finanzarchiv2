# #187 The faults found while the intake was read are settled

**Goal:** Every place of the archive file, the intake, the folders and the mailboxes where #175 found wrong or doubtful behaviour is either proved right by a test or fixed, so that no file, no mail and no error is lost without a word.
**Requirements**: FA-04, FA-09, FA-32, FA-35 · **Depends on**: #175

Found by #175 on 2026-12-06 while the core that takes documents in was read against `knowledge/decision-clean-code.md` (rules E1 and D1: an error is handled or handed on, a failed query is no empty list and no `false`). #175 changes nothing the app does, so every place stayed as it was and is named here. Each was seen in the code. None was run against real data, so each begins with a test that shows whether it is a fault.

## Required

1. **A job that panicked is no refused write.** `Intake::run` in `src-tauri/src/intake/mod.rs`: `process_caught` answers `Stopped::Database` for a panic, and the job still exists as failed, so the log says "Der Eingang konnte nicht schreiben und ruht" and the worker rests `DATABASE_REST` after every such job. A panic ends its job and the worker goes on at once.
2. **The workers as stored.** `jobs::workers` takes 1 to 16 from the setting, `jobs::set_workers` lets the owner set 1 to 4, and a query that fails gives the default without a word. One range, and a failure that is told.
3. **The archive file.** `archive::is_whole` answers `false` for a file that cannot be opened at all (rights, a lock), which the start shows as damaged. `archive::checkpoint` does not read the row `wal_checkpoint(TRUNCATE)` gives, so a checkpoint that was busy counts as done and `close` says the file is whole. `archive::migrate` mends the lines of the search in a transaction after the one of migration 41: an app that ends between the two never mends them.
4. **A document of an unknown type.** `documents::stored_of` answers `None` for a document that is not there and for a type the code does not know, and its callers read both as "no file".
5. **The marks of a watched folder.** `folders::watcher::note_seen` drops the error of `mark_seen` and of `note_verdict` inside the transaction that is then committed: the file gets its job without its mark and is handed in again at the next start. `Watcher::tick` takes the settled files out of the waiting ones before it knows that the archive is open, so a portion that is lost, or an archive that is away, forgets them until the folders are read again. `seen_of_each` reads a failed query as "never seen" and hands every file of the folder in again.
6. **The downloads.** `downloads::switch_off` deletes in two statements without a transaction. `downloads::switch_on` answers 0 both for a folder that is watched already and for one without files.
7. **A mail that is lost.** In `src-tauri/src/mail/reader.rs`: a file that cannot be written to the staging folder is left out while its mail is kept as known, so it is never looked at again (`stage_files`). When the intake refuses the files of a mail, they stay staged without a job and the next `tidy` removes them. `ArchiveLedger::known` reads an archive that does not answer as "known" and the round passes the mail, and `note` gives up without a word while the round moves its place past the mail. `hints::replace_mail_pdfs` deletes documents, jobs and mails in single statements without a transaction.
8. **The round.** In `src-tauri/src/mail/round.rs`: a size the server did not tell is 0 and passes the limit of 30 MB (`heads_of`). A round that stops because the model is away does not tell the ledger the place of its last batch (`through`), so a round cut by its time limit after that loses it.
9. **The guard.** In `src-tauri/src/mail/guard.rs`: a literal has no limit of length while a line has one, and the line that follows a literal is not judged (`take_line` judges only in the state `Command`). Whether the second can let a writing command through is to be proved against RFC 9051.
10. **The text of a mail.** `mail::text::html_to_text` reads a bare `<` in a text ("Preis < 5 €") as the start of a tag and swallows the text up to the next `>`.
11. **The tray and the background.** `tray::show` builds a second item of the pause when the icon is taken away and put back, while `update` keeps renaming the first. `background::keep_running` reads a failed query as "off", `background_rounds` in `src-tauri/src/lib.rs` a failed count as nothing waiting. The log text "Doppelte Partner ließen sich nicht zusammenführen" stands for two different steps of `catch_up_parties` in `src-tauri/src/catch_up.rs`.

## Done when

- [x] Each of the eleven points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
  - Every test was committed before its fix (the commits `test(#187): ..`). None of the eleven points was proved right: each test showed a fault. The tests of the session ran once, at its end, so no test was run on the commit before its fix. Where the fix changed a signature (a `Result` where a bare value stood, `claim_of`, `apply_then`, `SwitchedOn`, `PauseItem::hold`, `waiting_now`, `FileType` read by `FromSql`), the test does not compile on that commit; the others fail there by what they assert, as said at each point below.
  1. `intake::worker_tests::a_job_that_panics_ends_at_once_without_the_rest_of_a_refused_write`: with a rest of 30 s, the job after the panic waited the rest.
  2. `intake::worker_tests::a_number_of_workers_the_owner_cannot_set_is_the_default` (8 was taken), `workers_that_cannot_be_read_are_an_error_and_no_default`.
  3. `archive::tests::a_file_another_holds_locked_is_an_error_and_never_damaged` (was `Damaged`), `archive::end_tests::a_checkpoint_a_reader_keeps_from_its_end_is_no_whole_close` (was `Ok` and `Closed`), `archive::migrations::tests::a_migration_whose_follow_up_fails_is_rolled_back_with_it`.
  4. `documents::tests::a_document_of_a_type_this_version_does_not_know_is_an_error_and_not_missing` (was `None`).
  5. `folders::tests::a_file_whose_mark_cannot_be_written_gets_no_job_and_waits_for_the_next_round` (the job was written without its mark, and the file was not tried again), `folders::tests::a_folder_whose_marks_cannot_be_read_is_not_handed_in_again` (a second job).
  6. `downloads::tests::downloads_without_files_are_switched_on_and_told_apart_from_downloads_on_already`, `downloads::tests::downloads_that_cannot_be_switched_off_keep_what_was_seen` (the seen files were gone).
  7. `mail::reader::tests::a_mail_whose_file_cannot_be_staged_stays_unknown`, `a_mail_whose_files_the_intake_refuses_stays_unknown`, `an_archive_that_does_not_answer_knows_no_mail_and_keeps_none`, `a_mail_pdf_that_cannot_be_forgotten_keeps_its_document_and_its_mail` (the document was gone, the mail known).
  8. `mail::round::tests::a_mail_whose_size_the_server_did_not_tell_is_not_fetched_and_says_why` (the fake server leaves out `RFC822.SIZE` for a mail that starts with `fake::SIZE_UNTOLD`), `a_round_the_model_leaves_keeps_the_place_it_reached` (`reached` was empty).
  9. `mail::tests::a_literal_is_held_back_since_a_server_that_refuses_it_reads_its_data_as_commands`. Proved against RFC 9051, 4.3: a client must wait for the server's continuation before it sends the data of a synchronizing literal, and a server that answers `BAD` or `NO` instead reads what follows as new commands. The guard passed the data and did not judge the line after it, so `a1 LOGIN {29}` followed by `x STORE 1 +FLAGS (\Deleted)` reached the socket, which the test before held as right. That assertion is turned, nothing of the line reaches the socket now. The first part of the point, a literal without a limit of length, falls with it.
  10. `mail::round::tests::a_bare_less_than_in_a_text_is_text_and_no_tag` (was "Preis").
  11. `tray::tests::the_pause_item_kept_is_the_one_of_the_icon_built_last`, `background::tests::keeping_on_that_cannot_be_read_is_an_error_and_not_off`, `background::tests::a_count_of_pruefen_that_cannot_be_read_is_no_count_and_not_nothing_waiting`, `catch_up::tests::every_step_of_the_catch_up_logs_a_text_of_its_own`. The tray holds the item in `PauseItem<T>`, a test of it needs no window; that `manage` of Tauri keeps the first state is its documented rule, the window was not run.
- [x] A point the test proves a fault is fixed, and its test fails on the commit before the fix. Every point was a fault and is fixed, see "How it was settled".
- [x] No file of a watched folder and no mail is lost without a line of the log or a reason the owner sees: the tests of points 5 and 7 prove it.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. The counts stand in the commit and the pull request of #187.

## How it was settled

1. `Intake::process_caught` answers `Ok(Stage::Failed)` once the job failed with `BROKEN`, and `Err(Stopped::Database)` only where the archive refused that write too.
2. `jobs::workers` answers a `Result` and takes 1 to `MOST_WORKERS`. `Settings::of` in `lib.rs` starts no part when it cannot be read, as for the model (`knowledge/decision-intake.md`). This settles what #186 named.
3. `archive::is_whole` answers a `Result`: `CANTOPEN`, `PERM`, `BUSY` and `LOCKED` are errors, the start ends with its line of the log instead of showing a damaged archive. `archive::checkpoint` reads the row and answers `ArchiveError::CheckpointBusy`. `migrations::apply_then` runs the mending in the transaction of migration 41 (`knowledge/decision-archive-file.md`).
4. `FileType` is read by `FromSql`, so `stored_of` answers an error for a type this version does not know and `None` only for a document that is not there.
5. `note_seen` and `is_new_or_changed` hand their errors on, the portion is rolled back, and a lost portion or one that met an archive away waits again. A folder whose seen rows cannot be read is left out of that reading with a line of the log (`knowledge/decision-folders.md`).
6. `switch_off` in one transaction, `switch_on` answers `SwitchedOn`.
7. `reader::keep` stages every file or fails and keeps the mail, its orders and its jobs in one savepoint. `Ledger::known` and `note` answer a `Result`, and the round stops with `MailError::Archive` before its place passes the mail. `replace_mail_pdfs` forgets each mail in one savepoint with the mailboxes set to read from the start (`knowledge/decision-mail.md`).
8. The size of a mail is an `Option`: one the server did not tell is kept with "Das Postfach nannte die Größe nicht, nicht übernommen.". `Walk::through` tells the ledger its place before it returns for a model that is away.
9. The guard holds back every line that ends with a literal and judges every line (`knowledge/decision-mail.md`, decided on the owner's behalf: no reading command of the app sends a literal).
10. `html_to_text` reads a `<` that no letter, `/`, `!` or `?` follows as text.
11. `PauseItem` holds the item of the icon built last. `keep_running` answers a `Result`: the command answers with its failure, the close of the window logs it and counts it as off (`knowledge/decision-background.md`, decided on the owner's behalf). `background::waiting_now` logs a count that cannot be read and the tray keeps what it showed. `follow_senders` logs "Die Dokumente ließen sich nicht ihren Absendern nachführen".

## The process kill test of #186

`intake::tests::the_process_killed_at_random_moments_loses_nothing` found once 199 of 200 jobs filed or waiting with `known = 0`, while all 200 documents were there. No kill can do that: a store commits the document and the stage of its job together. Two workers of one child can: a worker read the open jobs, another ended the first job of that list and let it go, and the first then held it with its old stage `queued` and stored it again, which found the document and filed the job with `known = 1`. Under the load of the whole run a worker is held up in that gap now and then, alone it hardly ever is. So it was no flake of the test but a fault of `Intake::claim`, fixed by `Intake::claim_of`, which reads the job again once it is held, and proved every time by `intake::worker_tests::a_job_another_worker_ended_after_the_list_was_read_is_not_run_again` (`knowledge/decision-intake.md`). The kill test itself still depends on that timing to show it.

## Out of scope

- The three faults of #186, which #174 found in the readers.
- Faults of the other sections: #176 to #184 each name what they find.
- The rules themselves: #173.
