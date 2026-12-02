# #162 A mail round does no work it does not need

**Goal:** A round through a year of the owner's mail ends within its time, and one mail the model cannot answer no longer stops the round for every mail after it.
**Requirements**: FA-95, FA-35, FA-19 · **Depends on**: #161

The causes below were read in the code on 2026-12-02. Which of them costs the most time is settled by #161; this issue takes the ones its numbers confirm and names the others as decided against.

## Required

1. **One failed answer stops one mail.** Today a mail whose call of the model fails or runs 180 s ends the round, and every later mail waits 15 minutes (`mail/round.rs`, `break 'round`). Then the mail waits alone and the round goes on; after the model failed three rounds in a row for the same mail, it is kept with its reason instead of asked again.
2. **A job that always runs out of time ends.** An intake job whose call of the model ran out of time three times goes to Prüfen with the values code read, instead of being held for ever at 180 s each time (`intake/mod.rs`, `MODEL_REST`).
3. **Fetched whole only what can be an invoice.** A mail is fetched whole when it has a part that is a PDF or XML, or an invoice word in its subject, or comes from PayPal or Amazon. A mail with only pictures in its HTML and a broad word ("order", "payment", "zahlung") in its subject is judged by its head and text part first (`BODY.PEEK[TEXT]` limited), not by its whole body.
4. **The model stays loaded through a round.** `KEEP_ALIVE` of "1m" unloads the model between rounds, so each round loads it again. While a round or the intake has work the model is kept; after it the 1 minute holds, so the GPU is free soon as decided (`ollama.rs`). To verify: how Ollama treats `keep_alive` sent per request, its API documentation.
5. **The check does not hold the lock over the whole archive.** `parties::assign` and `links::find` after each filed document run once per batch of filed documents (or on the reading connection to find, the lock only to write), so the mail round does not wait for them. Only if #161 shows the lock as a cost.

## Done when

- [x] Tests against the fake IMAP server, failing on the code before: a mail whose model call fails does not stop the round, the later mails are looked at; a mail with only a picture is not fetched whole.
- [x] A test of the intake: a job that ran out of time three times stands in Prüfen.
- [ ] On the owner's machine a round over the same span, measured with the lines of #161: the time per mail before and after, written in `decision-mail.md`.
- [x] The check passes (2026-12-02, on main with #159, #160, #161, #163 and #164: 756 files, 0 errors; cargo test 504 passed, 5 ignored, plus 3; vitest 303). The six new tests pass.

## Status on 2026-12-02: built, measurement open

Built are 1 to 4, which are faults whatever the numbers of #161 say. No box is ticked: the tests are written and were not run in the session that built them, the coordinating session runs them and the check.

- 1: `mail::round::tests::a_mail_the_model_fails_on_waits_alone_and_the_round_goes_on` and `while_the_model_is_away_the_rest_waits_and_no_mail_counts_as_failed`. A model that is not there (Ollama out of reach, the model not installed, a busy server) is no failure of one mail: then the rest waits as before, since a round that fetched every mail whole to find the model gone each time would do work it does not need.
- 2: `intake::tests::a_job_the_model_ran_out_of_time_on_three_times_goes_to_pruefen`.
- 3: `mail::round::tests::a_mail_with_only_a_picture_is_not_fetched_whole`. The parts of a mail come from `BODYSTRUCTURE`, asked for with the heads, so no extra round trip tells whether a mail has a PDF or XML part.
- 4: `ollama::tests::at_work_the_model_is_kept_and_gets_its_short_time_back_when_the_work_ends`. What Ollama's documentation says on `keep_alive` stands in `knowledge/decision-model.md`. Not verified against a running Ollama: no model was loaded for this work.
- 5 waits for the numbers of #161 and is not built: it is built only if the log shows the lock as a cost (`lock.wait`, `mail.lock`, `check.parties`, `check.links`).
- Open: the measurement on the owner's machine before and after, and the check.

## Out of scope

- A second connection to IMAP or reading mailboxes at once, decided against unless #161 shows the fetch as the cost.
- A smaller or other model, belongs to `decision-model.md` and its measurements.
