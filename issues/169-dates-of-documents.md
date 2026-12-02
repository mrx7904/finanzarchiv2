# #169 A document's date is plausible or asked

**Goal:** No invoice or receipt carries a date that cannot be its own, such as a year twenty years before it arrived, and a document without a date is asked for it.
**Requirements**: FA-16, FA-22 · **Depends on**: #152, #155, #163

The owner on 2026-12-02, with a screenshot of Dokumente: "Das Datum der Dokumente ist oft falsch", asked which: "wie im Screenshot, z.B. das Datum von 2006, Rechnungen und Belege".

## What a read-only copy of the archive showed (counts only)

- Of 270 documents from mail, 265 carry a date at most 2 days from the day their mail came, 4 carry none, 1 is 20 years off.
- Every date read stands in the text of its document. Where a document labels its invoice date, the date read is that one (16 of 16).
- The one 20 years off: a PDF whose text layer is split inside the date ("17.7.06.2026" for the 17th of June 2026). The model read it as a day of 2006. Nothing checks that a date can be the document's, so it stands in the name, the list and the open invoices ("not expected", older than every statement).
- 13 documents have no date at all (contracts, a delivery note, receipts and invoices of mail), shown without a date in the list.

## Required

1. **A plausible date.** A date of an invoice or receipt is plausible when it lies between 3 years before and 3 days after the day its mail came. A document not taken from a mail is not checked: the day it was taken in says nothing of its date, the owner takes in the papers of years at once. The core checks every date read, by code or by the model, and never files a document with an implausible one by itself: it goes to Prüfen with the reason "Datum unplausibel" and the question "Welches Datum hat das Dokument von …?" (the date question of #163), the dates found in its text near a date word and the day of its mail offered first. The owner's answer is a correction and stays.
2. **A date split inside its text layer.** The code reader mends a date the text layer split, as `readers::mend` mends words (#155): a token of the form day, a stray digit, month and year ("17.7.06.2026") is read as the day, month and year it can only be, and only when exactly one such reading is plausible by 1.
3. **No date, asked.** Every filed invoice or receipt without a date is asked for it in Prüfen (#163 Required 5), and so is every contract and delivery note without one, with the day its mail came offered first. "Ohne Datum" stays possible.
4. **Read again.** The documents already filed are checked once by 1 at the next start (as `readers::read_outdated` does), so the date of 2006 and the 13 without a date stand in Prüfen afterwards.

## Built (2026-12-02, unverified: tests and check not run yet)

- 1: the check `check:date` and the group "Datum unplausibel" with the dates offered (`checks::date_check`, `dates::candidates`).
- 2: `dates::mend_split` in `readers::lines_of`.
- 3: `dates::undated` asks contracts and delivery notes too, the day of the mail offered first.
- 4: `dates::recheck_once` at the start, without reading every document again. `READERS_VERSION` is not raised.
- Tests: `src-tauri/src/dates/tests.rs`. The rules stand in `knowledge/decision-reading.md`, "Plausible dates (#169)".

## Done when

- [x] Tests with invented documents, failing on the code before: a model date 20 years before the mail goes to Prüfen with the reason and the right candidate first; "17.7.06.2026" is read as the 17th of June 2026; a contract without a date is asked; a plausible date files as before.
- [x] On a copy of the owner's archive after the build: the documents with an implausible date and those without one, before and after, counts only, in `decision-reading.md`.
- [x] The check passes (2026-12-02: 775 files, 0 errors; cargo test 544 passed, 5 ignored, plus 3; vitest 354). The six tests of `dates::tests` pass.

## Out of scope

- Statements and payslips: their period comes from their own readers (#20, #13) and was not found wrong.
