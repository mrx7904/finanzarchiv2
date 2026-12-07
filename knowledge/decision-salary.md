# Decision: the salary comes from the payslips, a month without one is missing

**Decided:** 2026-11-27 (#35, FA-39) · applies to `src-tauri/src/salary.rs`, `src-tauri/src/commands/salary.rs`

## Decision

- **The filed payslips are the source.** Each amount is the value that counts for its field (`checks::chosen`: the owner's above the sender's own data, code, the text model and the image), never a mix of readers.
- **Nine amounts**, in this order and with these names: Brutto, Netto, Lohnsteuer, Solidaritätszuschlag, Kirchensteuer and the four social insurances (`salary::FIELDS`). A field a payslip does not print is absent, not zero.
- **By month and year.** A payslip counts in the month its period names (`YYYY-MM`). Two payslips of one month, two employers, are summed. A payslip without a period is left out of the months.
- **"fehlt", never zero.** Every month from the first payslip's to the last's is shown, a month without one is missing and has no amounts. Months before the first and after the last show nothing. A year counts its missing months.
- **The payout against the booking (#85).** What the bookings linked to the month's payslips brought (#24, active links) is held against what the payslip paid out (`auszahlung`), else its Netto, and a difference is named as the bookings minus that. A deduction or a refund after the Netto is no difference. With two payslips in a month each counts with its own payout, else its own Netto, and the two are added (#137): the fields summed first gave a false difference where one of two employers prints no payout. This stood in a comment of `src-tauri/src/salary.rs` alone and was written here by #178. The link of a payslip to its booking (`links`) looks for the payout too.
- **To the window** as `SalaryYearRow` (`salary_years`): cents as `i32` and as German text. The section is part of Auswertungen (#38), not a view of its own (`decision-views.md`). Since #65 it opens the page "Gehalt" under Auswertungen with every amount per month, the sums of the year and the bookings that paid a month (`Month::bookings`).

## Measured on 2026-11-27

`salary::tests` with invented payslips: the months of the range with one missing, the sums of a year and its missing count, the Netto against its booking with and without a difference, two employers in one month, a payslip not filed, the owner's value above the readers', no payslip at all.

A copy of the owner's archive (`examples/measure/` with `--reader salary`, counts in `measurements/private/`): **no payslip is in the archive yet**, so no month. The money in that comes monthly is found by #34 from the bookings.

**Open:** measured again once the owner has imported payslips.

## A month's bookings once, a payslip without a month told (#190, 2026-12-07)

- The bookings of a month are read once for all its payslips: each booking once, the oldest first, also with two payslips and a booking linked to both.
- A filed payslip whose month cannot be read still counts in no month, as decided above. It is no longer silent: `salary::of_period` names it (`without_month`), and the page "Gehalt" says beside the months that it counts in no month and opens it, so the owner can write its month. Decided on the owner's behalf, in place of guessing a month from another value.
