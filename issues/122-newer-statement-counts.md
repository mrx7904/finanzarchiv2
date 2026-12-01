# #122 Of overlapping statements the newer one counts

**Goal:** Where two statements of an account cover the same days, PDF or CSV, each booking of those days counts once, from the newer statement.
**Requirements**: FA-26, FA-27 · **Depends on**: #97, #115

The owner on 2026-12-01: "Kannst du bitte das einlesen von Kontoauszügen im Bezug auf Dopplungen fixen? Bei CSV oder PDF kann es sein, dass sich mal die Zeiträume überschneiden. Das aktuellere Dokument soll dann für die einzelnen Buchungen zählen." Before, two PDFs of one account were never joined, of two CSV exports the earlier one counted, and of a CSV and a PDF always the CSV.

## Done when

- [x] In the days a newer statement speaks for, the bookings of an older one give way, to their twin or, where the newer has none, to themselves. Newer is the later closing day, then the statement read later.
- [x] Statements of a bank's run that follow each other take no booking from each other, also not one the bank dated with the day of the old balance.
- [x] The result does not depend on the order the statements were read in, and the statements read before are joined anew at start.
- [x] Links, moves, the owner's corrections, tax assignments, the own category and "Braucht keinen Beleg" go with a booking to the twin that counts, and come back when the newer statement is removed.
- [x] Each statement still holds against the bank in Konten.

## Evidence

Built, 2026-12-01. Tests in `statements::tests`: `two_pdf_statements_that_overlap_count_each_booking_once_the_newer_first`, `two_csv_exports_that_overlap_count_each_booking_once_the_newer_first`, `the_newer_statement_counts_whatever_order_they_were_read_in`, `of_a_pdf_and_a_csv_with_the_same_closing_day_the_one_read_later_counts`. Each fails with the join left out, the PDF test also with the hand over left out. Counts of the checks in the commit.

## Out of scope

- A statement the owner marks as the one that counts against the rule.
