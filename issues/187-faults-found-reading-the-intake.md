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

- [ ] Each of the eleven points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
- [ ] A point the test proves a fault is fixed, and its test fails on the commit before the fix.
- [ ] No file of a watched folder and no mail is lost without a line of the log or a reason the owner sees: the tests of points 5 and 7 prove it.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The three faults of #186, which #174 found in the readers.
- Faults of the other sections: #176 to #184 each name what they find.
- The rules themselves: #173.
