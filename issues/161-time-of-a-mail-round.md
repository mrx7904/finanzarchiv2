# #161 Where the time of a mail round goes is measured

**Goal:** For one round through the owner's mailbox the log says how long each step took and how often it ran, and Prüfen's reasons are counted after it, so #162 changes what costs the time and not what looks slow.
**Requirements**: FA-95, FA-35, FA-70 · **Depends on**: #31, #70, #152

The owner on 2026-12-02: "Prüfe, was beim Einlesen der Mails so lange dauert und was in Prüfen landet." Measured before changed (`decision-model.md`): the archive was emptied on 2026-12-02 and is read anew, which is the round to measure.

## What the code does today (read on 2026-12-02)

- A round runs every 15 minutes on one IMAP connection, at most 20 minutes per mailbox (`mail/reader.rs`, `EVERY`, `ROUND_LIMIT`). It lists heads in batches of 50, then fetches every mail that passes the filter whole, one round trip each, in series (`mail/round.rs`).
- Every mail with a PDF or an invoice word gets one call of the model for its kind (`ask_kind`); PayPal is read by code. In the intake an invoice or receipt costs one more text call and a PDF often an image call of up to 3 pages (`intake/mod.rs`, `readers/image.rs`). All of them go through the one Ollama, together with the categories every 600 s and the chat.
- The check stage holds the archive's lock while `duplicate_of`, `parties::assign` and `links::find` run over the whole archive (`checks.rs`); the mail round waits for the same lock.
- Without the intake, `measure --reader mail` read about 0.2 s per mail; the app's round of #152 took about 1 s per mail (1,248 mails in 20 minutes, cut at month 9 of 12).
- Nothing logs a duration: `log::problem` takes only fixed texts.

## Required

1. **A timing line in the log.** `log::timing(&'static str, Duration)` with a fixed name of the step and a number, never a value of the archive (rule of `conventions.md`). Written for: a batch of heads, a whole fetch (with its bytes), `ask_kind`, each stage of an intake job, each call of the model (text or image and its pages), the wait for and the hold of the archive's lock when either is over 200 ms, `duplicate_of`, `parties::assign`, `links::find` and a snapshot.
2. **The sum of a round.** At its end one line: heads, whole fetches, calls of the model, mails taken, left out and waiting, and the time of the round.
3. **The measurement.** On the owner's machine the first rounds after the archive was emptied are read from the log: the share of the time of each step, the time per mail with and without the intake running, and how often the round waited for the model or the lock.
4. **What lands in Prüfen.** After those rounds the documents in Prüfen are counted by reason (UNDONE, KIND, BALANCE, PRESENT, SOURCE, AGREE, SUM, DUPLICATE, LINK) and by source (mail, folder), counts only.

## Done when

- [x] A test proves a timing line holds no text but its fixed name and a number.
- [ ] The log of the owner's rounds is evaluated and the table of 3 and 4 stands in `knowledge/decision-mail.md`, section "Measured on …", with counts and times only.
- [ ] #162 and #163 are confirmed or changed by what the numbers show, written in their files.
- [x] The check passes (2026-12-02, on main with #159, #160, #163 and #164; counts in the commit).

## Status on 2026-12-02: built, measurement open

Built are 1 and 2 and the two readers that make 3 and 4 a matter of two commands. No box is ticked: the tests are written and were not run in the session that built them, the coordinating session runs them and the check.

- The lines: `<time> timing <step> ms=<n> <name>=<n> …` through `log::timing` and `log::timing_of`, the steps listed in `knowledge/decision-mail.md`, "The time of a round in the log". The sum of a round is the line `mail.round`.
- The test of the first box is `log::tests::a_timing_line_holds_its_fixed_name_and_numbers_and_no_other_text`.
- 3, after the owner's rounds ran on the installed build: `npm run measure -- --reader timing --log "<folder of the archive>/finanzarchiv.log"`. It reads `finanzarchiv.log.1` beside it first, prints the sums as JSON and writes them to `measurements/private/mail-timing.json`.
- 4, on a copy of the archive: `npm run measure -- --reader waiting --archive "<copy of finanzarchiv.db>"`, written to `measurements/private/review-waiting.json`.
- Open: the measurement itself (no mail round was run and the owner's archive was not read by the agent), the table in `decision-mail.md`, and with it the word on #162 and #163.

## Out of scope

- Making the round faster, belongs to #162.
- Changing what is linked or asked, belongs to #163.
