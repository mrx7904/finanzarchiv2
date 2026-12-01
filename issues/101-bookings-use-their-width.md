# #101 "Umsätze" use the width they have

**Goal:** At S the list of "Umsätze" grows to the greatest width of a row and the detail takes what is left beside it, so a window between two steps leaves no room empty at the right; "Wiederkehrend" does the same.
**Requirements**: FA-87, FA-91 · **Depends on**: #87, #91

Found by the owner on 2026-12-01 on the Mac, in "Konten › Alle Umsätze" at step S with the content of the window about 1,730 px wide: "ungenutzter Platz hier". The list stopped at 760 px and the detail at the width the owner gave it (340 px, at most 520), `grid-cols-[minmax(0,760px)_var(--detail)]` in `src/money/Bookings.tsx`. About 500 px stayed empty at the right. The 760 px of #87 are the greatest width of a month that stands as a column beside others from M on; at S there is one list, which only `--row-most` holds, as every list. "Wiederkehrend" (`src/money/Recurring.tsx`) held its list to `--row-most` and its detail to the given width, so from about 1,840 px of window the same room stayed empty there. The overview of Konten (`src/money/Accounts.tsx`) shares its whole width among its columns and had no such cap.

## Done when

- [x] At S the list of "Umsätze" grows to `--row-most` and the detail takes what is left, at least the width the owner gave it: `grid-cols-[minmax(0,var(--row-most))_minmax(var(--detail),1fr)]`. The grid gives the list its room first, so up to the greatest width of the list the line between them sets the detail exactly as before.
- [x] With the detail hidden the list stops at `--row-most`, and the room beyond stays empty at the right (rule of #84).
- [x] "Wiederkehrend" does the same, its detail up to 640 px: the history of twelve bars and its lines read no better wider.
- [x] The line between list and detail moves with the first pixel where the detail shows wider than it was given: a drag and the arrow keys start from the width it shows, held between its least and greatest width (`dragStart` in `src/ui/layout.ts`). A test gives the shown and the given width and expects where a drag starts.
- [x] M, L and XL stay as #87 built them: the months side by side, each at most 760 px, the detail at the width the step gives.
- [x] The check of the views holds the rows of a month to 760 px where the month stands as a column (`data-month-column`), and the one list of S to `--row-most` as every list. Its plant of the month carries the mark.
- [x] The check of the repository reads an issue from 100 on by its whole number: `scripts/check.mjs` took the file `101-…` for #01 and reported FA-01 to FA-03 as not listed by it.
- [ ] Seen by the owner on the Mac at about 1,730 px.

## Evidence

Built, 2026-12-01. Measured in Chromium with the stand-in of the core, the left and right edge of list and detail:

| Window | Before | After |
|---|---|---|
| 1280 × 832 | list 644, detail 340 | the same: the room is less than the greatest width of the list |
| 1730 × 1112 | list 760, detail 340, 334 px empty | list 1,094, detail 340, 0 px empty |
| 1920 × 1080 | list 760, detail 340, 524 px empty | list 1,200, detail 424, 0 px empty |
| 2560 × 1440 | 3 months side by side, detail 340 | the same |
| "Wiederkehrend" 1730 × 1112 | list 1,094, detail 340 | the same |
| "Wiederkehrend" 2560 × 1440 | list 1,200, detail 340, 724 px empty | list 1,200, detail 640, 424 px empty |

The line by its keys at 1920 × 1080: one press to the left gives list 1,184 and detail 440, two to the right 1,200 and 424 again; at 1730 × 1112 each press moves it by 16 px.

`node scripts/check.mjs` 659 files, 0 errors, 276 window tests (1 new: `dragStart`), 330 core tests and 3 more. Before the fix of `scripts/check.mjs` it reported 3 errors, FA-01 to FA-03 against #01. `npm run check:views` was not run in this change: the coordinating session runs it once on the merged stack. UNVERIFIED until then: the narrowed rule of a month and its plant.

## Out of scope

- The polish of the rest of Konten: #107.
- More months side by side or a wider month at M and above: #87 decided their count and width by the room.
