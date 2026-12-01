# #96 A long list scrolls and stays where it was scrolled

**Goal:** The opened list of a field that chooses scrolls with the wheel or the trackpad and stays where it was scrolled, while the keys still bring the row they move to into the list.
**Requirements**: FA-74 · **Depends on**: #74

Found by the owner on 2026-12-01 on the Mac in "Konten", all "Umsätze", in the field "Kategorie" of a booking with 28 categories. The opened list does not scroll, it jumps back. The cause stands in `src/ui/Choose.tsx`. The list was measured and placed on every change of the tinted row, and the row under the pointer tints itself. While the wheel scrolls the list, every row passing under the resting pointer became the tinted one, and each time the list grew to its full height for the measuring, which dropped the place scrolled to, and was scrolled to the hovered row. The list jumped back.

## Done when

- [x] The list is measured and placed when it opens, when its entries change and when the window changes its size, never when the tinted row changes, and the measuring keeps the place scrolled to.
- [x] Only the keys scroll the list to the row they move to: opening, the arrows, Home and End, the pages and typed letters. The row under the pointer is tinted and the list stays (`src/ui/chooseLogic.ts`, `moved` and `reveals`).
- [x] A test moves the tinted row by the pointer and by the keys and finds that only the keys scroll.
- [x] `npm run check:views` opens the category of a booking with at least 20 entries, scrolls it to its middle, moves the pointer onto a row there and fails when the list moved by more than 2 px after 200 ms, and when End does not show the last row. Its self-test plants a list that jumps back to its top on the pointer and finds it.
- [x] The stand-in of the core has 28 invented categories, as many as the owner has.
- [ ] Seen by the owner on the Mac in "Umsätze".

## Evidence

Built, 2026-12-01. `src/ui/pieces.test.tsx` (1 new, 13 in the file): the pointer passing three rows tints the last and scrolls nothing, the pointer on the tinted row changes nothing, a key scrolls again, also at an end. The probe "long" of `npm run check:views` with the old `Choose.tsx`: the list scrolled to 308 px jumped to 164 px, 1 finding. With the fix: 29 entries, 308 px before and 308 px after, the row tinted, End shows the last row. Its self-test finds the planted jump (308 px to 0 px) beside the other 8 plants. `npm run check:views` 0 findings, its self-test 9 of 9 plants found, `node scripts/check.mjs` 571 files, 0 errors, 223 window tests, 288 core tests.

## Out of scope

- The menu of the app (`Menu.tsx`) and the lists of the views, which are not measured on the pointer.
- Finding an entry by a part of its name instead of its beginning, #74 keeps the way of a native field.
