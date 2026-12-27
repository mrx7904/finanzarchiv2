# Decision: how a document is read, fixed readers first

**Decided:** 2026-11-25, with stage 2 · applies to `src-tauri/src/kinds.rs`, the readers of #11 to #15, the stages `classified` and `read` of the intake

## The kind by code (#10)

- The stage `classified` gives each document one of `invoice`, `payslip`, `receipt`, `statement`, `other` or `unknown`, from the signals printed in the text the stage `text` stored. No model: the kind decides which readers run, so it must come out the same every time and name why.
- The signals of each kind are one list in `kinds.rs`, lower case, matched only at the start of a word, so "Verdienstabrechnung" does not count as "Rechnung" and "Rechnungsnummer" counts once. The general word "rechnung" is no signal, it stands in reminders, letters and statements too.
- A payment confirmation ("Zahlungsbestätigung", "Quittung", "Kassenbon", "Amount paid", "Date paid" and others) makes a receipt before any count, because a receipt carries the signals of its invoice too (lesson of 1.0, the Stripe receipts beside their invoices).
- Otherwise the kind with the most signals wins when it has at least two. Fewer than two is `other`, a tie between the strongest two is `unknown`. No text at all (a scan, an image) is `unknown` until #15 reads the page as an image.
- The signals the kind rests on are stored as a JSON array in `documents.kind_signals` (migration 0005). A document read by an older version (text, but no signals) gets its kind at the next start (`documents::classify_missing`), once.

### Measured on 2026-11-25

- Generated corpus, `npm run measure -- --reader kind`: 25 of 25 invoices, 12 of 12 payslips, 6 of 6 statements, and the 5 scans `unknown` as they should be (`measurements/synthetic-kind.json`).
- The owner's 132 documents (a copy of the archive, `--archive`, counts only): 110 statements, 18 invoices, 1 receipt, 2 other, 1 unknown (the scan). All 110 statements carry "Kontoauszug" in their file name and "Alter Kontostand" and "Neuer Kontostand" in their text. Of the 22 others, every document whose name says "Rechnung" is an invoice. One file named as a "Beleg" is `other`, to be looked at with the readers of #11.

### Papers without money (#99, 2026-12-01)

On the owner's word four kinds beside the five: `payroll` (a certificate of the wage tax, a notice to the social insurance), `delivery` (a delivery note, a confirmation of an order or of its shipping), `notice` (a notice of an office) and `contract` (a contract, a policy, a letter of an insurance or a health fund). A payroll paper is known by its title before any other kind, since it carries the words of a payslip; a delivery paper by its title when it carries fewer than two signals of an invoice; a notice and a contract by two signals like the others. A transfer the bank confirms ("Überweisungsinformationen") is a receipt. A paper of the four kinds is filed by its kind alone (`Kind::paper`): there is no value of money to check. Forms that print only their values carry no title and ask once.

## Values with their source, the code reader of invoices (#11)

- A value is a row of `field_values` (migration 0006): document, field, the value as printed, the normalized value (whole cents, an ISO date, a percent, text), the reader, the page and the box of its line, the time. The reader is never empty, the table refuses it. Checks get `field_checks`. The values of the owner are rows with the reader `owner` and are never replaced by a reader.
- Readers implement one trait (`readers::Reader`, `name` and `read`) and get the kind, the lines of every page with their boxes and the XML of an e-invoice. A reader is named with the version of the readers (`code:3`); reading again replaces the values of every version of the same reader. `readers::for_kind` names the readers of a kind. The stage `read` of the intake runs them and replaces only their own earlier values, in one transaction with the stage.
- `READERS_VERSION` (now 3) is stored per document (`documents.read_version`). At start the app reads again every document an older version read (`readers::read_next_outdated`), so a better reader reaches the documents already filed. How stands under "Read again beside the window".
- The code reader of invoices (`readers::invoice`) reads number, invoice date, due date, net, VAT rate and amount, gross, IBAN and sender from labelled lines. Labels are lower case and count only at the start of a word. The amount of a labelled line is its last one, a date its first one, an IBAN only with a valid check sum. The weak labels of the gross ("gesamt", "summe", "total") skip a line that names the net or the tax. The sender is the first line of page 1 that is neither a label, a date nor an amount. Amounts go through `Cents::parse_de`, dates through code, never a model. The lesson of 1.0 behind it, which until #174 stood only at the top of `readers/parse.rs`: a model wrote 1234 for "1.234,56". So a reader keeps what is printed and code turns it into the number.

