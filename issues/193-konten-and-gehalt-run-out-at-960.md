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

- [x] `npm run check:views` names no finding in Konten and "Gehalt", and no other.
  - Measured in the dev window (`?mock`, 960 × 600) with the Chromium of the container, which draws the stack of the window in Inter, as `system-ui` gives it there. Konten: the panel of the statements was 323 px wide in its column of 266 px. Its least width was its head: the title "Girokonto, Auszug für Auszug" (204 px) truncates, but a text that truncates still counts whole in the least width of its flex row, and with "Kontoart …" (79 px) and the padding that made 323. The column is a grid of one `auto` track, which takes that least width. The months, the rows of the accounts and the table took no part. "Gehalt": the page and the panel stayed inside (the panel ends at 936 px). What ran out was the table inside the panel's own scroll, 724 px in a panel of 680. At `min-w-max` the table is as wide as its widest content asks, and the widest "Überwiesen", "2.544,40 € (-50,00 €)" at 152 px, makes 1.2fr of 152 px, so every 1fr column took 127 px. So requirement 2 is answered in the table, not in the page around it.
  - The font: for Konten none plays a part, the title needs 204 px where 147 are left, more than any system font is narrower than Inter. For "Gehalt" it may: a font 9 % narrower than Inter would fit the invented amounts, which is not known for SF Pro or Segoe UI and was not measured.
  - What changed: the panel of the statements takes `min-w-0`, so it is as wide as its column and its title ends in "…". The table of "Gehalt" takes `min-w-fit` for `min-w-max`: as wide as the panel, wider only where the least widths of its columns need it, and then the panel scrolls as before. Where the column "Überwiesen" is then too narrow for an amount with its difference, the difference goes under the amount, flush right, and an amount never parts from its "€" (the core writes a plain space before it).
  - `npm run check:views` after the fix: 0 findings in 725 s, against the 4 of `main` in the same container (694 s).
  - Seen in pictures of the dev window, before and after at 960 × 600, after at the nine other sizes of the check, light and dark: Konten and "Gehalt" stay inside the window at 960, nothing overlaps. At 960 the title of the statements reads "Girokonto, Auszug …" and "September 2026" of its table "September …" (that cell had `truncate` and its title before), where before the whole panel ran out of the window. "Gehalt" shows the May row in two lines, "2.544,40 €" over "(-50,00 €)". At the nine other sizes the pictures are the same to the pixel as those of `main` but for the turning mark of "werden gelesen" in the sidebar. The step S of Konten at 1280 × 832 is as the decision describes it.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (496 files, 0 errors) and `npm test` (50 files, 377 tests) passed. `cargo test`: 683 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed by name as uid 65534.

## Out of scope

- The other faults of the block: #186 to #192.
