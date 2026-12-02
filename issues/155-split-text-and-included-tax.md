# #155 A text layer split inside its words is read whole, a tax included without its rate adds up

**Goal:** The invoices and receipts whose PDF split the letters of their words, and the receipts that name a tax included without its rate, are read and checked like any other, so they no longer wait.
**Requirements**: FA-10, FA-14, FA-16, FA-21 · **Depends on**: #152, #153

Found on 2026-12-02 after the first round through the owner's second mailbox, on the owner's word ("lass dann bitte nochmal alle dokumente neu einlesen in der App, 81 noch in Prüfen sind", then "weiter"). Of the 81 in "Prüfen", 28 are questions which booking paid a document and 53 documents wait: 38 English invoices and receipts of one sender whose text layer reads "I nvoice  n u mber" and "€21 .42", 3 receipts that print "(enthält MwSt. in Höhe von 0,64 €)" without a rate, and the 12 of #154 that wait rightly. In the whole archive 41 documents have such a text layer. The shapes here are invented.

## Required

1. **A text layer split inside its words is mended for reading.** A document whose text holds at least ten lone small letters, one in twelve of its words or more, is split: its words are parted by two spaces or more, and a single space inside a part is a break inside a word. A part is joined again where the next piece is a lone letter, starts with a small letter or with ".", ",", "%", ")", "-", where the piece before is a lone letter or ends with "(" or "€", and where a lone figure follows a figure. "I nvoice  n u mber" reads "Invoice number", "€1 8 .00" reads "€18.00", "M a rch  1 8 2026" reads "March 18 2026". The stored text stays as the PDF gave it; the kind, the readers, the model and the checks read the mended text. A document that is not split is read as before, a statement with its "S" and "H" and a till receipt with its "A" and "B" are not split.
2. **English invoices.** "Tax" and "VAT" are labels of the tax, "on" before an amount marks its base ("Tax (19% on €18.00) €3.42"), "excluding" before a tax word names the net ("Total excluding tax"), "Invoice number" and "Amount due" are signals of an invoice, a line that ends in "Bill to" names the seller before it, and a head that starts with "Invoice" or "Receipt" is no sender.
3. **Totals under their heads.** "Nettowarenwert  Frachtkosten  Ust. Pflichtig  Ust. 19,00 %  Rechnungsbetrag" over a row of five amounts: each head takes the amount of its column, the tax the column that names its rate.
4. **A tax included without its rate.** When a document names a tax but no rate and no net, the tax adds up when it is contained in the gross at 19 % or at 7 % to the cent. A net equal to the tax is no net.
5. **The code's sum on three lines.** When no other reader read the gross, the code's net, tax, rate and gross, each from its line, prove the gross when they add up, as a payslip's sum does (#109).
6. **Read again.** The readers' version goes up, and a document of no clear kind may become an invoice.

## Not required

- The search of Dokumente finds the stored text, not the mended one.
- A price whose decimals the text layer put on another line ("349 99 €" over ","): only the image reads it.

## Done when

- [x] Each of 1 to 5 has a test with invented values of the shape found, failing on the code before.
- [x] The readers' version is raised.
- [x] `decision-reading.md` and `decision-checks.md` carry the change.
- [x] The check passes; measured on a copy of the owner's archive.

## Evidence

Built, 2026-12-02.

- Run on the code of `main` with only the tests added: the English invoice (fed lines already mended, since `mend` is new), the tax without its rate, the net equal to the tax, the code's sum on three lines, the doubled "VAT" and the totals under their heads failed, 6 of 6. The tests of `mend` and of reading an unclear document again as an invoice need what this change adds; the second was not run on `main`.
- First drafts the measurement caught: a split document whose table line "datum MwSt netto brutto" was set whole got it glued and named an invoice by it, so only lines with two spaces or a lone letter are mended now; the code read no tax on most of the 38 PDFs (not counted), whose "VAT" is set twice ("VAVAT AT"), so the model's changing answers decided them.
- On a copy of the owner's archive (414 documents, `measure --reader checks`, the app's model, counts only): waiting 53 before, 9 after; 44 filed, among them all 38 invoices and receipts of the split PDFs, each with the code's net, tax and gross adding up; no filed document changed its state; two filed documents got better names (an item and a sender split before), no other name changed. The 9 are those #152 to #154 name as waiting rightly: a mail without an amount and two that only carry a password, two drop-off receipts without an amount, a receipt in crowns, two prices only in the page's image, one paper of a rented car.