### Measured on 2026-11-25

- Generated corpus, `npm run measure -- --reader code`: every field of the 25 invoices with text right, 25 of 25 each (`measurements/synthetic-code.json`). Statements are 0 until stage 3, payslips see #13.
- The owner's 18 invoices, counts of fields found (not checked against a truth, the owner has confirmed none yet): sender 18, gross 15, invoice number 11, VAT 10, invoice date 8, IBAN 6, net 4, VAT rate 2, due date 1. The labels were widened after a count of the words beside dates and amounts in these invoices: "Rechnung vom" before most dates, "Zahlbetrag", "Gesamtpreis", "Gesamtsumme" and "Offener Betrag" beside the gross, and "Geburtsdatum" on 9 dental invoices, which is why "Datum" counts only at the start of a word. What code does not find is read by the model in #14.

### The sender of a marketplace invoice and its item (#103, 2026-12-01)

Found on the owner's archive: the invoices of an online marketplace begin with their title and a box "Zahlungsreferenznummer <code>", and the reader took that box for the sender. The rules since (`READERS_VERSION` 8):

- **A label with a code is never a sender**: a line whose first word with a digit follows at most three words, one of them ending in "nummer", "nr", "-id", "referenz", "kennung" or "number", or being "ID", "No", "IBAN" or "BIC" ("Zahlungsreferenznummer 1ABC…", "Kundennummer: 4711", "USt-IDNr. LU…"), is skipped (`parse::labelled_code`). The rule is in `readers::head_line`, so the employer of a payslip is never a "Personalnummer" either.
- **"Verkauft von <name>" names the sender**, before any other line, and an address block "Verkauft von" names it in its next line. On a marketplace invoice the seller is the sender, whether a seller on the marketplace or the marketplace itself: the seller sold, its name stands beside the products, and it is who the owner would look for. The marketplace that only declares the tax ("Umsatzsteuer erklärt durch <name>") is the sender only when no seller is named. This rule rests on the words, not on a brand: any shop that prints "Verkauft von" or "Sold by" is read so.
- **The first item of the table** (a head with "Beschreibung", "Bezeichnung" or "Artikel" and a column of quantity or price) is the field `item`, cut before its amounts and at the first "," or "|", without the number of its position and its quantity, at most 40 characters at a word. A line of shipping or a sum below the head is no item. The item is the topic of the name (`decision-names.md`), and the window shows it as "Posten".
- **The model's invoice number needs a digit** (`model::Form::Number`), as the code's always did, so a copied label "Rechnungsnummer" is a finding and no number.

Measured on the generated corpus, `npm run measure -- --reader code`, before and after: every field of the 25 invoices 25 of 25 and of the 12 payslips 12 of 12, unchanged.

### The name of a sender as read (#110, 2026-12-01)

The head line a sender or an employer is read from carries contact data, an address, a page or a personnel number beside the name, and a text layer may space its letters apart. Since `READERS_VERSION` 9 every reader stores the name cleaned by `readers::name::clean` (the model and the page image through `model::Form::Name`), and `readers::head_line` passes over a salutation and the recipient below it, a title, a label of the owner and an address line. The rules and why stand in `decision-names.md`, "A sender is named as a person would".

## E-invoices from their XML (#12)

