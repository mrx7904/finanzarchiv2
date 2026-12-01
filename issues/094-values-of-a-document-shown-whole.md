# #94 The values of a document are shown whole

**Goal:** Beside the page of a document, every value it holds stands in full: the sender the owner gave, a long order number, an amount, each readable in the narrowest column the detail has.
**Requirements**: FA-88 · **Depends on**: #88, #61

Found by the owner on 2026-12-01 on the Mac, in the first archive read by the new build: in the column of the values the sender he had changed stood empty, and the number, the order, the net, the tax and the gross showed one letter and "…". A row held the name (96 px), the value, the mark with its word (96 px) and the buttons "Rückgängig" and "Ändern" on one line. In a column of about 380 px the buttons and the mark took all, the value got no width and was cut, a value of the owner with both buttons got none at all.

## Done when

- [x] A value has the whole width beside its name and wraps where it is long, never cut (`src/ui/Values.tsx`); its mark and its buttons stand on a line of their own under it, the buttons wrap below the mark where both do not fit.
- [x] The stand-in of the core holds a sender of the owner without a page and a long order number, so the check of the views sees what the owner saw.
- [x] `npm run check:views` fails when a value is cut or narrower than 48 px, and its self-test plants a cut value and finds it.

## Evidence

Built, 2026-12-01. Seen in the browser on the stand-in at 1000 × 650 and 1500 × 900, dark: the owner's sender and the order number wrap onto a second line, "von dir" stands whole, "Rückgängig" and "Ändern" beside it. Counts of the checks in the commit.

## Out of scope

- Which values a document shows and their order: #61 and #88.
