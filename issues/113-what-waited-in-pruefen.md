# #113 What waited in "Prüfen" without need is filed

**Goal:** A document waits in "Prüfen" only for a question the owner must answer: a real double, a value no reader can prove. Forms of the payroll, a letter of a health fund and invoices whose figures the code or the sum proves are filed by themselves.
**Requirements**: FA-14, FA-21 · **Depends on**: #99, #100, #109

Asked by the owner on 2026-12-01: "Prüfe bitte auch nochmal alle Dokumente, die in Prüfen gelandet sind, und behebe das." On a read-only copy of the archive 42 documents waited: 23 payslips (#109), 9 of an unclear kind (8 forms of the payroll that print only their values, a letter of the health fund), 9 invoices and a receipt. The invoices waited because the small model gave the gross as the net or the net equal to the tax over two lines, because a PDF spread the letters of "Bruttobetrag" apart, because a transfer's confirmation names its amount "Betrag", because a document without tax shows a table of rates, and because only the code found the gross of a travel booking; two invoices of the railway are a real double.

## Done when

- [x] A form of the payroll with values only is a payroll paper: a social insurance number without two words of a payslip, or the year's period "01.01.-31.12." beside a tax id of eleven figures. A letter with "Versichertennummer" and "Kostenerstattung" is a contract or a letter of an insurance.
- [x] The code reads a long label of the gross in a line whose letters are spread apart, and a bare "Betrag" as the last resort of the gross.
- [x] The model's net equal to its gross beside a tax is dropped, so is a net equal to the tax on any lines.
- [x] A tax with its rate that is contained in the gross adds up without a net; a tax of zero with the net equal to the gross adds up whatever rate stands beside it.
- [x] A gross the code read from a line only a gross is named by ("Rechnungsbetrag", "Gesamtbetrag", "Zahlbetrag", …), and that no model read, needs no second reader. Decided on the owner's word of #85 ("Rechnung reicht") carried to invoices; recorded in `knowledge/decision-checks.md`.
- [x] `READERS_VERSION` 9: every document is read again once at the next start, finds its kind anew and is checked again.
- [x] Tests with invented values.

## Evidence

Built, 2026-12-01. Tests in `kinds`, `readers::invoice`, `readers::model`, `checks`. On a copy of the owner's archive the 9 of unclear kind find their kind (8 payroll papers, 1 contract). Counts of the checks in the commit. What the model reads again shows only after the next start.

## Out of scope

- The two invoices of the railway with the same number and amount: a real double, the owner decides.
