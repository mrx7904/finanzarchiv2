# #84 A larger screen shows more: the four steps of a view and the pieces they are drawn with

**Goal:** A view knows how much room it has and shows more with more room, in four steps from a MacBook Air 13 to a wide 5K screen, drawn with one set of chart pieces. This issue builds the steps, the pieces and the check. The views follow in #86 to #92.
**Requirements**: FA-84 · **Depends on**: #44, #45, #53, #74

## What the owner asked for

On 2026-11-28, in this order:

- "Layout overhaul": every screen "zwischen MacBook Air 13 Zoll und 5K Widescreen" covered, "intuitiv sowie visually pleasing", and "4K und 1440p bitte auch".
- After a first draft that only made the views wider: "Du hast nicht wirklich was neu gedacht, sondern einfach das Bestehende gestretched. Mir geht's vor allem darum, dass du den Kern der Grafiken variabel machst. Ich möchte nicht einfach etwas, was gerade gut aussieht, in größer skaliert haben, sondern mehr Informationen, sinnvoll natürlich, gut skaliert auf die verschiedenen Anzeigegrößen."
- "Versuch dich nicht so an dem Bestehenden festzuklammern, sondern denk vielleicht sogar nochmal neu."
- On the drafts: the 4K draft of "Auswertungen" "gefällt mir auf jeden Fall sehr gut", the 1440p draft "ist jetzt gut", the MacBook draft was reworked twice on the owner's word.

So this is no longer the fitting of widths the first cut of this issue described. A view may be arranged anew where a larger screen gives room for more.

## The draft

The twelve drafts lie in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md), three views at four sizes, with invented data, in dark. They are the reference of this issue and of #86, #87 and #88. The drafts of Start, the chat, Konten and Steuern in the same folder belong to #89 to #92. A session that builds one of them opens the draft first, at its real size, as the README there says. Where an issue and a draft differ, the issue holds and the draft is put right in the same change.

Seen before the drafts, on 2026-11-28 in Chromium with the stand-in of the core: at 1470 × 956 Dokumente and "Umsätze" read well. At 5120 × 1440 "Auswertungen" and "Start" are a column of about 1,100 px in the middle with about 2,000 px of nothing at each side, a row of "Umsätze" is about 4,500 px long, and the page of a document stands alone in about 3,200 px. `npm run check:views` opens no window wider than 2,560 px (`scripts/check-views.mjs`, `SIZES`).

## The idea, as rules

1. **More room, more to see.** A step shows everything the step below shows, and more. Nothing is only made larger. A chart gains a finer grain (month, then week, then day), a further dimension (the sum, then by category, then category by month) or a longer span (the year, then with the year before, then five years).
2. **Four steps.** S, M, L and XL, by the room the view really has after the size Klein, Mittel or Groß of #53.
3. **The owner never chooses a step.** It follows the window. Dragging the window through a threshold keeps the chosen row, the chosen period and the place scrolled to.
4. **Between two reference sizes** a view keeps the step below and lets its columns grow to their greatest width. What is then left stays empty at the right. No row of a list or table grows beyond its greatest width.
5. **One vocabulary of charts**, the same in every view and step (below).
6. **The frame stays.** The sidebar, the top bar, the place of every action and the rules of lists, states and amounts of `knowledge/decision-views.md` hold. What changes there is named in "Done when".

## The steps

| Step | Room of the view (window less sidebar) | Reference of the draft |
|---|---|---|
| S | less than 1,800 px wide | MacBook Air 13 at 1280 × 832 |
| M | from 1,800 px wide | 2560 × 1440 |
| L | from 3,000 px wide and from 1,800 px high | 3840 × 2160 |
| XL | from 4,200 px wide | 5120 × 1440 |

A window wide enough for L but lower than 1,800 px, such as 3440 × 1440, takes M. The numbers are those of the drafts and are to be held against real windows: "To verify" in "Done when".

## The vocabulary of charts

As drawn in the drafts (`docs/entwurf-layout/mock.css` is the drawing aid, not the source):

