# #112 A dropdown of the years and a switch to a period

**Goal:** "Auswertungen" chooses its year from a dropdown of every year with bookings, and a switch beside it turns the choice into the months from one to another, every figure following.
**Requirements**: FA-86, FA-37 · **Depends on**: #86

The owner on 2026-12-01: "mach bitte bei den Auswertungen anstelle der Jahresauswahl ein Dropdown mit den Jahren und einem Switch zu einer Zeitraumauswahl". Until then the top bar of "Auswertungen" held a segmented choice of at most five years, and every command of the view took a year.

## Done when

- [x] The top bar holds a dropdown of every year with bookings, newest first, and at its right end the switch "Zeitraum"; switched on, two fields of months "von" and "bis" take the place of the dropdown. No button stands there, and the switch ends where the panels end (#106).
- [x] The switch and the months stay when the view is left and opened again and after a restart; the year stays while the app runs.
- [x] Every figure of the overview and the page "Gehalt" follows the period: the commands `evaluation_period`, `evaluation_steps` and `salary_period` take `from` and `to` as months, a year being its twelve months, so a year is counted by the same code as a period (`knowledge/decision-evaluations.md`, "Years and periods").
- [x] A period compares with as many months just before it ("zum Zeitraum davor"), a year with the year before exactly as #86 did ("zu 2025").
- [x] Rust tests for a period across the end of a year and for a period of one month, window tests for the months offered, the start, the order of the two months, the labels and the words.

## Evidence

Built, 2026-12-01. `evaluations::steps::tests` 7 (2 new for a period over the new year and one of a single month, 1 new for `Period` itself), `src/evaluations/period.test.ts` 5. Seen in the stand-in at 1280 × 832 light and 2560 × 1440 dark: the year 2026, December 2025 to December 2026 and March 2026 alone; at 2560 px wide the switch and the panels end at 2536 px. `node scripts/check.mjs` passed: cargo 346 passed and 5 ignored, 3 more in the integration tests, 297 window tests in 44 files, 0 errors of typecheck and lint, every command's failure read. `node scripts/check-views.mjs --still` 0 findings, 19 marks of the charts hovered.

## Out of scope

- Presets such as "Letzte 12 Monate" beside the two month fields: the decision says why.
- A period by days: the figures are of whole months, as the charts are.
- "Spartipps", which hangs on no period.
