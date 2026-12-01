# #103 A marketplace invoice gets its seller as sender and its item as topic

**Goal:** An invoice of a marketplace is named after the seller who sold and the thing that was bought, never after a reference number.
**Requirements**: FA-16, FA-23 · **Depends on**: #11, #18

Found on 2026-12-01 on the owner's archive: the invoices of an online marketplace, sold by the marketplace itself or by a seller on it, were named "Zahlungsreferenznummer <code>_Rechnung Rechnungsnummer". Such an invoice begins with its title and a box "Zahlungsreferenznummer <code>", and the reader by code takes the first line of page 1 that is no label, no date and no amount as the sender. The reference passed, it is no amount and no date. The topic of the name was the kind with its number, and the number was the label "Rechnungsnummer", which only the model can have given, since code takes a number only with a digit. What was bought, a graphics card for example, stood nowhere in the name.

## Done when

- [x] A line that is a label with a code ("Zahlungsreferenznummer …", "Kundennummer …", "Bestellnummer …", "USt-IDNr. …", any "<word>nummer <code>") is never the sender (`readers::parse::labelled_code`, in `readers::head_line` for every reader).
- [x] A line "Verkauft von <name>" (or "Sold by") names the sender, before any other line, and an address block "Verkauft von" names it in its next line. Without one, "Umsatzsteuer erklärt durch <name>" names who invoices. Else the first line of page 1 as before.
- [x] The first item of the table of an invoice (a head with "Beschreibung" or "Bezeichnung" and a column of quantity or price) is read as the field `item`, cut at the first "," or "|" or before its amounts, at most 40 characters at a word.
- [x] `{thema}` is that item when the invoice has one, else the kind with its number as before. A topic of one word counts as a value of the document.
- [x] The model's invoice number is taken only with a digit in it, so a copied label is no number.
- [x] `READERS_VERSION` 8: the invoices are read again once at the next start, and a filed document whose name was given by its template is named again. A name the owner typed stays.
- [x] Tests with invented lines: a marketplace invoice sold by the marketplace, one sold by a seller on it, an ordinary invoice whose first line is its sender (unchanged), and the names they get.

- [x] A date whose label stands alone in its line ("Rechnungsdatum", then "/Lieferdatum 05 Oktober 2026" in the next) is read from the next line, as the owner's invoice of a graphics card prints it.

## Evidence

Built, 2026-12-01. The reader of version 7 read the invented marketplace invoice with the sender "Zahlungsreferenznummer 1ABCDEF2GHIJK3LM", the reader of version 8 with the seller. Tests: `readers::invoice::tests` (a marketplace invoice sold by a seller and by the marketplace, who declares the tax, the block "Verkauft von", labels with a code, an ordinary invoice whose first line is its sender, the item cut), `naming::tests::a_marketplace_invoice_is_named_by_its_seller_and_its_item`, `readers::tests::a_filed_invoice_read_again_follows_its_template_and_the_owners_name_stays`, `readers::model::tests` (a copied label is no number). Generated corpus, `npm run measure -- --reader code`, the same before and after: every field of the 25 invoices 25 of 25, of the 12 payslips 12 of 12. The check of the traceability read the file of #103 as #03 and is fixed with it (`scripts/check.mjs`). Counts of the check in the commit.

## Out of scope

- The date of the owner's invoice: the name held none, so neither code nor model read its date. Whether its date stands as "10. November 2026" or the label and its value stand on two lines is for the owner's next look at such an invoice.
- Which party a marketplace booking on the statement belongs to (#98).