- **Categories are a ramp of six grays**, darkest for the largest, always in the same order. The list of categories beside a chart carries the same swatches and is its legend.
- **Color means a state, never a category.** Green marks income and a change for the better, red a change for the worse and what is overdue, yellow a changed amount and the place of a value on a page. Nothing else is colored (`knowledge/decision-ui-libraries.md`, "Graphit").
- **Every chart with an amount has an axis:** labelled lines at round amounts, the zero line stronger. No bar without a scale.
- **Bars are slim** with a greatest width, and the room between them grows instead. A stack has 2 px between its parts and a rounded top.
- **A course over time is a line** with a soft area under it, never a row of blocks.
- **Key figures stand in one band,** each with its value, one small mark for the change, and from M on a course of the months.
- **Amounts and days are tabular figures.** A table has a head, a row of 32 to 44 px, right-aligned amounts.
- **The room between panels** is 14 px at S and 20 px from M on, the padding of a panel 14 to 18 px at S and 18 to 24 px from M on.

## Done when

- [ ] To verify first, with the numbers recorded in `knowledge/decision-views.md`: the room of a view on the owner's screens (MacBook Air 13 as it comes and with more room, the 1440p screen, the 4K screen at the scaling the owner uses, the wide 5K screen), read in the installed app at Klein, Mittel and Groß. The thresholds above are set from that, so that each of the owner's screens takes the step drawn for it.
- [x] `src/ui/` has one piece that tells a view its step from the room it has, not from the window (the sidebar may be a rail, a column may be folded, #53). A test gives widths and heights at and beside every threshold and expects the step.
- [x] The chart pieces exist in `src/ui/` and stand in the showcase in light and dark, each at a narrow and a wide size: the axis with its lines, the stacked bars with the mark for income, the paired bars, the line with its area, the small course, the band of key figures, the mark of a change, the grid of category by month, the bridge from balance to balance, the row of months of a recurring payment, the strip of days. Each takes its data ready from the core and computes nothing but its geometry.
- [x] To decide with the skills `frontend-design` and `ui-libraries` and record in `knowledge/decision-ui-libraries.md` before the pieces are written: drawn by hand as `src/evaluations/charts.tsx` does today, or with a piece of the six sources. No new package without its row there.
- [x] The ramp of the categories and the three state colors are tokens in `src/ui/tokens.css`, in light and dark. The contrast of each gray of the ramp against the panel and against its neighbor in a stack is measured in `src/ui/tokens.test.ts`.
- [x] Every chart piece says what it shows to a screen reader in one sentence with its figures, and its parts are reached by the keyboard where they lead somewhere.
- [x] `knowledge/decision-views.md` says what holds now: the four steps with their thresholds, the vocabulary of charts, that an overview is no longer one column of about 1,120 px from M on, and that rule 4 ("Nothing is centered but an empty state") holds at every step. `docs/entwurf-ansichten.md` points to the new draft.
- [x] `npm run check:views` opens every view at 1280 × 832, 1470 × 956, 1710 × 1112, 1920 × 1080, 2560 × 1440, 3440 × 1440, 3840 × 2160 and 5120 × 1440, in light and dark, and fails on: a step other than the one the table gives, a row of a list or table beyond its greatest width, a view that leaves more than a third of its width empty at its reference size, a chart with an amount and no axis, a color outside the ramp and the three states inside a chart. Each rule has its probe that proves it can fail.
- [x] Dragging the window from 1,280 px to 5,120 px and back, in the check of the views: no view loses its chosen row or period, and nothing runs out sideways at any width in steps of 40 px.
- [x] The views not drawn in the draft (Prüfen, Wiederkehrend, Bestellungen, Einstellungen), and Start, the chat, Konten and Steuern until #89 to #92 are built, hold rule 4 of this issue at every size: their rows and columns stop at their greatest width. Their own steps are not part of this issue.
- [ ] Seen by the owner in the showcase on the MacBook Air and on the largest screen, in light and dark.

## Evidence

In part, 2026-11-30:

- `src/ui/step.ts`: `stepOf` and `useStep` tell a view its step from the room of its own element; `src/ui/step.test.ts` gives widths and heights at and beside every threshold, the wide but low 3440 × 1440, and each reference size less the sidebar.
- The ramp `--cat-1` to `--cat-6` and the three states (`--ok`, `--danger`, `--warn`) in `tokens.css`, light and dark; `tokens.test.ts` holds each gray at least 1.5 to 1 against the panel and 1.4 to 1 against its neighbor in a stack, the strongest first (light 17.7 down to 1.55, dark 16.1 down to 1.75).
- Decided and recorded: the pieces drawn by hand (`decision-ui-libraries.md`, "The chart pieces of #84"); the four steps and the vocabulary (`decision-views.md`, "The four steps of a view"). `docs/entwurf-ansichten.md` already points to the new draft.

In part, 2026-12-01:

- `src/ui/Charts.tsx` draws the eleven pieces by hand: `Axis`, `StackedBars` with the green mark of the income, `PairedBars`, `AreaLine`, `Course`, `FigureBand`, `ChangeMark`, `CategoryGrid`, `Bridge`, `MonthDots`, `DayStrip`. Where a mark stands and the sentence it says come from `src/ui/chartGeometry.ts`, which computes no sum of the archive. Each piece is a `<figure>` with `data-chart` and one sentence with its figures, and every piece with an amount has `data-axis`, so the check of the views can find both. Where a part leads somewhere (`onChoose`), the parts are buttons reached by one stop of Tab, and the arrows, Home and End move between them (Up and Down by a row in the grid).
- The showcase has the page "Diagramme": each piece in a column of 420 px and in the rest of the window, in light and dark. The wide field tells its step, and the band of key figures shows its courses from M on. Seen in Chromium at 1920 × 1080 (S) and 2560 × 1440 (M), light and dark. The arrows, Home and Enter were tried on the stacked bars.
- `src/ui/charts.test.tsx` (17 tests) covers the axis, the stack, the bridge, the steps of the grid, the course, the sentences, the axis in every piece with an amount and the one stop of the keyboard. `tokens.test.ts` now also holds the figures of the grid at 4.5 to 1 on each gray of the ramp. That test failed on the dark `--cat-4` (`#74747d`, 4.21 to 1), which became `#6e6e77` (4.59 to 1, 1.42 to 1 beside `--cat-5`).
- `euros` moved from `src/evaluations/charts.tsx` to `src/ui/amount.ts` with `wholeEuros` for the labels of an axis, so that a chart, a list and a figure write an amount alike.

Open: the check of the views at the eight sizes with its probes, the drag through the thresholds, rule 4 for the views without steps. Needing the owner: the room on his screens and "Seen by the owner" in the showcase.

In part, 2026-12-01, later:

- The AppShell measures the step of every view on its frame (`data-step`, `ViewStep`, `useViewStep` in `src/ui/step.ts`), so a view built in steps reads it and the check sees it.
- `npm run check:views` opens every view at the eight sizes and the two of before, in light and dark, and fails on the five rules of "Done when", described in `knowledge/decision-views.md`, "The check of the views". The greatest widths are tokens (`--row-most` 1,200 px, `--table-row-most` 2,400 px). The rule of the empty third holds for a view marked `data-steps`, which #86 to #92 set as they build each view in its steps. It drags the window from 1,280 to 5,120 px and back by 40 px in five views. `--self-test`: 15 of 15 plants found, among them the six of #84 and the drag.
- The first run found the rows of "Umsätze" and "Wiederkehrend" 4,476 px wide at 5120 × 1440. Their list column stops at `--row-most` now.
- On this Mac without Chrome or Edge the check takes the Chrome for Testing in the cache of Playwright.

Open, needing the owner: the room on his screens at Klein, Mittel and Groß, and "Seen by the owner".

## Out of scope

- "Auswertungen" in its four steps: #86.
- "Umsätze" in its four steps: #87.
- Dokumente in its four steps: #88.
- Start in its four steps: #89. The chat: #90. Konten: #91. Steuern: #92.
- Steps of their own for "Prüfen": cut after the owner has used the views above.
- A window narrower than 960 px, and touch.
