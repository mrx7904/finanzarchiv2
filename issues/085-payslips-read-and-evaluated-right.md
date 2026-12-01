# #85 Payslips are read and evaluated right

**Goal:** Every payslip of the owner is read with the right month, Brutto, deductions, Netto and the amount paid out, is filed without a question where its numbers add up, and the salary of a year stands right in "Auswertungen".
**Requirements**: FA-85 · **Depends on**: #13, #35

Asked by the owner on 2026-11-28 ("da gab es noch ein paar Probleme mit Erfassung und Auswertung"). Which payslips went wrong and how is not written down yet, so the work begins by collecting it. The salary was never measured on real payslips: `knowledge/decision-salary.md` says "no payslip is in the archive yet", and the archive of the Mac holds none either. On the Mac the 12 payslips of the generated corpus did not get past the stage `model` (#76).

Read in the code on the same day, each a supposed cause to be held against the real payslips:

- The corpus has 12 payslips of one layout, a label and its amount in one line. `readers/payslip.rs` takes the last amount of the first line that carries the label. A payslip set as a table often prints the rate, the amount of the month and the sum of the year in one line, or the label and the amount in different lines.
- "Auszahlungsbetrag" and "Netto" are one field (`AMOUNTS`, "netto"). They differ whenever something is taken off or added after the Netto, such as savings paid by the employer, a company pension or an advance.
- The check `payslip_sum` holds Brutto less the deductions against the Netto. A benefit in kind, a tax-free part or a deduction after the Netto breaks that sum, and the payslip then waits each month.
- Two payslips of one month are summed as two employers (`knowledge/decision-salary.md`). A corrected payslip of the same employer for the same month would count twice.
- A payment once a year stands in its month like any other, so the month looks like a jump of the salary.
- The values of a payslip do not reach "Steuern", and the yearly certificate of the wage tax is no kind of its own.

## Done when

- [x] Collected first, with the owner: every payslip that was read or evaluated wrong, with what was expected and what stood there. It stands in `measurements/private/` outside the repository, and in this file as counts per fault, without a name or an amount.
- [ ] The owner's payslips with their right values are part of the private corpus (`CORPUS_PRIVATE`, `knowledge/decision-corpus.md`), at least one per employer and layout, a month with a payment once a year and a corrected one where the owner has them.
- [ ] Measured before any change with `npm run measure` on them: per field how many are right by code alone and with the model, and how many payslips are filed without a question. The numbers stand in `knowledge/decision-reading.md`.
- [x] The generated corpus gains at least three more layouts of payslips that carry the faults found, with invented values: a table with the sum of the year in the line, the label and the amount in different lines, a deduction after the Netto, a payment once a year, a corrected payslip.
- [x] To decide from the measurement and record in `knowledge/decision-reading.md` and `knowledge/decision-salary.md` before the reader changes: Netto and the amount paid out as two fields, what the check of the sum holds against what, how a corrected payslip replaces the earlier one of its month, and how a payment once a year is marked.
- [x] The reader by code reads a payslip set as a table by the columns of its lines (the places of the words are in the archive since #06), and never takes a rate, a base or a sum of the year for the amount of the month. Each case has a test with invented lines.
- [ ] The check of the sum passes for a payslip with a deduction after the Netto and with a benefit in kind, and still fails when an amount is read wrong. A property test proves both.
- [x] The booking that paid a month is held against the amount paid out, not against the Netto, in the link (`links::RULE_PAYSLIP`) and in the salary.
- [ ] In "Auswertungen" a month with a corrected payslip counts once, a payment once a year is named as one, and the sums of the year equal the last payslip's sums of the year where it prints them. A difference shows as a note at the year, never as a silent number.
- [ ] To decide with the owner and record in `knowledge/decision-taxes.md`: whether "Steuern" takes the wage tax, the solidarity surcharge, the church tax and the social insurances of a year from the payslips, and whether the yearly certificate becomes a kind of its own.
- [ ] Measured again after the change, on the private corpus: every field of every payslip right, at most one payslip in ten waits for the owner, and no payslip filed by itself carries a wrong value.
- [ ] Seen by the owner on the real archive: the salary of the last full year.

## Evidence

2026-12-01, with the owner's payslips (the owner: "Du darfst dir die Dokumente auch anschauen"): collected on a read-only copy of the archive, never in the repository. 40 payslips of one employer in two layouts; all 26 taken as payslips waited, 14 more were taken for other documents. Faults per count: the estimate of the Netto taken for the Netto 26, the sum of the year taken for the Brutto 26 (by code) and 3 (by the model), no month by code 23, a wrong month by the model 11, the additional contribution missing 3, a payout that differs from the Netto 37 of 40, a settlement of the wage tax 2. Decided with the owner: a sum read by code that adds up files a slip; the payout and a refund after the Netto are fields of their own (`knowledge/decision-reading.md`, `knowledge/decision-salary.md`). The reader by wage types and by a column of the year: 38 of 39 add up on the copy, the 39th is the yearly certificate, now another document. Not yet in a private corpus with `npm run measure`; the property test of a deduction after the Netto, a corrected payslip, a payment once a year and "Steuern" are open.

Before, 2026-12-01, what needs no payslip of the owner:

- The generated payslips of the five faults, apart from the corpus: `cargo run --example corpus -- --payslip-faults --out fixtures/payslip-faults` writes 9 payslips with invented values: a table with the rate, the month and the sum of the year in one line, the label and its amount in two lines, a deduction after the Netto (with the amount paid out in the truth), the first payslip of July and its correction, a payment once a year. Kept apart, so the measurements of the corpus stay as they are.
- Measured before any change (`measurements/payslip-faults/`, table in `knowledge/decision-reading.md`): by code brutto and each deduction 6 of 9, netto 4 of 9, the amount paid out and the payment once a year 0 (no field of the reader yet), while the text layer holds every value. This shows the supposed faults are real for such layouts; it does not stand in for the owner's payslips.

Open, and first: collecting the owner's faults and the private corpus, the measurement on them, and from it the decisions and the changes of the reader, the check of the sum, the link and "Auswertungen".

## Out of scope

- The page "Gehalt" under "Auswertungen" with every deduction per month: #65, which shows what this issue gets right.
- A model that fits the computer: #76.
- Correcting a single value at the payslip: #61.
