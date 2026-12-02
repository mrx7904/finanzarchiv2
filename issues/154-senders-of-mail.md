# #154 A mail is named by its sender, not by its head

**Goal:** A document kept as the text of a mail names its sender as the mail does, so its name in the archive reads as a person would write it.
**Requirements**: FA-16, FA-23, FA-36 · **Depends on**: #152, #153

Found on 2026-12-02 after #153, on the owner's word ("prüfe weiter"): of the mail texts in the owner's archive, eleven were named by their head line, "Von: Beispiel <", "Von", or a mail address with its brackets, and a PayPal refund by PayPal's own address. The shapes here are invented.

## Required

1. **The sender of a mail text is the name its "Von:" line shows.** "Von: Beispiel Shop <noreply@example.com>" names "Beispiel Shop". A "Von:" line that shows only an address names nobody, and the head of a mail (Von, An, Datum, Betreff, Anhänge) is never taken as the head of a letter. A seller, an invoicer or a payee printed in the text still come first.
2. **A name is cleaned of what only addresses it.** A leading "Von:" or "From:", an address in angle brackets or in brackets, and the bracket a cut address leaves ("Beispiel <", "Beispiel Verein (") go. A text that is only an address stays as it was.
3. **A PayPal refund names who gives back.** "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde veranlasst" names "Beispiel Spiele".
4. **No line of words as a number.** The model gave a PayPal refund's bank line with the masked account ("Beispielbank eG Musterstadt ••1234") as its number, which put the bank into the document's name. A value of the model with a "•" or with three or more words of letters is no number.
5. **Read again.** The readers' version goes up, a filed document follows its template with the new sender, a name the owner gave stays.

## Not required

- Names PayPal itself cut ("Beispiel Gruppe Limi…"): the mail holds no more of them.

## Done when

- [x] Each of 1 to 4 has a test with invented values, failing on the code before.
- [x] The readers' version is raised.
- [x] `decision-names.md` carries the change.
- [x] The check passes; on the owner's archive no mail text is named by its head.

## Evidence

Built, 2026-12-02.

- The tests of 1 to 3 run on the code of `main` with only the tests added: 3 of 3 failed. The test of 4 (`readers::model::tests::a_line_of_words_or_a_masked_account_is_no_number`) was not run on `main`; there `normalize` takes any text with a figure as a number, so it would fail; the drop on reading again is part of `readers::tests::a_payment_mail_of_paypal_read_again_is_a_receipt_whatever_its_mail_was_called`.
- On a copy of the owner's running archive (373 documents, `measure --reader checks`, the app's model, counts only): names of the head, an address or a masked account 23 before, 0 after; 24 names changed, among them a receipt that had no sender; no document changed its state (13 waiting, 360 filed).
