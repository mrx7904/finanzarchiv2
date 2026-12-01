# #109 A payslip proved by its sum needs no model

**Goal:** A payslip whose values read by code add up is filed without the model, and a deduction the model guessed beside it neither breaks its sum nor shows in the salary.
**Requirements**: FA-18, FA-21 · **Depends on**: #85

Asked by the owner on 2026-12-01 after the first start of the build with #85: "Prüfe bitte mal, warum die Gehaltsabrechnungen nicht richtig gelesen wurden." On a read-only copy of the archive 23 of 38 payslips still waited: the code read every value right and its sum added up, but the small model also gave a deduction the code had not read – the sum of the year's wage tax as a solidarity surcharge the slips do not print – and the check took it into the sum, which then failed.

## Done when

- [x] Where Brutto and Netto of a payslip come from the code, its sum takes only the deductions the code read (`checks::deductions_of`); the rule of #85 that the sum proves the code holds with it.
- [x] A payslip whose code values add up is not given to the model at all (`checks::payslip_adds_up_by_code`, the intake's `asked`): the sum is its second reader, and the small computer is spared.
- [x] Once at start, the waiting payslips are checked again, and a deduction only the model gave beside a sum the code makes is taken away (`checks::recheck_payslips_once`); a payslip the owner holds stays.
- [x] A test with invented values.

## Evidence

Built, 2026-12-01. `checks::tests::a_deduction_only_the_model_gives_beside_the_codes_sum_is_not_counted_and_taken_away_once`. On a copy of the owner's archive: 38 of 38 payslips add up by code; the 23 waiting are opened again once and then pass every check. Counts of the checks in the commit.

## Out of scope

- A payslip whose code values do not add up still asks the model and the owner as before.
