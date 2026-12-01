# #93 A month of "Umsätze" is never shown twice

**Goal:** Scrolling "Umsätze" to its end loads the older months once each, however fast the end is reached again.
**Requirements**: FA-87 · **Depends on**: #87

Found on 2026-12-01 while checking #92 to #79: the log of `npm run check:views` held React's warning of two children with the key `2026-01`, right after the probes that scroll "Umsätze" to its end ("endless", "busy month"). `Bookings.tsx` asks for the months older than the last one shown and joins the answer after them. When the end of the list is reached twice before the first answer is shown, both asks start from the same month, and the second answer joins months that already stand. In the window that is a month shown twice, in React two rows with one key.

## Done when

- [x] An answer is joined to what stands without a month or a day that already stands (`src/money/loaded.ts`, `appendMonths`), and the newer month of the first answer stays.
- [x] A test joins two answers that start from the same month and finds each month once.
- [x] `npm run check:views` runs without the warning of a repeated key.

## Evidence

Built, 2026-12-01. `src/money/loaded.test.ts` (2): the older months follow those that stand, the newer month stays; two answers from the same month give each month once. The warning stood 3 times in the log of the view check before and 0 times after; `npm run check:views` 0 findings, `node scripts/check.mjs` 269 window tests, 0 errors.

## Out of scope

- Loading fewer months at once: #87 decided the count by the room.
