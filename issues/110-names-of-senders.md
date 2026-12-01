# #110 A sender or an employer is named as a person would

**Goal:** The sender of an invoice or a receipt, the employer of a payslip and the bank of a statement are read as their name alone, so the names by template and the parties carry no phone, no address, no page and no salutation.
**Requirements**: FA-16, FA-18, FA-23 · **Depends on**: #103

The owner asked on 2026-12-01: "prüfe bitte auch die Benennung von Arbeitgeber bzw. Aussteller bei Rechnungen, die Benennung ist teilweise beängstigend". On a read-only copy of the archive the readers took the first line of page 1 that is no label, no date and no amount (`readers::head_line`) whole as the sender or the employer, and the template `{datum}_{absender}_{thema}` put it into the name. Six shapes stood there (written here with invented names):

1. Contact data glued to the name: "Beispiel Dental AG  T +49 40 000000-000  service@example.com".
2. Letters spaced apart by the text layer of the PDF: "M MS  E -Com merce  G mbH  M ed i a -Bei spi el -Str.  1  85046  I ng ol stadt", and the same shape in the bank of a statement and so in the name of its account.
3. Address and page glued on: "BEISPIEL Reisen GmbH · 60424 Frankfurt/Main Seite 1 von 5".
4. A salutation, a title or a label as sender: "Herrn" above the owner's address, "Ausgabenbeleg", "Kontoinhaber  Erika Musterfrau  Abgefragt von  Erika Musterfrau".
5. An employer cut at the end of its first line ("Beispiel Berufskleidungs", then "-Service GmbH 06.26/1 22,0") or with a personnel number before it ("1008508  Beispiel Berufskleidungs-Service GmbH").
6. A branch after the legal form: "Beispiel Marktplatz EU S.à r.l., Niederlassung Deutschland".

## Done when

- [x] One function cleans a name as read (`readers::name::clean`): letters spaced apart are joined again where the line shows the pattern and only then, a number of four or more figures before the name goes (five figures only before a legal form, else it is a postcode), the name ends at contact data, at " · " or " | ", at "Seite <n>", at a postcode, at a street with its number and at ", Niederlassung …", and after its legal form. Fewer than two letters left gives back the line as it was.
- [x] It cleans the sender and the employer of the code, of the model and of the page image (`model::Form::Name`), the bank of a statement read from a PDF, and the sender a name by template and a party are made from (`naming::sender_of`), so a value an older reader or the model stored follows too. The owner's value stays as typed, the spellings of bookings are folded as before (`parties::fold` unchanged).
- [x] A salutation ("Herrn", "Herr", "Frau", "An"), a title ("Rechnung", "Quittung", "Beleg", "Ausgabenbeleg", "Zahlungsbeleg", "Gutschrift", "Kassenbon"), a label of the owner ("Kontoinhaber", "Abgefragt von", "Auftraggeber", "Empfänger") and an address line are never the sender or the employer (`readers::head_line`). Below a salutation that stands alone the next line, the recipient's name, is skipped too.
- [x] The employer of a payslip whose first line has no legal form is joined with its next line when that line goes on with "-" or in lower case and only both give the legal form.
- [x] `READERS_VERSION` 9: every document is read again once at the next start, a filed document named by its template is named again and a sender read otherwise finds its party anew (as #103 built it). An account whose bank was read spaced apart gets the bank cleaned, and its name with it unless the owner renamed it.
- [x] Tests with invented lines for each of the six shapes and for ordinary names that must not change.

## Evidence

Built, 2026-12-01. Tests: `readers::name::tests` (7: contact data, spaced letters, address and page, number before and branch after, twelve ordinary names unchanged, nothing left gives back the line, salutations, titles, labels and addresses), `readers::invoice::tests::a_sender_is_named_as_a_person_would` (the shapes 1 to 4 and an ordinary sender), `readers::payslip::tests::an_employer_broken_over_two_lines_or_after_a_number_is_named_whole` (shape 5, a whole name and a name without a legal form unchanged), `naming::tests::a_sender_stored_with_its_contact_data_or_its_branch_is_named_clean` (shape 6, a model's sender, the owner's sender kept), `statements::tests::a_bank_whose_letters_stand_apart_is_joined_and_its_account_follows`, `readers::model::tests` (the model's sender cleaned). Generated corpus, `npm run measure -- --reader code`, compared with `measurements/synthetic-code.json`, the same as before: every field of the 25 invoices 25 of 25 (sender 25), of the 12 payslips 12 of 12 (employer 12), the file identical. Counts of the check in the commit.

## Decided

A branch after the legal form goes with what follows the legal form: "Beispiel Marktplatz EU S.à r.l., Niederlassung Deutschland" is named "Beispiel Marktplatz EU". The branch tells where a firm sits, not who it is, and the invoices of one firm should carry one name whichever branch sent them. Recorded in `knowledge/decision-names.md`.

## Out of scope

- Finding the bank as the sender of its transfer confirmation. The label line is skipped, the bank's name stands elsewhere on the page and is for the model or the owner.
- A name in capitals spaced apart ("B E I S P I E L"). No fragment goes on in lower case, so the line is left as it is rather than joined wrongly.
- The parties made earlier from an uncleaned sender. The documents find their party anew, a party left without documents or bookings stays until the owner merges or removes it.
