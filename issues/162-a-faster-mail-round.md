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

- [ ] Tests against the fake IMAP server, failing on the code before: a mail whose model call fails does not stop the round, the later mails are looked at; a mail with only a picture is not fetched whole.
- [ ] A test of the intake: a job that ran out of time three times stands in Prüfen.
- [ ] On the owner's machine a round over the same span, measured with the lines of #161: the time per mail before and after, written in `decision-mail.md`.
- [ ] The check passes.

## Out of scope

- A second connection to IMAP or reading mailboxes at once, decided against unless #161 shows the fetch as the cost.
- A smaller or other model, belongs to `decision-model.md` and its measurements.
