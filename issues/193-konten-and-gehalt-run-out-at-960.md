# #193 Konten and "Gehalt" stay inside a window of 960 × 600

**Goal:** At 960 × 600, in light and dark, Konten and the page "Gehalt" of Auswertungen stay inside the window, so `npm run check:views` finds nothing in them.
**Requirements**: FA-84 · **Depends on**: #182

Found by #182 on 2026-12-07: `npm run check:views` on `main` (`f524690`), in a container with its Chromium, names four findings and the branch of #182 the same four. #182 changes nothing the app shows, so the views stayed as they were and are named here. The same four stood already in the reports of #180 and #181, so they came before the block of clean code. Whether a font of the container that the owner's machines do not have is the cause is not known (#180 asked the same), so the work begins by running the check on a machine of the owner.

```
view=accounts 960×600 light: runs out sideways: section ends at 994 px
view=accounts 960×600 dark: runs out sideways: section ends at 994 px
view=evaluations&page=gehalt 960×600 light: runs out sideways: div ends at 980 px
view=evaluations&page=gehalt 960×600 dark: runs out sideways: div ends at 980 px
```

## Required

1. **Konten fits at 960 × 600.** A section of `src/money/Accounts.tsx` ends 34 px right of the window. The cause is found first (the least widths of the columns of the grid or of a row of an account, the fields of the months), then the least the view needs is taken back to what the window gives, and the step S of `knowledge/decision-views.md`, "Konten in four steps", stays as it is.
2. **"Gehalt" fits at 960 × 600.** The page of `src/evaluations/Pages.tsx` ends 20 px right of the window. Its table scrolls sideways inside its own panel (`overflow-x-auto`), so what runs out is the page around it, which is to hold the panel inside the window.
3. **Nothing else of the views changes** at the sizes the check measures.

## Done when

- [ ] `npm run check:views` names no finding in Konten and "Gehalt", and no other.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The other faults of the block: #186 to #192.
