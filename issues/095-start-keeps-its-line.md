# #95 Start keeps its line when a day is crowded

**Goal:** The line of time of Start keeps the room its chart needs however many documents came in on a day, and the list of the days at S names a crowded day in a few rows instead of listing it whole.
**Requirements**: FA-89 · **Depends on**: #89

Found on 2026-12-01 by the owner on the Mac, in a window of about 1000 × 650, at the step S, after an import of about 180 documents that all stand on "Heute". At S the right column holds the line and under it "Die Tage um heute". The line took only what the list left over, and the list took all its rows, so the panel of the line shrank to its padding and the chart, which never draws smaller than its least height, was drawn outside its panel over the list. The list itself named every document of the day, too much for a start page. From M on the same could happen when "Als Nächstes" grows tall, and in the lanes of the line a crowded day piled one mark per document on one spot.

## Done when

- [x] The panel of the line keeps at least the height the line needs at its step: the chart at its least (120 px) and what stands beside it, the lanes, the band of the months and the row of the days, plus the padding of the panel. The number comes from the line itself (`timelineLeast` in `src/start/Timeline.tsx`), so it follows when the line changes: 176 px at S, 386 px at M, 550 px at L and XL.
- [x] At S the list of the days gives way and scrolls inside itself; from M on the view scrolls when "Als Nächstes" and the line do not fit together, and the line is never pressed below its least.
- [x] At S a day shows at most 5 documents, the rest is one row "und N weitere Dokumente" that opens Dokumente. Payments stay as they are.
- [x] From M on, the entries of a day that find no row in their lane are one mark together ("59 weitere Dokumente am …"), which opens Dokumente, the bookings of that day or the recurring payments.
- [x] `npm run check:views` finds a line that runs out of its panel (rule "panel", planted in `--self-test`) and runs Start with a crowded day (`view=start&busy`, 60 invented documents more on today in `src/dev/mock.ts`).

## Evidence

Built, 2026-12-01. With the crowded day of the stand-in at S, before the change the panel of the line was 32 px high and the line ran 126 px out of it at 960 × 600, 1000 × 650, 1280 × 832, 1440 × 900 and 1920 × 1080; after it the panel is 176 px at 1000 × 650 and 960 × 600 and the rest of the height at 1280 × 832 and larger, and nothing runs out. At M in a window 600 px high the line keeps 386 px and the view scrolls by 166 px. `src/start/line.test.ts` (3 new): the first five documents and the count of the rest, the words for one and many, the least height of the line at each step. `npm run check:views -- --self-test` finds all 24 planted faults, the new one "the line runs out of its panel by 160 px"; `npm run check:views` 0 findings with `view=start&busy` at all ten sizes in light and dark; `node scripts/check.mjs` 324 core and 274 window tests, 652 files, 0 errors.

## Out of scope

- Which documents of a crowded day come first: the list follows the order the core gives.
- A period in Dokumente set by the row "weitere": Dokumente opens with its own filters, a jump with a day is not built.
