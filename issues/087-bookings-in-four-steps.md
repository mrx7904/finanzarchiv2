# #87 "Umsätze" in four steps

**Goal:** "Umsätze" is one list on the MacBook Air and, with more room, months side by side under a strip of the days, so the owner compares months at a glance and no row is longer than the eye reads.
**Requirements**: FA-87 · **Depends on**: #84, #58, #64

The drafts are `Ums13`, `Ums1440`, `Ums4K` and `Ums5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). As of 0.7.0 "Umsätze" is one list grouped by month whose rows take the whole width (`src/money/Bookings.tsx`), about 4,500 px at 5120 × 1440 (#84). The steps and the pieces come from #84.

## What each step shows

| Step | Draft | New in this step |
|---|---|---|
| S | `Ums13` | One list, months under each other. The head of a month carries its income and spending and one line of the shares of the categories. A row is day, party, purpose and amount. The detail of the chosen booking stands beside it. |
| M | `Ums1440` | Three months side by side as columns, the newest at the left, each scrolling by itself, with count, income, spending and what is left in its head. Above them a strip of the days of these months: spending per day, days with income marked. "Früher" and "Später" in the top bar move by one month. The detail counts the bookings of the chosen party in the months shown. |
| L | `Ums4K` | Four months. A row carries its category. The detail shows the document of the booking as a whole page. |
| XL | `Ums5K` | Six months. The detail shows the document small with its name, day, amount and state. |

## Done when

- [ ] The core gives the months as the view shows them: for a range of months the bookings of each, its count, its income, its spending, what is left and the shares of its categories, and the spending and income per day of the range. Filters of #64 count for all of it. Nothing is summed in the window.
- [ ] A test in the core proves for a generated year: the head of every month equals the sum of its rows to the cent, the days of the strip sum to the months, and a filter narrows rows, heads and strip alike.
- [ ] The count of months follows the room, not the step alone: as many columns as fit with a column at least 520 px and at most 760 px wide, three at the reference of M, four at L, six at XL. A test gives widths and expects the count.
- [ ] A month with more bookings than its column shows scrolls inside its column, the heads stand still, and the wheel over a column moves only that column. Measured with a month of 400 generated bookings: no frame over 50 ms while scrolling.
- [ ] "Früher" and "Später", and the keys the table of #72 names for them, move the range by one month. A click on a day of the strip scrolls its month to that day and marks it.
- [ ] A jump to one booking (#58) shows the month of that booking as the first column, the row chosen and its detail open.
- [ ] The arrow keys move the choice inside a column, and left and right move it to the nearest day of the neighbor column.
- [ ] A search or a filter that leaves bookings in few months shows only the months with hits, and says in the line of counts how many bookings in how many months.
- [ ] The detail is the one of #48 with what the step adds. The page of the document at L comes from the core at the width it is shown (#55) and is asked once.
- [ ] At S the view is as today but for the head of a month. No function of the list of 0.7.0 is lost at any step: the search, the category, the period, the sums, choosing a category at a booking, linking a document.
- [ ] `npm run check:views` opens the view at the eight sizes of #84 in light and dark with 0 findings, counts the columns at each, and fails on a row wider than 760 px.
- [ ] Seen by the owner on the real archive: three months side by side on the 1440p screen, and a jump from "Auswertungen" into one of them.

## Out of scope

- The filters themselves (a month, a range, the direction, an amount): #64.
- Bookings without a document and their filter: #63.
- Several accounts side by side instead of several months: after the owner has used the months.
