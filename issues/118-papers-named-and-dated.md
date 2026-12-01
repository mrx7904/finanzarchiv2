# #118 Every document is dated and named, the recipient is never its sender

**Goal:** A payroll paper, a delivery note, a notice and a contract get a date, a sender and a title and are named like an invoice. The sender of any document is never the owner's own address, a form's line or a heading. A date under its heading or with a symbol before it is found. A bank's statements carry one name.
**Requirements**: FA-18, FA-15 · **Depends on**: #99, #110

Seen by the owner on 2026-12-01: "Die Dokumente werden noch nicht richtig datiert und benannt". On a read-only copy of the archive:
- The 13 papers of the kinds of #99 had no name at all. Their kinds had no template and no reader.
- Six documents were named after the owner's street, after "Mitarbeiter: …", after "Auftragsbestätigung" or after a heading. A recipient's address without "Herrn" above it, or with a street no pattern knows, passed as the sender.
- Two invoices had no date. In one, "Datum" heads a column and its date stands two lines below, after a symbol. The other gives only a "Buchungsdatum".
- A bank's statements were named "VR Bank" 80 times and "VRBank" 30 times. The spaced letters "V R B a n k e G" were joined into one word.
- A trademark sign "®" was part of a name.

## Done when

- [x] The kinds Lohnunterlage, Lieferschein, Bescheid and Vertrag have the template `{datum}_{absender}_{thema}`, which the owner can change in Einstellungen.
- [x] A code reader of papers (`readers::paper`) reads:
  - the date, after its label, else after the town of a letter, else alone on its line, else the end of the certified period, never a date of birth;
  - the sender, an employer the payslips name or a sender with a legal form of the invoices found on page 1 outside the recipient's address, else a head line with a legal form;
  - the title of the paper (Lohnsteuerbescheinigung, SV-Meldung, Kostenerstattung …).
- [x] The recipient's address is never a sender. That covers the lines below a salutation that stands alone down to the postcode, and a line with one of the owner's names, as the moves between own accounts print them, with the lines down to the postcode. A form's line ("Mitarbeiter:", "Name:", "Kunde:", "Unser Zeichen", "Kontakt") is never one either, nor a request ("bitte"), a heading ("Datum", "Auftragsbestätigung", "Überweisung") or a line of more than six words.
- [x] An invoice's sender is the firm at its top, else the firm in "Empfänger:" or "Kontoinhaber:" of its bank details, else the head line.
- [x] A label standing alone finds a date that stands alone on one of the three lines below it, a symbol before it ignored. "Buchungsdatum" is the last label of an invoice's date.
- [x] Capitals that spaced letters glued to a word are apart again ("VR Bank eG"). A trademark sign is no part of a name.
- [x] The readers' version is 10, so every document is read and named again at the next start. A name the owner gave stays.

## Evidence

Built, 2026-12-01. Tests in `readers::paper::tests` with invented texts in the shapes of the owner's papers, and in `naming` and `readers::name`. The test of the date under its heading fails without the symbol fix. On the copy after reading again:
- every paper with text is named;
- the six wrong senders are right or empty;
- both invoices have their date;
- 110 statements are named "VR Bank", none "VRBank".

Counts of the checks are in the commit.

## Out of scope

- A delivery note that is only a picture: the model does not read papers.
- A form with no sender printed (an employer's expense form) keeps no sender.
- The names of accounts made before ("VRBank …1033"): the owner renames an account in Konten.
