# #92 Steuern in four steps: the return as its forms, each amount with its reckoning

**Goal:** Steuern shows the year as the forms of the return, each section with what counts in it and why, and with more room every section stands open at once beside the document, the tax profile, the months of payment and the next year, so the owner carries the year into the return without opening anything.
**Requirements**: FA-92 · **Depends on**: #84, #41, #58

The drafts are `Steuern13`, `Steuern1440`, `Steuern4K` and `Steuern5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). As of 0.7.0 Steuern is a list of sections of 380 px and the chosen section or the overview beside it, the year in the top bar and the notice in one line (`src/taxes/Taxes.tsx`, #41). The rules stand in `knowledge/decision-taxes.md` and are not changed by this issue: an assignment and never a copy, the year paid, sums and no tax, never presented as settled.

## What the owner asked for

On 2026-11-28: "Jetzt noch Konten und Steuern entwerfen", then "Nochmal ein Feinschliff bitte" and "mir gefallen die Lücken am unteren Bildschirm nicht und bei 13 Zoll musst du bitte nochmal schärfer nachschleifen". The two rules that follow, no gap at the bottom and the smallest step the sharpest, are written in #91 and hold here.

## What Steuern is for

Steuern is the year as it goes into the return: form, section, document, and for each document the reckoning of what counts. It says where an amount belongs and why it is this amount. It computes no tax and no refund, and every sum carries the notice. The documents themselves belong to Dokumente, their bookings to "Umsätze", and taking the year out of the archive as a file to #69.

## What each step shows

A step shows what the step below shows.

| Step | Draft | What stands open |
|---|---|---|
| S | `Steuern13` | The sections under their form with their sums, the two lump sums marked as coming from the profile. Beside them: "Werbungskosten" against the "Arbeitnehmer-Pauschbetrag" as one bar with a line, the chosen section with each document and its reckoning in one line, and "So zählt …" for the chosen document: category, gross, refunded, share, what counts, the tax year. The notice in one sentence. |
| M | `Steuern1440` | Every section of the year one below the other, as it is carried into the return. The list at the left also names the documents under each section. The chosen document with its page and the marked amount. The tax profile with the two lump sums written out as a reckoning. "Wann bezahlt wurde": the months of payment as a chart and a table. The notes. |
| L | `Steuern4K` | Every section in two columns without scrolling. Under them the same documents by the day they were paid, and the year beside the next one, section by section with the difference. The document also says which booking paid it, when it was assigned and when its share was changed. |
| XL | `Steuern5K` | The same as five columns side by side. |

## Done when

- [x] To verify first, and written into this file: what `tax_year` gives today for a section (its entries with the amount, the refund, the share, the labour share, what counts and the day paid) and what the view would have to derive. Whatever a draft shows that the command does not give is added to the core with its test, never computed in the window (`knowledge/conventions.md`).
- [x] The reckoning of an entry comes from the core as the parts it is made of and is written by the view in one line: "220,00 € × 20 % beruflich", "(1.440,00 € − 960,00 € erstattet) × 100 %", "nur der Lohnanteil: 310,00 € von 520,00 €". A test proves for each kind of `taxes::counted` that the parts give what counts, to the cent.
- [x] The two lump sums are written out the same way from the profile and the values of the year: kilometres, days, the rate or rates of the year, the employer's support, the cap. A test covers 2025 with its two rates, 2026, the cap without an own car and a year without values, which shows no lump sum and says so.
- [x] The bar compares "Werbungskosten" with the "Arbeitnehmer-Pauschbetrag" of the year: its parts are the sections in the ramp of #84, the line is the lump sum, and the words say what is above it or that the lump sum is not reached. A year without values shows the sum and no line.
- [x] The months of payment come from the core: for the year the count of documents and their gross per month, by the day paid or, where no payment was found, the invoice date with its note. The chart has its axis (#84). A month above the greatest line is cut at it and named in words with its amount.
- [x] The year beside the next one comes from the core: both years section by section with the difference, the running year named as running with its day. Where a section has a document in one year and none in the other, one sentence says so. Nothing is forecast.
- [x] The same documents by the day they were paid are the entries of all sections in one table, each with its section, and a test proves that the table and the sections hold the same entries and the same sum.
- [x] The document beside a section is its page at the width it is shown, asked once (#55), with the place of the amount marked where the archive stored it (FA-15), drawn by the piece of #57. From L on it says which booking paid it (#24) and, to verify first whether the archive keeps it, when it was assigned and changed. What the archive does not keep is left out.
- [x] Every part leads on, with the arrow back (#58): an entry to its document or its booking, the page to Dokumente, "Bezahlt mit" to the booking, a note to the entry it is about, a month of the chart to the entries paid in it.
- [x] Nothing of 0.7.0 is lost: the year in the top bar, "Beleg zuordnen …" with the dialog "Wofür zählt es bei der Steuer?", changing and removing an assignment, the tax profile with its fields and "Gesichert", the empty state of a year without assignments, the notes that never block.
- [x] The notice "Keine Steuerberatung, bitte alles selbst prüfen." stands in every step in sight without scrolling, and the sections carry the headings of the forms and never a line number (`knowledge/decision-taxes.md`). The check of the views fails where the notice is missing.
- [ ] The two rules of #91 hold and are checked: at the four reference sizes no column ends more than 24 px above the lower edge of the view, the tables share their height among their rows, and at M the last section is not cut off where the sections fit.
- [x] A year with one document shows it without stretching a row beyond its greatest height. The room that is then left goes to the profile and the notes, and where it still is not filled the view says in one sentence that nothing more is assigned for this year, with the button that assigns.
- [x] Each section says to a screen reader its form, its name, its sum and the count of its documents. The reckoning of an entry is read as a sentence. The bar says in words what it shows.
- [ ] Measured on a copy of the owner's archive, counts and times only: every command of the view answers in under 100 ms.
- [x] `npm run check:views` opens Steuern at the eight sizes of #84 in light and dark with 0 findings, with a year of nine sections and eleven documents and a year with none, and compares at the four reference sizes the blocks with the table above.
- [ ] Seen by the owner on the real archive, once the first assignments are made: a document of the owner's study stands with its own third, and the lump sums are those the owner reckons by hand.

## Evidence

Built, 2026-12-01.

What `tax_year` gave, verified first: for each section its entries with the amount, what counts, the day paid and the notes, and the year's sums. It did not give the parts of what counts (the share, the refund, the labour share), the lump sums in their parts, the months, the entries by day, the sums of the groups or the year beside the next one; all of these were added to the core. The archive keeps one time per assignment (`made_at`), overwritten on each change, and not the share before a change: "Zugeordnet oder zuletzt geändert" stands, the change "von 100 % auf 20 %" of the draft is left out.

- The core: `src-tauri/src/taxes/parts.rs` (`reckoning`, `commute`, `homeoffice`, `Year::months`, `Year::by_day`, `beside`), the entry keeps its assignment and `made_at`, the year its `below_pauschbetrag`; the command `tax_beside` and the rows of `tax_year` with the reckoning, the lump sums, the groups, the months and the entries by day (`commands/taxes.rs`). `taxes::tests` (4 new): the parts of every kind give what `counted` gives to the cent; the lump sums of 2025 with two rates, 2026, the cap without an own car, the Homeoffice cap and a year without values; the entries by day hold the same entries and sum as the sections, the months count by the day paid and by the invoice date; the year beside the next, a running and a past year, a section with a document in one year only.
- The window: `src/taxes/Taxes.tsx` by step, `src/taxes/steuern.ts` with its tests (4: the reckoning lines of the drafts, the lump sums with one rate, two rates, the cap and the support, the month cut at the axis, the sentence of a section in one year only). Seen in Chromium at 1280 × 832, 2560 × 1440, 3840 × 2160 and 5120 × 1440 with the invented year of the drafts.
- `npm run check:views`: 0 findings at the eight sizes in light and dark with a year of nine sections and eleven documents (`view=taxes`) and a year with none (`view=taxes&year=2024`), the blocks compared at the four reference sizes; it fails where Steuern shows no notice (a new plant). The plants of the notice and of the months of #87 now set their mark by `dataset` itself; the one of #87 had passed only because nothing was planted.
- cargo test 310 passed, vitest 261 passed, `node scripts/check.mjs` 0 errors with 24 self-tests, `check:views` self-test 23 ok.

In part, named here: an entry is chosen in the view and leads on through "In „Dokumente“ öffnen" or "Buchung öffnen", "Bezahlt mit" leads to its booking and a note to its entry; since 2026-12-01 a month of the chart marks the entries paid in it in the year and shows them alone in the table by the day paid, with "Alle Monate" to go back. The arrow back of #58 is the one the app gives every jump. At M the last section can scroll within the column of the year where the sections do not fit; the check measures that no column falls short of the bottom, not that the last section stands whole. Open: the measurement on a copy of the owner's archive, "Seen by the owner".

## Out of scope

- Taking the documents and the sums of a tax year out of the archive as files: #69. A button for it was drawn once and taken out of the drafts again.
- Proposing a category for a document by its words, the travel of a part-time study, meal allowances, the "Kontoführungspauschale", refunds that lower a later year: left out in `knowledge/decision-taxes.md`, each a later step when the owner asks.
- A tax, a refund or a rate: never (`knowledge/decision-taxes.md`).
- Konten in its four steps: #91.