- A ZUGFeRD 2, Factur-X or XRechnung invoice in a PDF carries its data as an XML attachment. The stage `text` asks PDFium for the attachments of every PDF, takes `factur-x.xml`, `zugferd-invoice.xml` or `xrechnung.xml` first and else any `.xml`, and stores it in `e_invoices` (migration 0007, at most 5 MB). `documents.attachments_read` marks that a PDF was looked at, so the PDFs of an older archive are looked at once at the next start (`e_invoice::extract_missing`), before `read_outdated`.
- The reader `e-invoice` (`readers::e_invoice`) parses it with `quick-xml` and reads number, invoice date, due date, seller, net, VAT, VAT rate, gross and IBAN from their elements in the Cross Industry Invoice, by the full path below the root, so the name of the buyer or of a product is never the sender. The source of each value is that path, stored in `field_values.element` beside the empty line. Amounts go through `Cents::parse_decimal` (a point, no grouping, decimals past the cent must be zero, nothing is rounded), dates only in the form `102` (`YYYYMMDD`), a rate only when it is the one rate and whole, an IBAN only with a valid check sum. Amounts in another currency than euro are left out and said.
- The values of the XML are what the sender's system wrote, so they count as exact. The code reader still reads beside it: where both agree the printed page and the data match, where they differ the checks of #16 decide.
- The root must be `CrossIndustryInvoice` in the namespace `urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100`. Checked on 2026-11-25 in the reference messages of the KoSIT test suite for XRechnung 3.0 (`itplr-kosit/xrechnung-testsuite`, last commit 2026-09-04). The current releases are ZUGFeRD 2.5.2 and Factur-X 1.09.2 of 2026-08-04 (FeRD, FNFE-MPE, CII syntax D22B, same root namespace) and XRechnung 3.0, in force since 2024-02-01 with 4.0 announced for spring 2027 (xeinkauf.de). ZUGFeRD 1 (another namespace) and the UBL syntax of XRechnung are not read: their XML gives the problem "keine Cross Industry Invoice" and the other readers read the page.
- Whether the XML could be read is a check in `field_checks` (`e-invoice:readable`, for the whole document), with the German reason when it could not (broken, not UTF-8, not CII, too large, foreign currency). A broken XML gives no values, and the code reader reads the page as for any invoice. An attached e-invoice is read whatever kind the document got.

### A standalone XRechnung XML is not taken in

**Decided:** 2026-11-25. An XRechnung sent as a bare `.xml` (common towards public authorities, rare towards a person) is refused by the intake like any other file type for now. The archive keeps documents a person can look at, and a bare XML has no page to show, the owner would see a document without a preview. When one arrives, the step is a reader for the UBL and CII syntax and a rendered view of the XML. Until then such a file is refused with its type, as today.

### Measured on 2026-11-25

- Generated corpus, `npm run measure -- --reader e-invoice`: the e-invoice of the corpus (`rechnung-30`, its XML now with due date and IBAN) has every field right, 9 of 9 (`measurements/synthetic-e-invoice.json`).
- The owner's 132 PDFs (a copy of the files, `--files`, counts only): none carries an XML. The reader waits for the first e-invoice, the code reader keeps reading the owner's invoices.

## Payslips by code (#13)

- The code reader of payslips (`readers::payslip`, named `code` like the one of invoices, one of them runs per kind) reads the employer, the month, the Brutto, Lohnsteuer, Solidaritätszuschlag, Kirchensteuer, the four insurances and the Netto from labelled lines, the stronger label first ("Gesamtbrutto" before "Brutto", "Auszahlungsbetrag" before "Netto").
- A deduction is the amount deducted, never its rate (lesson of 1.0). For every reader a figure followed by "%" is a rate and no amount (`parse::amounts`), so "Krankenversicherung 7,30 % 348,00" and "Rentenversicherung 372,00 9,30 %" both give the amount. A line of a deduction that also names the employer's share ("Arbeitgeber", "AG-Anteil"), a Brutto as its base ("KV-Brutto") or a total of the year ("Jahres…", "kumuliert") is skipped.
- The month comes from the first line that names the period ("Verdienstabrechnung", "Entgeltabrechnung", "Abrechnungsmonat", "Zeitraum" and others) and a month: "März 2026", "03/2026", "11.2026" or the month of its first date. It is stored as `YYYY-MM`, the printed form stays beside it. The employer is the first line of page 1 that is neither the title, a date nor an amount.
- `READERS_VERSION` went to 3 with this reader, so every document is read again once at the next start.

### Measured on 2026-11-25

- Generated corpus, `npm run measure -- --reader code`: every field of the 12 payslips right, 12 of 12 each, and the 25 invoices still 25 of 25 each (`measurements/synthetic-code.json`).
- The owner's archive (a copy of the database, `--archive`, counts only): no payslip among the 132 documents, so there is nothing to count yet. The counts of the 18 invoices are unchanged by the rule on rates (sender 18, gross 15, number 11, VAT 10, date 8, IBAN 6, net 4, rate 2, due date 1).

### The payslips of #85 that carry the supposed faults, before any change

