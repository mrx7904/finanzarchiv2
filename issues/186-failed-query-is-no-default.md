# #186 A query that fails is told, never read as the default

**Goal:** Where the core asks the archive whether a document is a mail, which model the owner chose and whether the owner reads without a model, a query that fails is handed on as an error and is no longer read as "no", "the default model" and "off".
**Requirements**: FA-15, FA-19 · **Depends on**: #174

Found by #174 on 2026-12-05 while the core that reads a document was read against `knowledge/decision-clean-code.md` (rule E1: an error is handled or handed on). #174 changes nothing the app does, so the three places stayed as they were and are named here.

## Required

1. **Whether a document is a mail.** `readers_of` in `src-tauri/src/readers/run.rs` asks `is_mail(..).unwrap_or(false)`. A query that fails makes a mail of PayPal be read by the reader of invoices. `receipt_of_paypal` in the same file asks the same question and hands the error on with `?`. Both hand it on.
2. **The model the owner chose.** `configured` in `src-tauri/src/readers/model/settings.rs` reads the setting with `.ok()`: a query that fails gives the default model, and the documents are read by another model than the one the owner set. The setting that is not there is the default as before (`QueryReturnedNoRows` through `.optional()`), every other error is handed on.
3. **"Ohne Modell lesen".** `without_model` in the same file reads the setting with `is_ok_and`: a query that fails reads as "off", and the model is asked although the owner switched it off. As in 2.
4. **The callers say it.** The intake (`src-tauri/src/intake/mod.rs`), the start (`src-tauri/src/lib.rs`) and the settings (`src-tauri/src/commands/settings.rs`) hand the error on the way they hand on any other error of the archive: the job waits with its reason, the command answers with its failure.

## Done when

- [x] A test per place closes or breaks the table the query reads (for example by dropping `settings` in a test archive) and expects an error, where today it gets the default. The three tests fail on the commit before the fix.
  - Whether a document is a mail: `readers::run::tests::a_question_whether_a_document_is_a_mail_that_fails_is_an_error_not_no` renames `documents.file_type` in a test archive. The model: `readers::model::tests::a_chosen_model_that_cannot_be_read_is_an_error_not_the_default`. "Ohne Modell lesen": `readers::model::tests::reading_without_a_model_that_cannot_be_read_is_an_error_not_off`. Both drop `settings`.
  - Before the fix the three do not compile, since `readers_of`, `configured` and `without_model` gave a bare value and the tests ask for a `Result`. They were not run on the commit before, since the tests of a session of the chain run once, at its end.
- [x] `grep -n "unwrap_or(false)\|\.ok()\|is_ok_and" src-tauri/src/readers/run.rs src-tauri/src/readers/model/settings.rs` shows no query of the archive. It shows one line, `settings.rs:32`, where `default_model` reads the memory of the computer through `sysinfo`.
- [x] A setting that is not there still gives the default model and "off", proved by the tests that stand today. `commands::settings::tests` proves the default model after the choice of the default deleted the setting. "Off" was proved only on the way, by the jobs of `intake::tests` that wait for a model, so `readers::model::tests::a_setting_that_is_not_there_gives_the_default_model_and_reading_with_it` says both in one place.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (485 files, 0 errors) and `npm test` (50 files, 376 tests) passed. `cargo test`: 582 passed, 2 failed, 5 ignored. The two were confirmed by name. `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone` fails as root by nature and passed as uid 65534. `intake::tests::the_process_killed_at_random_moments_loses_nothing` found 199 of 200 jobs filed or waiting once and passed alone (11 kills, 12 starts). The change reaches no stage that fails a job or takes a file for known, so this reads as a flake of the kill at a random moment, named in the pull request.

## How it was settled

- `readers_of` asks `is_mail(..)?` and gives a `Result`, so `read_document` hands the error on, as `receipt_of_paypal` did.
- `configured` and `without_model` read through one `setting`, which takes the setting that is not there as `None` (`.optional()`) and hands every other error on.
- The intake: `Step::reads_without_model` reads through `with_archive`, so a failure stops the job as `Stopped::Database`, it keeps its stage and the intake rests. The command `model_status` answers with its failure (`CommandError::internal`).
- The start: `Settings::of` in `lib.rs`. A model that cannot be read starts no part on the archive, as for an archive that is not open, and the log says why. This needed a choice the issue did not make: starting with the default model would read with a model the owner did not choose, starting without one would read every document as "Ohne Modell lesen". Taken on the owner's behalf from rule E1 and from "While no model answers, a document waits" of `knowledge/decision-checks.md`, written down in `knowledge/decision-model.md`, "A setting that cannot be read is no default".
- Seen and left, since #175 to #179 own them: `intake::jobs::workers` reads its setting with `.ok()` and `commands::settings::model_settings` counts the waiting jobs with `unwrap_or(0)`.

## Out of scope

- Other places of the core where an error is dropped: they are read by #175, #176, #177, #178 and #179, each of which names what it finds.
- The rules themselves: #173.
