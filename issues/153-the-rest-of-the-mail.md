# #153 The rest of what waited from the mail

**Goal:** Of the 31 documents from mail that still waited after #152, each that waits because of the code is read right, and each that waits rightly says why.
**Requirements**: FA-14, FA-16, FA-21, FA-36 · **Depends on**: #152

On the owner's word after #152 ("Ja, verfolge die 31 und installiere dann die neue Version"): a copy of the owner's archive was read again with the readers of #152, and each of the 31 documents that waited was traced to its lines. The figures and shapes here are invented and keep only the form of what was found.

## Required

1. **"inkl." and "exkl." beside a tax word.** "Gesamtpreis (inkl. MwSt.) EUR 900,00" is the gross, not the tax, and "Summe inkl. USt. € 60.00" is the gross too: a tax word right after "inkl.", "inklusive", "einschließlich" or "incl." does not make a line the tax's line when the line names the gross or the net, and does not bar a weak label of the gross. "Gesamt exkl. Steuer: 200,00 €" and "Summe exkl. USt" name the net. A line that names the tax alone ("Einschließlich Mehrwertsteuer in Höhe von 19 % 0,80 €") stays the tax's line.
2. **The tax's line is the one with the tax after its label.** Of the lines that carry a label of the tax, the first whose amount stands after the label counts, so "% IVA Base imponible / Netto (EUR) … 300,00 EUR" gives way to "21,00 300,00 63,00 IVA : 63,00 EUR". "IVA" is a label of the tax. A line with the net's or the gross's label is never the tax's line by its last amount.
3. **No gross of zero.** "OFFENER BETRAG: 0,00 €" on a paid invoice is no gross: an amount of zero is no gross a label gives.
4. **A label above its amount.** "Gesamtbetrag" on a line of its own with "€ 269.00" alone on the next line that is not empty: the amount belongs to the label, for the gross and the net.
5. **An amount glued to its currency.** "79,00EUR" is an amount.
6. **A till's table of taxes over two pages.** The head at the foot of one page, its rows at the top of the next.
7. **The code's gross proved by its own tax.** When code read the gross and the tax with its rate, and the tax with its rate is contained in that gross to the cent (and, when code read the net too, net plus tax is the gross), the code is proved and a model that reads another gross no longer holds the document, as a payslip's sum proves the code (#109). Seen on seven subscription mails where the model took the tax for the gross.
8. **A net equal to the gross beside a tax** is the gross read as the net, whatever reader gave it, and is not part of the sum.
9. **A gross only code read stands twice.** When only code read the gross and another line of the text with a label of the gross prints the same amount ("Summe 2,00 € EUR"), that line is the second reading.
10. **PayPal's mails.** A payee under "Zahlung an" stands on the next line. The amount comes from the payment sentence, else from "Gesamtbetrag", "Summe" or "Rückzahlung insgesamt". The sentence "Sie haben ursprünglich am … bezahlt" of a refund is not its amount. "Zwischensumme" and "Steuer" are the net and the tax when they add up to the gross and the net is not zero. A PayPal payment mail read again is a receipt, whatever kind the model gave its mail.
11. **Papers of a rental car.** "Mietvertrag" and "Zustandsbericht" are signals of a contract paper.

## Not required, they wait rightly

- A mail that names an invoice but prints no amount (2), a drop-off receipt without an amount (2).
- A receipt in Czech crowns: the archive books euros.
- A booking of a journey whose price stands only in the page's image, and an invoice whose text layer split "129,99" over two lines: only the image reads them, and an image alone files nothing (#15).
- Two invoices of a shop whose net stands in a table code cannot read and whose model read another net.

## Done when

- [x] Each of 1 to 11 has a test with invented values of the shape found, failing on the code before.
- [x] The readers' version is raised.
- [x] `decision-reading.md`, `decision-checks.md` and `decision-payments.md` carry the change.
- [x] The check passes, and the copy of the archive is measured again.

## Evidence

Built, 2026-12-02.

- Ten new tests were run on the code of `main` with only the tests added: 10 of 10 failed; on the new code they pass. The eleventh, `readers::tests::a_payment_mail_of_paypal_read_again_is_a_receipt_whatever_its_mail_was_called`, run on `main`'s readers failed too: the mail was read again as `other`, since a payslip found anew by its words was all that rule knew.
- Two tests of `main` failed on the first draft of 7, which overruled any reader that differed from a code whose values added up (`checks::tests::every_check_can_fail`, an image reading 17,90 € beside the code's 11,90 €). Item 7 is narrowed to its mistake: only a gross that is the code's tax is overruled.
- On the copy of the owner's archive (`measure --reader checks`, the app's model, 192 s, counts only): documents from mail waiting 31 before, 9 after; filed 107 before, 129 after. Each of the 15 newly filed that were traced carries the amounts its lines print. The 9 are those "Not required" names, and one paper of a rented car with a single signal of a contract.
- Seen beside it and not part of this issue: some mail texts name their sender by the head line ("Von: …") or by a token, so their names will be poor; and a shop's credit note is filed as an invoice of its amount.