Measured on 2026-12-01 on the Mac, before the reader changes, on 9 invented payslips in five layouts that carry the faults #85 supposes (`cargo run --example corpus -- --payslip-faults --out fixtures/payslip-faults`, apart from the corpus so its measurements stay): a table with the rate, the month and the sum of the year in one line (2), the label and its amount in two lines (2), a deduction after the Netto (2), the first payslip of July and its correction (2), a payment once a year in December (1). `measure --corpus fixtures/payslip-faults --out measurements/payslip-faults`:

| Field | By code | In the text layer |
|---|---|---|
| employer | 9 of 9 | 9 of 9 |
| period | 8 of 9 | 9 of 9 |
| brutto, each deduction | 6 of 9 | 9 of 9 |
| netto | 4 of 9 | 9 of 9 |
| amount paid out (no field of the reader yet) | 0 of 2 | 2 of 2 |
| payment once a year (no field yet) | 0 of 1 | 1 of 1 |

Every value stands in the text; the reader by code misses them. These are invented layouts, not the owner's payslips, so they decide nothing yet: #85 collects the owner's faults first and measures on them before the reader changes.

### The owner's payslips (#85), 2026-12-01

The owner's archive held 40 payslips of one employer in two layouts; all 26 the archive took as payslips waited in "Prüfen", 14 more were taken for other documents. Collected on a read-only copy of the archive, counts only:

- **A layout by wage types** (from the second year on): each line a label cut after 17 letters, six figures of the wage type glued to it or after a space, then the amounts of the month and of the year, a deduction marked by a minus after it ("28,16-"), a rate before it, the employer's share after "Arbg.", sums marked "*". The month stands in the head as "MM.YY/1". The reader took the estimate of the Netto ("Netto-Hochr.") for the Netto, the sum of the year for the Brutto, and found no month; the model of 8 GB took the month of entry for the month.
- **A table with a column "Jahreswerte"** (the first year): the reader took the last amount of a line, the sum of the year, and the additional contribution to the health insurance was no field.
- **After the Netto** stand a saving deducted, a refund of costs of training and an earlier month settled: the payout differs from the Netto in 37 of 40.
- **A settlement of the year's wage tax** gives back a part, printed without a minus.
- **Two certificates** carried the words of a payslip: the yearly certificate of the wage tax and a notice to the social insurance.

Decided with the owner on the same day: **a sum read by code that adds up files a payslip** ("Rechnung reicht"): Brutto less every deduction to the cent, each from its line by the code, proves the code's Brutto and Netto, and a model that reads them otherwise is wrong (`checks`, the outcome of `check:agree` is passed with the reason). **The payout is a field of its own** (`auszahlung`), and so is a **refund after the Netto** (`erstattung`), the owner's word: "nimm die Erstattung für Studium bzw. Fortbildung extra auf". The Netto is the legal Netto; a slip that prints only its payout gives it as both.

The reader since (`READERS_VERSION` 7): a slip of at least four lines of wage types with a Netto is read by its wage types — the month amount of a deduction is the first with a minus, a settlement of the year without a minus is given back (`lohnsteuer_ausgleich`, `kirchensteuer_ausgleich`, `solidaritaetszuschlag_ausgleich`, negative deductions), Brutto, Netto and payout are the amounts marked "*", lines with "davon" belong to the line above, the month comes from "MM.YY/1" in the head. A slip with a column of the year takes the first amount of a line; the additional contribution is `zusatzbeitrag`. A line of a base ("…brutto") is no deduction wherever the word stands. The kind knows "Überweisungsbetra…", "Gesamt - Brutto" and "Entgeltbescheinigung"; the two certificates are other documents. At the next start every document is read again, a payslip and a document taken for another find their kind anew unless the owner chose it, and what waited is checked again.

Measured with the reader on the copy: 38 of 39 add up to the cent with month, payout and refund; the one that does not is the yearly certificate, no payslip. Tests with invented slips of both layouts in `readers::payslip::tests`, the rule of the sum in `checks::tests`.

**#109, 2026-12-01:** where Brutto and Netto come from the code, the sum takes only the deductions the code read, and a payslip whose code values add up is not given to the model at all; once at start the waiting payslips are checked again and a deduction only the model gave beside such a sum is taken away. Why: after the first start with #85 the small model gave the sum of the year's wage tax as a solidarity surcharge, and 23 of 38 waited; on the copy all 38 then pass.

## The local model reads what code cannot (#14)

