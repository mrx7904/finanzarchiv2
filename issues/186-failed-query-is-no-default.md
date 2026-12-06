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

- [ ] A test per place closes or breaks the table the query reads (for example by dropping `settings` in a test archive) and expects an error, where today it gets the default. The three tests fail on the commit before the fix.
- [ ] `grep -n "unwrap_or(false)\|\.ok()\|is_ok_and" src-tauri/src/readers/run.rs src-tauri/src/readers/model/settings.rs` shows no query of the archive.
- [ ] A setting that is not there still gives the default model and "off", proved by the tests that stand today.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- Other places of the core where an error is dropped: they are read by #175, #176, #177, #178 and #179, each of which names what it finds.
- The rules themselves: #173.
