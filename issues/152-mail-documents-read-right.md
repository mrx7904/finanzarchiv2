# #152 What comes by mail is read right

**Goal:** The invoices and receipts the first round through the owner's mailboxes brought are read as they are printed, so they are filed by themselves instead of waiting, a round that runs out of time goes on where it stopped, and "Prüfen" shows the mail it asks about.
**Requirements**: FA-14, FA-16, FA-19, FA-21, FA-22, FA-35 · **Depends on**: #31, #142

Found on 2026-12-02 in the owner's running app, at the owner's word ("wenn das lesen gleich durch ist in der laufenden App, prüfe bitte mal die Probleme, die dabei auftreten"). The archive was read only. Of 1,248 mails of one mailbox in 20 minutes, 137 were taken and 51 of their 140 documents waited in "Prüfen". The first 13 of them were traced one by one. Each cause below was traced to its line of code. The figures and shapes here are invented and only keep the form of what was found.

## Required

1. **A gross label split over two lines.** "Gesamtsumme 40,00 €" above "(Netto):" and a later "Gesamtsumme: 47,60 €": when the strongest gross label stands on several lines, the amount that is another one of them plus the VAT read is the gross. Today the first one wins, the net.
2. **A weak gross label on the line of the tax.** "Umsatzsteuer (Gesamt) 3,80 €" is the tax, not the gross. A weak label ("gesamt", "summe", "total", "betrag") never counts on a line that names the tax or the net by any of their labels. Today "umsatzsteuer" and "mehrwertsteuer" were not among the words that bar it.
3. **The tax of a line with several amounts.** "Im Gesamtbetrag enthaltene MwSt. 8,00 € (19%), Nettobetrag 42,10 €" and "Umsatzsteuer zzgl. 3,80 € von 20,00 €": the tax is the amount after its label, before the label of another value, and never the base after "von". Today the last amount of the line wins.
4. **The tax table of a till receipt.** "Steuer % Netto Steuer Brutto" with a row per rate and a row "Gesamtbetrag 37,00 3,10 40,10": the total row gives net, tax and gross by the columns of the head. With several rates there is no one rate.
5. **A gross above "Einschließlich Mehrwertsteuer".** A mail that prints the price alone on its line and below it "Einschließlich Mehrwertsteuer in Höhe von 19 % 1,60 €" names that price as the gross, when no label of the gross stands anywhere.
6. **Amounts in English print.** "€2.75", "EUR 1,234.50", "2.75 €" with the euro beside it are read on a document, so an English receipt is read by code and by the model. A dot with exactly two figures after it and the euro beside it can be no German thousands. A bare "2.75" stays refused, and so does any amount the owner types (`Cents::parse_de`). "Amount paid" is a label of the gross.
7. **Terms are no invoice.** A PDF whose title names "Allgemeine Geschäftsbedingungen" or "Widerrufsbelehrung" is a contract paper, even though its text says "Rechnungsbetrag" and "Umsatzsteuer". An invoice read before is classified again once.
8. **No tax where none is printed.** A tax or a net only the model read, on a document whose text names no tax at all (no "Steuer", "MwSt", "USt", "VAT", "Tax"), is not taken for the sum. A net of zero beside a gross that is not zero ("Zwischensumme 0,00 €") is no net. The rate a tax is checked against comes from the reader of that tax, so a rate of one line of a table of rates never judges the total tax.
9. **The model's quote with its line number.** The model sometimes copies "173: " from the numbered text into its value. A value that starts with the number of the line it names is taken without that prefix.
10. **Read again.** The version of the readers goes up, so every document is read again at the next start and a waiting one is checked again.
11. **A round cut by its time goes on.** The first round through a year of mail needs longer than the 20 minutes a mailbox may take (#142): seen on 2026-12-02, the round stopped after 20 minutes at the ninth of twelve months, the mailbox showed "imap.gmail.com antwortet nicht." with a red dot, and its place was still the start, since it was kept only at the end. The place is kept after each batch of 50, and a round cut after it got on is no problem: it says nothing, and the next round goes on from there. A round that got nowhere in 20 minutes stays a problem.
12. **"Prüfen" shows a mail.** A question about a mail kept as its text showed an image of its page, which a mail has not (38 failed loads in the log of 2026-12-02). It shows the head and text of the mail, as Dokumente does.

## Not required

- The model filling `iban` with what is no IBAN (an account number, a bank, a city, "••1234"). It is a finding of a field that decides nothing and stays visible under "Warum?".
- A gross the model gives that differs from the code's: it waits, two readers disagree.

## Done when

- [x] Each of 1 to 9, 11 and 12 has a test with invented values of the shape found, failing on the code before.
- [x] The readers' version is raised.
- [x] `decision-reading.md`, `decision-checks.md` and `decision-mail.md` carry the change, the requirements their sentence.
- [x] The check passes.

## Evidence

Built, 2026-12-02.

- The eleven tests of 1 to 9 were run on the code of `main` with only the tests added: 11 of 11 failed; on the new code 11 of 11 pass. The tests of 11 (`mail::round::tests::a_round_keeps_where_it_is_after_each_batch`, places 50, 100, 120 of 120 mails) and 12 (`review::tests::a_mail_kept_as_its_text_is_asked_about_with_its_text`) need what this change adds and do not build on the code before.
- On a copy of the owner's archive after the round (`measure --reader checks --archive <copy> --model gemma4:e2b-it-qat`, the model the app used, 373 s, counts only): every document read again with version 11. Documents from mail waiting 51 before, 31 after; filed 87 before, 107 after. Of the 13 traced, 11 are filed, each with the values its lines print, and the terms are a contract paper. The two that wait are subscription mails where code now reads the gross and the model another amount: they wait for the owner, as two readers that disagree should.
- The 31 that wait now, by their first failed check: readers that disagree on the gross (12), no gross found (6), a sum that does not add up (6), an unclear kind (4), a gross that does not stand in the text (3). They were not traced one by one.
- Not verified against Gmail: a round cut by its time after it got on. The batch places are tested against the fake server, the cut itself (`ROUND_LIMIT`) is not.
