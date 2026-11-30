# #65 "Auswertungen" shows what the core already knows

**Goal:** The parties of a year, the whole salary and every savings hint stand in the window, each leading to its bookings.
**Requirements**: FA-65 · **Depends on**: #38, #39

Found by reading the code on 2026-11-27. The core computes more than the view shows. `evaluation_year` returns the parties of a year and nothing reads them, though FA-37 asks for sums "by category and by party". `salary_years` returns Brutto, every deduction and Netto per month, and the view draws the Netto only. Savings hints show as three lines of text that open nothing, the rest is cut off, and `dismiss_hint` is called nowhere, though FA-42 asks that each hint opens its bookings.

## Done when

- [x] A section "Größte Empfänger" lists the parties of the year by their sum, and a section "Einnahmen von" those of the income. A row opens the bookings of that party in that year.
- [x] The section "Gehalt" opens a page "Gehalt" under "Auswertungen": per month Brutto, each deduction and Netto, the sums of the year, a missing month named as missing, and the booking that paid a month with the difference when it differs. A month opens its payslip.
- [x] A page "Spartipps" under "Auswertungen" lists every hint with its numbers. A hint opens the bookings it rests on, "Ausblenden" dismisses it with "Rückgängig" in the same place, and the section in "Auswertungen" shows the three most pressing with "Alle n".
- [x] Each page says "keine Finanz- oder Anlageberatung" once where hints are shown (FA-42).
- [x] The paths read "Auswertungen › Gehalt" and "Auswertungen › Spartipps", and the quick search finds both pages.
- [x] Tests cover what the pages derive. `npm run check:views` opens both in light and dark with 0 findings.
- [ ] Seen by the owner on the real archive.

## Evidence

Built on 2026-11-30.

- The core: `BookingFilter.party` (0 for "Ohne Partei") and `BookingFilter.bookings` (exactly those, the bookings of a hint), the bookings that paid a month of the salary (`salary::Month::bookings`), `undismiss_hint` for "Rückgängig".
- `commands::money::tests::a_party_of_the_evaluations_opens_the_bookings_that_make_its_sum`: every party of an invented year, "Ohne Partei" and a refund among them, opens on its side the bookings that make its sum and count to the cent, a booking of the year before left out, and a list of bookings gives exactly those. `hints::tests`: "Rückgängig" brings a dismissed hint back. `salary::tests`: the booking that paid a month.
- The window: `src/evaluations/derive.test.ts` (the parties by side, "Ohne Partei" with 0, the name of a month).
- Seen on 2026-11-30 in the browser with the stand-in of the core at 1440 × 900: "Größte Empfänger" and "Einnahmen von" under the categories, "Gehalt" with "Alle Beträge", "Spartipps" with three of four and "Alle 4" and the notice. The page "Gehalt" with Brutto, Lohnsteuer, Netto and Überwiesen per month, a missing month as "fehlt", a difference of the booking in red, the sums of the year and "1 Monat fehlt", the path "Auswertungen › Gehalt". "Ausblenden" on the page "Spartipps" turned to "Rückgängig" in the same place, a hint opened exactly its 2 bookings in Umsätze with its mark.
- `npm run check:views` opens both pages (`view=evaluations&page=gehalt`, `page=spartipps`) in light and dark at the three sizes: 0 findings.

Deviation: the notice reads "Keine Finanz- oder Anlageberatung", once on Auswertungen beside the hints and once on the page "Spartipps". UNVERIFIED in the Tauri window and on the owner's archive, which has no payslip yet (`decision-salary.md`).

## Out of scope

- New kinds of hints: #39 owns them.
- The filters these jumps set: #64.
