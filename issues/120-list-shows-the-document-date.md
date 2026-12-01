# #120 The list shows the date of the document

**Goal:** The grey line under the name of a document in "Dokumente" carries the date of the document, the same date its name carries. The day it came into the archive stands in the head of its values.
**Requirements**: FA-62 · **Depends on**: #62, #118

Asked by the owner on 2026-12-01: "ist das gewollt, dass die Daten da unten in grau nicht das Dokumentdatum sind? änder das bitte … "Eingefügt an" kann ja trotzdem bei den Metadaten bleiben". The line showed the day of the import for every document that was no invoice with a payment, so every statement read in again showed the same day.

## Done when

- [x] The day of a row is the date its name carries (`naming::filling`): the date of an invoice, else the date of a paper (#118), else the last day of a statement, else the first of the month of a payslip. The period filter, the column "Datum" and the order by day follow it.
- [x] The line under the name shows the kind and that day, the day paid or due of an invoice as before, the kind alone when the document has no date. Never the day it came.
- [x] The head of the values says "Eingefügt am" with the day it came.
- [x] A test of the core and a test of the line, the core test fails without the date of a statement.

## Evidence

Built, 2026-12-01. `commands::documents::tests::a_row_carries_the_date_its_name_carries_never_the_day_it_came`, `describe.test.ts` "has its kind and its own date as detail". Seen in the dev build with `?mock`. Counts of the check in the commit.