- After the stage `read`, the fields of the kind that no reader found (the owner's values count as found) go to the local model (`readers::model`), and since #16 the decisive values too, so two independent readers exist (`decision-checks.md`). A kind without fields (a statement, other, unknown) is never given to it. Which model reads and why stands in `decision-model.md`.
- The model gets the numbered lines of the text (at most 400), each field with its German meaning, and a JSON schema for the answer (`format` of Ollama): per field the value as printed and the number of its line, an empty value and line 0 when it is not in the text. It is never asked how sure it is, and `think` is off.
- Code takes a value only when it stands in the line the model named (whitespace and case folded), and parses it as for the code readers: an amount through `Cents::parse_de`, a date, a whole rate, an IBAN with its check sum, a month. Anything else is dropped and kept as a failed check `model:source` with the German reason, for the review of #17. The values are stored as `model:<name>` with the line, beside the values of code. A model's earlier values are replaced when it reads again.
- Without an answer (Ollama not running, the model not installed, or no answer within 180 seconds) the job waits in the stage `model` with the German reason, which "Eingang" shows. The workers leave such jobs for 30 seconds and then ask again, so the job goes on by itself once Ollama answers. A waiting job does not hold back the snapshot after a large import. An answer that is no JSON is a finding, the document goes on without the model's values.
- A model stays loaded one minute after its last document (`keep_alive` `1m`), so the GPU is soon free for a game.
- Documents read again at start by a newer `READERS_VERSION` are read by code only. The model reads in the intake.

### What a small model copies (#100, 2026-12-01)

The small model of a computer with 8 GB copies values loosely: an amount with a space around its comma ("112 ,98 €") is read with the space left out, a date with a short month ("15/ Mrz 2026", "3. Sept. 2026") is read. The printed form stays as the model copied it, and it must still stand in the line it named. A net and a tax given as the same amount of the same line are both dropped with a finding: no invoice has a tax equal to its net.

## Reading the page as an image (#15)

- A scan or an image (`text_state` `scan` or `image`) goes to the vision model as page images, at most 3 pages of 1280 pixels width (`readers::image::WIDTH`, chosen by measurement in `decision-model.md`). The model first names the kind from a fixed list, then copies every field of that kind as printed with the number of its page. The kind is stored with the signal `image`, the values as `image:<model>` with their page and no line.
- A document with text goes to the image only for a decisive value that neither code nor the text model found: the gross of an invoice or receipt, the Brutto and the Netto of a payslip. It is then asked for those fields only.
- There is no line to hold an image value against, so code only parses what the model copied. A value it cannot parse, or a page that does not exist, is a failed check `image:source` with the German reason. Whether an image value is enough to file a document is for the checks of #16.
- Without an answer the job waits in the stage `model` as for the text model.

### Local text recognition of the system, checked on 2026-11-25

- Windows: `Windows.Media.Ocr` (WinRT, since Windows 10 10240, learn.microsoft.com/uwp/api/windows.media.ocr.ocrengine) recognizes the languages installed on the machine. On the owner's PC it offers `de-DE` with images up to 10,000 pixels (asked with `OcrEngine.AvailableRecognizerLanguages` and `MaxImageDimension`). It gives lines and words with their boxes.
- macOS: `VNRecognizeTextRequest` of Vision (since macOS 10.15, developer.apple.com) with `recognitionLevel`, `usesLanguageCorrection` and `automaticallyDetectsLanguage`, also with boxes.
- Either would give a scan real lines with boxes. Then the code readers and the text model would read it like any PDF with text, and "the value stands in its line" would hold for scans too. The vision model reads all 5 scans of the corpus right without it, so it is not built. It is the next step if the owner's scans show findings, or if the owner asks.

## The kind the owner chose stays (#145, 2026-12-02)

Found in the bug hunt of the night: a scan re-read after an update asked the image model without its kind and stored the kind the model saw over the owner's, and the hints of mail re-kinded a waiting mail document whose kind the owner had set to "Sonstiges". Now `documents::set_kind` changes a kind with the owner's signal only for another answer of the owner, the image model is told the owner's kind, and `apply_hints` leaves such documents alone.

## What came by mail, read as printed (#152, 2026-12-02)

Found in the owner's running app after the first round through a mailbox: of 140 documents from mail, 51 waited. The first 13 were traced to their lines of code. The readers' version is 11, so every document is read again at the next start.

- **The gross of a split label.** When the strongest gross label stands on several lines, the amount that is another of them plus the tax read is the gross ("Gesamtsumme 40,00 €" over "(Netto):" and later "Gesamtsumme: 47,60 €"). Without such a pair the first still wins. Without any label, a price alone on its line above "Einschließlich Mehrwertsteuer …" (at most two lines up) is the gross, as a subscription's mail prints label and amount on lines of their own.
- **A weak gross label** ("gesamt", "summe", "total", "betrag") never counts on a line that names the net or the tax by any of their labels, "Umsatzsteuer (Gesamt) 3,80 €" is the tax.
- **The tax of its line** is the last amount after its label, cut at the label of the net or a strong gross, without a base after "von". "MwSt. 8,00 € (19%), Nettobetrag 42,10 €" gives 8,00, "Umsatzsteuer 19 % von 1.234,56 = 234,57" still 234,57. A line whose lowering changes its length (letters outside ASCII) keeps the last amount.
- **A till's table of taxes** ("Steuer % Netto Steuer Brutto", a row per rate, a total row "Gesamtbetrag 37,00 3,10 40,10"): the total row gives net, tax and gross by the last three columns of the head, only when they add up. It gives no rate, there is one per row.
- **Amounts in English print** count in `parse::amounts` when the euro stands beside them: "€2.75", "EUR 1,234.50", "2.75 €". Exactly two figures after the point and the euro make it no German thousands, a figure or point touching it ("12.05.2026") makes it none. A bare "2.75" stays unread, and `Cents::parse_de` still refuses it where the owner types. "Amount paid" is a label of the gross.
- **Terms of business** that name themselves in the first three lines ("Allgemeine Geschäftsbedingungen", "Widerrufsbelehrung") are a `contract` paper before any count: their text speaks of "Rechnungsbetrag" and "Umsatzsteuer". Reading again classifies an invoice anew only when it turns out to be terms.
- **The model's line number.** A small model copies "173: " from the numbered question into its value. A value that starts with the number of the line it names is taken without it.

## The rest of what waited from the mail (#153, 2026-12-02)

The 31 documents from mail that still waited after #152 were traced one by one. The readers' version is 12.

- **"inkl." and "exkl." beside a tax word** (`invoice::taxes_on`): a tax word right after "inkl.", "inklusive", "einschließlich" or "incl." names the gross ("Gesamtpreis (inkl. MwSt.) EUR 900,00", "Summe inkl. USt."), one after "exkl.", "excl." or "ohne" the net ("Gesamt exkl. Steuer"). Such a line is not the tax's line when it names the gross or the net, and an "inkl." one no longer bars a weak label of the gross. "Exkl. MwSt", "exkl. USt" and "exkl. Steuer" are labels of the net. A line that names the tax alone ("Einschließlich Mehrwertsteuer in Höhe von 19 % 0,80 €") stays the tax's line.
- **The tax's line** is the first line with a label of the tax whose amount stands after the label; a line that names the gross or the net no longer gives its last amount as the tax. "IVA" is a label of the tax.
- **No gross of zero**: "Offener Betrag: 0,00 €" of a paid invoice is skipped, the next label counts.
- **A label on a line of its own** takes the amount alone on the next line that is not empty (at most two lines down, the same page), for the gross and the net, as a shop's mail prints "Gesamtbetrag" over "€ 269.00".
- **"79,00EUR"**: the currency glued to an amount ends it.
- **A till's table of taxes** may go on onto the next page.
- **Papers of a rented car**: "Mietvertrag" and "Zustandsbericht" are signals of a contract.
- **PayPal** (`paypal::read_payment`): the payee under "Zahlung an" on the next line; the amount from the sentence, else "Gesamtbetrag", "Summe" or "Rückzahlung insgesamt"; a refund's "Sie haben ursprünglich am … bezahlt" is not its amount; "Zwischensumme" and "Steuer" are net and tax when they make the amount and the net is not zero. Read again, a complete PayPal payment mail is a receipt whatever the model called its mail, unless the owner chose its kind.
- **Wait rightly**: a mail that names an invoice and prints no amount, a drop-off receipt without an amount, a receipt in Czech crowns, prices that stand only in the page's image or in a text layer that split "129,99", a net only in a table code cannot read.

## A text layer split inside its words, English invoices, totals under their heads (#155, 2026-12-02)

Readers' version 14.

- **Split text** (`readers::mend`): a document with at least ten lone small letters, one in twelve of its words or more, is split. Its lines are read mended, the stored text stays as the PDF gave it; `readers::lines_of` and `documents::lines_of` mend, so the kind, the readers, the model and the checks see the same text. Only a line with two spaces or a lone letter is mended: two spaces or more part words, a single space inside a part is a break inside a word. A piece joins the one before when it is a lone letter, starts small or with ".", ",", "%", ")", "-", when the piece before is a lone letter, ends with "(" or "€", is "€" with figures, or when a lone figure follows a figure. A statement's "S"/"H" and a till's "A"/"B" are capitals and never make a document split. The search of Dokumente finds a split document by its mended words too (#158): `documents::save_pages` writes the lines mending changes into `page_lines_mended` (migration 41) with its own FTS5 index, an archive of before is mended once at the start after the migration, and the stored lines are searched first.
- **English invoices**: "Tax", "VAT" and the "VAVAT AT" one PDF sets for "VAT" are labels of the tax; "on" and "of" before an amount mark its base; "excluding" before a tax word names the net, "Total excluding tax" is a label of the net; "Invoice number" and "Amount due" are signals of an invoice; "Date paid" is a label of the date; English dates ("March 9 2027", "Mar 9, 2027") are read; a line that ends in "Bill to" names the seller before it; a head that starts with "Invoice" or "Receipt" is no sender; a handle beside a name ("@beispiel") is cut.
- **Totals under their heads**: a line of heads parted by two spaces over a row with one amount for each head gives each head the amount of its column ("Nettowarenwert  Frachtkosten  Ust. Pflichtig  Ust. 19,00 %  Rechnungsbetrag" over five amounts). The tax's column is the one whose head names its rate.
- **Reading again**: a document of no clear kind (other, unknown) may become an invoice once its text is read anew.

### How a document says it was paid (#167, 2026-12-02)

`readers::means` reads three values by code from the words of a document, never by the model, and they are not among the fields the model is asked for: `paid_with` and `credit_note` by the reader of invoices and receipts, `paid_from` by the reader of PayPal's mails. `READERS_VERSION` is 16, so every document is read again once at the next start. A credit note is a sign on an invoice (`credit_note`), not a kind of its own: it is read, checked and named as an invoice is. What counts as which and why stands in `decision-payments.md`, "What the open invoices showed".

## Plausible dates (#169)

**Decided:** 2026-12-02, on the owner's "Das Datum der Dokumente ist oft falsch", the date of 2006 on a document of 2026. Lives in `src-tauri/src/dates.rs`. The readers' version stays 16, no migration.

- **The day a document arrived** (`dates::arrived`) is the day its mail came, as the owner's local day (#140), and none for a document that did not come by mail. The mail is found as the list of Dokumente finds its verdict: the job of the intake with the source `mail` names the folder `Mail-Eingang/<hash>/`, and the first 16 letters of the hash name the row of `mail_messages` with `received_at`.
- **Plausible** (`dates::plausible`) is a date between 3 years before and 3 days after that day (`YEARS_BEFORE`, `DAYS_AFTER`). The check `check:date` judges the date that counts of an invoice or a receipt, whoever read it (`decision-checks.md`). A payslip, a statement and a paper are not judged.
- **A date split inside its text layer** (`dates::mend_split`): a token of four parts with a year of four figures ("17.7.06.2026") holds a stray figure. One of the first three parts that is a single figure is left out, the two others are day and month. The token is read as that day only when exactly one such reading is a real day and plausible for the arrival, and when no figure or point goes on before or after it. `readers::lines_of` mends it after the words of #155, so the reader by code, the model and the question read the same line. The stored text stays as the PDF gave it. With two readings ("1.7.06.2026" in June) or none the line stays, the date is read as before and the check asks.
- **The dates a question offers** (`dates::candidates`), at most six: the plausible dates on a line with a date word ("…datum", "date", "vom", "ausgestellt", "erstellt am", never a birth or a due date) or on the line below a label that stands alone, each with its line, with the plausible readings of a split date among them. Then the day the mail came. Then the dates near a date word that are not plausible, so an old invoice taken in late can be confirmed with one click. Nothing is chosen for the owner.
- **Without a date** (`dates::undated`): every filed invoice and receipt without an `invoice_date` and every filed contract and delivery note without a `date` is asked in "Datum fehlt". #163 asked only an invoice or a receipt with an amount that was neither linked nor answered. The answer of a paper is a value of the owner under `date`, since a paper has no fields a correction knows (`dates::set`).
- **Once at the next start** (`dates::recheck_once`, the setting `checks.dates_plausible`): only the invoices and receipts whose date is not plausible are touched. One whose text holds a split date is read again by code, then the checks decide. A date of the owner and a document the owner holds stay. No document is read again that has a plausible date, so `READERS_VERSION` is not raised for this.
- **Only what came by mail is checked.** A document taken in from a folder, by dropping or by the dialog has no day of arrival that says anything of its date, the owner takes in the papers of years at once (on 2026-12-02 every folder was read anew). Built so by the coordinator after the agent first took the day of taking in, which would have held every old paper of a folder in Prüfen.
- **Measured on a copy of the owner's archive** (2026-12-02, 0.8.3, counts only): before, 1 invoice with an implausible date (20 years before its mail) and 13 documents without a date. After the start of 0.8.3, the one implausible date waits in "Datum unplausibel", 4 filed documents are without a date and asked in "Datum fehlt" (a delivery note, two contracts, an invoice), the others found their date by reading anew or stand in Prüfen for other reasons.

### A head line with its values under it (#168, 2026-12-02)

Some shops print a table of one line: "Rechnungsdatum Bestellnummer Bestelldatum Zahlungsmittel", the values on the next line. `readers::invoice::under_head` gives the word under a label when the head is at most six capitalised words without a digit (a sentence that names the label is none) and the next line of the page has as many words as the head. Lines of another length say nothing, no value is guessed. Two values are read so: `order_number`, when no token with a digit follows the label on its own line, and the new `order_date` ("Bestelldatum", "bestellt am", "order date", the date beside the label first). `order_date` is read by code only, is no field the model is asked for and has no row among the values of a document, as the three values of #167. The rules that use both stand in `decision-payments.md`, "The last open invoices". `READERS_VERSION` is 17, so every document is read again once at the next start. Not done: the date of the invoice itself is not read from such a head line.

## An invoice written as a letter (#208)

**Decided:** 2026-12-16, from three invoices of the owner that waited as "other" · applies to `kinds::SPACED_INVOICE_TITLE`, `readers::invoice` · `READERS_VERSION` 20

- **The title set letter by letter** ("R E C H N U N G: 100200") is a signal of an invoice, and so is "USt-ID-Nr.". The plain word "Rechnung" stays none: it stands in sentences, the spaced one only in a title.
- **The title is the label** of the number after it, and a date alone on the line above it is the date of the invoice.
- **The firm that signs** is the sender when neither the head, a seller nor the bank details name a firm: the line under "Mit freundlichen Grüßen", only with a legal form. Never in a mail, whose "Von:" line names the sender: tried on a copy of the owner's archive, two mails closed with "Ihre … AG" and would have taken that for the name.
- On that copy, counts only: the 3 invoices got kind, number, date, gross and sender, and no other document changed a kind, a value, a name or a party.

## Read again beside the window (#220)

**Decided:** 2026-12-27, the owner: "Einlesen läuft im Hintergrund, das Fenster geht sofort auf". Before, the start read every outdated document on the main thread and in one transaction: 31 s for 464 documents, in which the window did not answer, and an app closed meanwhile began anew.

- `archive::open` checks and migrates the file before the window, which takes milliseconds. Everything after it (`catch_up`) runs on a thread of its own, begun as the last step of `set_up`.
- `readers::read_next_outdated` reads one document in one transaction and looks for the next one anew each time, by its id. So nothing read is lost when the app ends, and what the owner did in between counts.
- The archive is let go between two documents for a millisecond. The lock of the standard library is not fair: taken again at once, it would keep the window waiting to the end. One document holds it for about 80 ms on average, and for up to 0.6 s while the PC does other work.
- One change of the log stays within one hold of the archive. A change left open while the archive is free would take the owner's next change for a part of it.
- The workers of the intake, the watcher, the mailboxes and the categories start after the catch-up, since its steps rest on an archive no one else reads documents into. A file dropped meanwhile waits in the queue.
- Not chosen: a second connection that writes. The triggers of the log stand on the one writing connection (`decision-data-model.md`).
