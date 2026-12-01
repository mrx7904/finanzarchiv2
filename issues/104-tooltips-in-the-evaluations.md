# #104 Every mark of a chart tells its figure on hover and focus

**Goal:** A bar, a part of a stack, a point of a line, a cell of the grid and a step of the bridge in "Auswertungen" say what they are and their amount when the pointer rests on them or the keyboard reaches them, with the figure that helps the comparison their chart makes.
**Requirements**: FA-86, FA-84 · **Depends on**: #86, #84

Found by the owner on 2026-12-01: "bei den Auswertungen fehlen noch Tooltipps". The pieces of #84 (`src/ui/Charts.tsx`) gave a mark only its label for a screen reader and the native `title`, which the window shows after about a second, small, in the look of the system, and only on a mark that is a button or a box without parts. A part of a stack, a point of a line and a step of the bridge between its balances showed nothing at all, and no mark showed anything to the keyboard.

## Done when

- [x] One piece of the design system draws the tip of every chart kind of `Charts.tsx` (stacked bars, paired bars, the line, the grid, the bridge, the months of a recurring payment, the strip of days): `ChartTip.tsx`, its text and its place as pure functions in `tipLogic.ts`.
- [x] A tip says what its mark is (month and category, day, step), its amount in the window's German format, and where it helps the comparison: the other series and the distance of a pair, the share of a part in its column, the change since the point or the month before, where a step of the bridge leaves the balance. A short label under a column is named in full in its tip ("Januar 2026").
- [x] It shows on hover after 120 ms and at once from mark to mark and on keyboard focus, and goes on leave, blur, scroll, a change of the window's size and Escape. One tip stands at a time. The points of a line are found by the pointer along the line and by the arrow keys.
- [x] It stands beside its mark and never on it, inside the window, takes no pointer, so a click on a mark still opens its bookings; it reads in light and dark on the surface of the menu, and its fade stops under reduced motion.
- [x] The native `title` of the marks is gone, it doubled the tip.
- [x] It lies in a portal outside `figure[data-chart]`, so the rule of the chart colors of `scripts/check-views.mjs` holds unchanged.
- [x] Tests place a tip at every edge of a window without covering its mark and check the text of a tip for each kind.
- [ ] `npm run check:views` hovers the first and the last mark of every chart with an amount in "Auswertungen" at S, M and L and in "Umsätze" at M, and fails without a tip with an amount, with a tip outside the window, on its mark, twice or staying. Its self-test plants a tip pushed out of the window and a tip that never shows. Built, not run yet (UNVERIFIED).
- [ ] Seen by the owner on his archive.

## Evidence

Built, 2026-12-01. `src/ui/tipLogic.test.ts` (14): a tip above its mark and centered, below a mark at the top, beside a mark as high as the window, beside a column of bars at the height of its part, inside the window and off its mark at six edges, inside the window when no side has the room; the text of a whole column, a part with its share, a count, a pair with its distance, a point with its change, a cell with its change, a step of the bridge and a balance, a month and a day; the marks of a stack and of the bridge carry their keys and no `title`. Seen in the browser with the stand-in of the core at 1440 × 900 in light and dark and at 3840 × 2160: a part of a stack ("Mai 2026, Miete und Wohnen 612,86 €, Spalte zusammen 1.402,86 €, 44 % der Spalte") at the right of its column, a point of the line with its change since the week before, a cell of the grid above it, a step of the bridge with the balance before and after; focus, the arrow keys, Escape and scroll as described, one tip at a time.

The traceability of `scripts/check.mjs` read the number of an issue file by cutting its first digit, so `104-…` became #04 and took its place ("FA-07 names #04, which does not list FA-07"). It now reads the number whole (`#04`, `#104`). `node scripts/check.mjs` 662 files, 0 errors, 289 window tests, 330 core tests. `npm run check:views` and its self-test were not run for this change (UNVERIFIED): the view check runs once on the merged stack.

## Out of scope

- The small course beside a key figure and in "Wofür": it stands inside a button whose figure is its text, and has no marks of its own.
- The line of time of Start (#89) and the charts of Steuern (#92), which are drawn by their views and not by the pieces of #84.
- The pages "Gehalt" and "Spartipps", which draw no chart: every amount there stands as text in its row.
