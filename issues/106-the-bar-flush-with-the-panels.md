# #106 The controls of the top bar end where the panels end

**Goal:** What stands at the right of the top bar ends flush with the panels below it, in every view.
**Requirements**: FA-84 · **Depends on**: #84, #86

Seen by the owner on 2026-12-01 in "Auswertungen" ("nicht bündig", with a picture of the right edge): the choice of the year in the top bar reached further right than the panels below. The bar had 16 px at its right (`pr-4`), every view has 24 px (`px-6`).

## Done when

- [x] The top bar keeps 24 px at its right on the Mac, as the views do (`TopBar` in `src/ui/AppShell.tsx`); with the window buttons of Windows it keeps none, as before.
- [x] Measured in the stand-in at 1730 × 1000, dark, "Auswertungen": the choice of the year and the panels end at the same pixel (1706).

## Evidence

Built, 2026-12-01. Counts of the checks in the commit.

## Out of scope

- A rule of the view check for flush edges: the panels of a view do not all reach its right edge by design (a list capped at its greatest width), so no general rule holds.
