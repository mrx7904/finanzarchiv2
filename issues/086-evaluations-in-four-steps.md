# #86 "Auswertungen" in four steps

**Goal:** "Auswertungen" shows a year at a glance on the MacBook Air and, step by step, the weeks, the days, category by month, the way from balance to balance and five years side by side on the largest screens, every figure from the core and every figure leading to its bookings.
**Requirements**: FA-86 · **Depends on**: #84, #64, #65

The drafts are `Ausw13`, `Ausw1440`, `Ausw4K` and `Ausw5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). The owner on 2026-11-28 about the 4K draft: "gefällt mir auf jeden Fall sehr gut". The steps and the chart pieces come from #84. As of 0.7.0 the view is one column of sections with a sum per month (`src/evaluations/Evaluations.tsx`), and the core gives a year by month, by category and by party (`evaluation_year`).

## What each step shows

A step shows what the step below shows. "New" names what it adds or makes finer.

| Step | Draft | New in this step |
|---|---|---|
| S | `Ausw13` | The band of four key figures (income, spending, what is left, balance), each with its change. Spending per month stacked by category with the mark for income. The list "Wofür" of every category with its amount and its change to the year before, as the legend of the chart, and the share of recurring spending. The balance week by week. The five largest recurring payments month by month. "Auffällig" with three findings, and one row each for salary and savings hints. |
| M | `Ausw1440` | A fifth key figure (fixed costs) and a course of the months at each. "Wofür" as a table with share, change and a course per category. The salary per month as net and deductions. Every recurring payment month by month, with the months of the year named. |
| L | `Ausw4K` | Spending per week in place of per month. Category by month as a grid with the amount in each cell. "Vom Kontostand zum Kontostand": the balance of 1 January, income, each category, moves, the balance of today. The table of categories with the count of bookings and the year before. "Größte Empfänger" with count, sum, mean and course. The balance day by day with each account named. The salary split into net, taxes and social insurance. Every savings hint. A sixth key figure: spending without a document. |
| XL | `Ausw5K` | Five years side by side, each with its figures and its spending per month by category, the chosen year marked. The balance over five years day by day. The categories over four years in one table. |

## Done when

- [x] The core gives what the steps need, each as a command with its own type and nothing derived in the window (`knowledge/conventions.md`): spending per week by category, category by month, the bridge from balance to balance, the balance per day and per account, the figures of several years, the key figures with their change to the same period of the year before. To verify first in `src-tauri/src/evaluations.rs` and `balances.rs`: which of these exist already.
- [x] For a generated year a test in the core proves to the cent: the weeks of a year sum to its months, the cells of category by month sum to the row of the category and to the column of the month, and the bridge starts at the balance of 1 January and ends at the balance of the last day.
- [x] A change "to the year before" always compares the same period: January to October with January to October. A test covers a running year and a full one.
- [x] The rules of what counts are those of `knowledge/decision-evaluations.md`: moves between own accounts count in no income or spending and stand in the bridge as their own step.
- [x] The view draws each step as its draft, with the pieces of #84 only. At S nothing scrolls: the whole view fits 1280 × 832. From M on the view fits its reference size without scrolling.
- [x] Every figure opens the bookings it sums, with the arrow back (#64): a bar or a part of a stack its month or week and category, a cell of the grid its category and month, a step of the bridge its bookings, a row of "Größte Empfänger" the party in that year, a dot of a recurring payment its booking. A test in the core proves for the grid and for the weeks that the sum of the opened list equals the figure.
- [ ] A year without bookings, a year with one month, and an archive with one year show each step without an empty chart frame: what has no data is left out and the rest takes its room. The year chooser lists only years with bookings.
- [ ] At XL the five years are the five last with bookings, and fewer years take the room of five without stretching a bar beyond its greatest width.
- [x] "Keine Finanz- oder Anlageberatung" stands once where savings hints show (FA-42).
- [ ] Measured on a copy of the owner's archive, counts and times only: every command of the view answers in under 100 ms, and the view at L is drawn within 300 ms after the year is chosen.
- [x] `npm run check:views` opens the view at the eight sizes of #84 in light and dark with 0 findings, and compares at the four reference sizes which blocks stand there with the table above.
- [ ] Seen by the owner on the real archive at each of the four steps the owner's screens give.

## Evidence

Built, 2026-12-01:

- The core: `src-tauri/src/evaluations/steps.rs` with the commands `evaluation_steps` and `balance_days` (`commands/evaluations.rs`). What existed before: the year by month, category and party (`evaluation_year`) and the balances by month (`balances_by_month`), nothing by week, by category and month, no bridge, no change of the same period. The rules are recorded in `knowledge/decision-evaluations.md`, "The four steps of Auswertungen".
- `evaluations::steps::tests` (4 tests): on a generated year the weeks sum to the months and to the spending of the year, the grid to each category and each month; the bridge starts at the balance of 31 December before and ends at the last day, a move to an account without an opening a step of its own, no difference left; a running year compares to the same day a year before and a full one to its end, a category too. `commands::money::tests::a_cell_of_category_by_month_and_a_part_of_a_week_open_the_bookings_that_make_them_to_the_cent`: eight categories over 730 invented bookings, every fourth cell of the grid and every part of every fifth week, "Übrige" with `exceptCategories`, opened in "Umsätze" sum to the cent.
- The window: `src/evaluations/Overview.tsx` draws S, M, L and XL as their drafts with the pieces of #84, `data-steps` on the view and `data-block` on each block. Every part of a stack, a cell of the grid, a step of the bridge, a row of "Wofür", of "Größte Empfänger" and "Einnahmen von", a dot of a recurring payment and the figures of income, spending and fixed costs open their bookings or their page, with the arrow back. "Keine Finanz- oder Anlageberatung" stands once in "Auffällig".
- `npm run check:views` compares the blocks of each reference size with the table above and fails when a view built in steps scrolls there (two new plants in `--self-test`, 17 of 17 found). Seen in Chromium at 1280 × 832, 2560 × 1440, 3840 × 2160 and 5120 × 1440 in dark: nothing scrolls, the step is S, M, L and XL.
- Unused helpers of the old view left `src/evaluations/derive.ts`. "Einnahmen von" of #65 stands at L under "Größte Empfänger".

Open: a year without bookings, with one month and an archive of one year seen in the window (the stand-in has five full years); the measurement on a copy of the owner's archive (`evaluation_steps` is in `npm run measure`); "Seen by the owner".

## Out of scope

- The pages "Gehalt" and "Spartipps" under "Auswertungen": #65. This issue shows their sections and leads to them.
- Reading payslips right: #85.
- Printing or saving an evaluation as a PDF: stage 6 or an issue of its own.
- A period other than a year, such as a quarter or a free range: after the owner has used the steps.
