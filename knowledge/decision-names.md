# Decision: names by template

**Decided:** 2026-11-26 (#18, FA-23) · applies to `src-tauri/src/naming.rs`, `documents.name`, `documents.name_by_owner`, the settings `name.template.<kind>`

## Decision

- A document is named when it is filed (`checks::decide` calls `naming::name_document`). The name is built by code from the values that count (`checks::chosen`), never by a model. The file in the archive keeps its hash name, only `documents.name` changes.
- One template per kind, the defaults in `naming::default_template`, date first as the owner chose in 1.0:
  - invoice and receipt `{datum}_{absender}_{thema}`
  - payslip `{monat}_{absender}_Gehaltsabrechnung`
  - statement `{datum}_{absender}_Kontoauszug`
  - other and unknown keep the name of their file.
  The owner changes a template in "Namensvorlagen …" (setting `name.template.<kind>`), an empty one restores the default, and the filed documents of that kind are named again.
- Placeholders:
  - `{datum}`: the date as `YYYY-MM-DD`.
  - `{monat}`: `YYYY-MM`.
  - `{absender}`: the sender or employer as its name is cleaned (#110, below), without its legal form, for example GmbH, AG, KG, e.V., UG (haftungsbeschränkt) or GmbH & Co. KG.
  - `{thema}`: the first item of an invoice's table when code read one, for example "Beispiel Grafikkarte 16 GB" (#103), else the kind with its number, for example "Rechnung R-1".
  - `{nummer}`
  - `{betrag}`: the gross or the Netto as "1.234,56 €".

  An unknown placeholder or a template without any is refused with its reason.
- A placeholder without a value is left out with its separator. A name with no value of the document in it (only the kind's word) is no name: the document keeps the name of its file. So the statements keep their file names until stage 3 reads their dates and banks.
- Characters a file system of Windows, macOS or Linux refuses (`/ \ : * ? " < > |` and control characters) become spaces, spaces fold, dots and spaces at the end go, at most 120 characters. A property test holds that no name contains one.
- A name the owner types ("Umbenennen" in the preview) sets `name_by_owner` and is kept, no template writes over it. An empty name gives the document back to its template.
- When the readers read a filed document again (a higher `READERS_VERSION`, `readers::read_outdated`), its name follows its template with the new values, unless the owner named it. A sender that changed finds its party anew. Decided with #103 (2026-12-01), since a name by template carries no choice of the owner and a wrong sender read by an older reader should not stay in the name.
- The list shows the name, the preview the name and the original file name beside it.

## The topic of an invoice is what was bought (#103)

**Decided:** 2026-12-01. An invoice of a shop is told apart by what was bought, not by its number, "2026-11-10_Beispiel Händler_Beispiel Grafikkarte 16 GB" says more than "…_Rechnung DE6ABCDEFGH". So `{thema}` takes the first item of the table when the reader found one (`decision-reading.md`, #103), and the number stays in `{nummer}` for a template that wants it. A topic of one word ("Grafikkarte") counts as a value of the document, only the kind's word alone does not. The legal forms of Luxembourg ("S.à r.l.", "SARL") are left out of a sender like the German ones.

## A sender is named as a person would (#110)

**Decided:** 2026-12-01, on the owner's word ("die Benennung ist teilweise beängstigend"). The head line of a letter carries more than the name of its sender, and a text layer may space its letters apart. One function cleans every name as read (`readers::name::clean`), for the sender and the employer of the code, of the model and of the page image, for the bank of a statement read from a PDF, and for the sender a name and a party are made from (`naming::sender_of`). The rules are general, never by brand:

- Letters spaced apart ("M MS  E -Com merce  G mbH") are joined again only where the line shows the pattern: at least two single letters, at least two fragments going on in lower case, at least half the fragments of one to three letters. Words are the runs between two or more spaces. A line without such runs is one word, and a legal form glued to its end is set apart ("Beispielbank eG").
- A number of four or more figures before the name is a personnel or customer number and goes, one of five figures only before a legal form, else it is a postcode.
- The name ends at contact data (a phone with "T", "Tel", "Telefon", "Fax" or "+49", a mail address, "www.", "http"), at " · " or " | ", at "Seite <n>", at a postcode, at a street with its number and at ", Niederlassung …", and after its first legal form (GmbH, gGmbH, AG, SE, KG, KGaA, OHG, eG, e.V., e.K., UG, UG (haftungsbeschränkt), GbR, GmbH & Co. KG, S.à r.l., SARL, B.V., Ltd, Inc, LLC). The short forms count only in their own case, so a word "Ag" is none.
- **A branch goes with what follows the legal form.** "Beispiel Marktplatz EU S.à r.l., Niederlassung Deutschland" is "Beispiel Marktplatz EU" in a name. The branch tells where a firm sits, not who it is, and the invoices of one firm carry one name whichever branch sent them.
- Fewer than two letters left gives back the line as it was, so a name is never empty.
- A salutation ("Herrn", "Herr", "Frau", "An"), a title ("Rechnung", "Quittung", "Beleg", "Ausgabenbeleg", "Zahlungsbeleg", "Gutschrift", "Kassenbon"), a label of the owner ("Kontoinhaber", "Abgefragt von", "Auftraggeber", "Empfänger") and an address line are never the sender or the employer (`readers::head_line`), and below a salutation that stands alone the recipient's name is skipped too.
- An employer whose first line has no legal form is joined with its next line when that goes on with "-" or in lower case and only both give the legal form ("Beispiel Berufskleidungs" and "-Service GmbH").
- **The recipient is never the sender (#118).** Below a salutation standing alone the lines down to the postcode are the recipient's, at most four. A line with one of the owner's names (the other sides of the moves between own accounts, printed at least twice) and the lines down to the postcode are too. A form's line ("Mitarbeiter", "Name", "Kunde", "Unser Zeichen", "Ihr Zeichen", "Kontakt", "Auftragsart"), a request ("bitte"), a heading ("Datum", "Auftragsbestätigung", "Bestätigung", "Lieferschein", "Überweisung") and a line whose cleaned name has more than six words are no sender. An invoice's sender is the firm at its top, else the firm (with a legal form) after "Empfänger:", "Zahlungsempfänger:" or "Kontoinhaber:", else the head line. Capitals glued to a word by spaced letters are apart again ("VR Bank eG"), and a trademark's sign (®, ™, ©) is no part of a name.
- The owner's sender stays as typed. The spellings of bookings are folded as before (`parties::fold`, #98), the cleaning is no part of it.

`READERS_VERSION` 9 reads every document again once, so the filed ones follow their template and find their party anew. An account whose bank an older reader read spaced apart gets the bank cleaned, and its name with it unless the owner renamed it.

## Papers are named like invoices (#118)

**Decided:** 2026-12-01, on the owner's word ("Die Dokumente werden noch nicht richtig datiert und benannt"). The kinds of #99 (Lohnunterlage, Lieferschein, Bescheid, Vertrag) take the template `{datum}_{absender}_{thema}`, changeable in Einstellungen like the others. `{datum}` is the date the paper was written (field `date`), `{thema}` its title (field `title`, for example "Lohnsteuerbescheinigung", "SV-Meldung", "Kostenerstattung"), else the kind's word. The code reader of papers (`readers::paper`) reads them:
- **Date:** after a label ("Ausstellungsdatum", "Ausgestellt am", "Erstellt am", "Bescheiddatum", "Datum"); else after the town of a letter ("Beispielstadt, 14.03.2025"); else a date alone on its line; else the end of the period a line certifies. Page 1 only, and never a line of a birth.
- **Sender:** a name the archive read before, found on page 1 outside the recipient's address. The employers of the payslips come first, then the senders with a legal form of invoices and receipts. A name is found by its first two words side by side, so an employer a column breaks after two words is found. Else a head line with a legal form, else none.
- Why: the papers had no name. The names of the parties could not serve, since old readings left spellings that are headings.

## A mail is named by its sender, not by its head (#154, 2026-12-02)

Of the owner's mail texts, 23 were named by the head of their mail ("Von: Beispiel <…>", "Von"), by a mail address with its brackets, or by a refund's bank line with the masked account.

- The sender of a mail kept as its text is the name its "Von:" line shows (`readers::mail_sender`), after a seller, an invoicer or a payee its text names. A "Von:" line with an address alone names nobody, and the head of a mail (Von, An, Datum, Betreff, Anhänge) is never the head of a letter (`readers::mail_head`). Papers of a mail take the same sender.
- `name::clean` drops a leading "Von:" or "From:" and the bracket a cut address leaves ("Beispiel <", "Beispiel Verein ("). A text that is only an address stays as it was.
- A PayPal refund names who gives back ("Deine Rückzahlung über … von Beispiel Spiele wurde veranlasst").
- A number of the model with a "•" or with three words of letters or more is no number (`model::normalize`), and a number the model gave before that is refused now is dropped when the document is read again (`model::drop_refused_numbers`), so the bank of a refund no longer names it.
- Readers' version 13. On a copy of the owner's archive: 0 names of the head, an address or a masked account, from 23; no document changed its state.

## A sender is named as a person would, not by an address or a label (#157, 2026-12-02)

Readers' version 15.

- The lines of the recipient reach five lines below the owner's name, so a line of the other column between name and street no longer leaves the street to be the sender.
- A head line that ends in a legal form may have up to nine words; without one, six stay the limit.
- **Letters set twice** (`mend::undouble`): a document with three words or more whose PDF set a capital with its small letter twice ("ReRe") or a letter with its point twice ("r.r.") is read with them once, as a split one is read mended (#155).
- In a PayPal mail a label followed by a hyphen ("Händler-Transaktions-ID:") is no label.
- "Factura" heads an invoice and names no sender; "06-05-2027" is a date, day first; a street with its number after a comma ("Via Esempio, 12") is an address; "Contactos", "Contacto" and "Contact" are labels; "NIF" and "CIF" label a code.
- Not done: a Spanish invoice whose firm stands only in its mail and web address keeps a poor sender. Done by #158, below.

## A firm named only by its addresses (#158, 2026-12-05)

**Decided:** 2026-12-05, on the owner's word ("Spanischen Absender doch bauen"). Readers' version 19.

- When nothing names a firm (no seller, invoicer, "Bill to", firm with its legal form at the top or payee with one) and the document is no mail kept as its text, the sender of an invoice may come from its addresses (`name::firm_of_web`): the host a web address and a mail address share, else the one host of every web address when the document also has a mail of a firm, since a firm may write from the host of its group. Its name is the host without its top level, each part at a hyphen with a capital ("Ejemplo Coches" of `www.ejemplo-coches.es`).
- It is no firm when the line at the top names it (a word of it stands in the host, or the host in it: "Praxis Beispiel" and `praxis-beispiel.de` keep the name of the line), when the owner's name names it, when a host is a mail service (Gmail, GMX, Outlook and the like), or when a web address stands without any mail, so a link in a footer is never taken for the sender.
- Why not more: a web address alone or a name taken from any address would rename the many senders without a legal form whose name stands at the top. On a copy of the owner's archive of 246 invoices and receipts, 11 have such a host and 3 senders changed, each looked at: a phone line, a line of a service and a token without sense gave way to the firm. A host written together keeps its word as one ("Ejemplocoches" of `www.ejemplocoches.es`), the owner corrects it at the document.
