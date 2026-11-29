# #64 The filters of "Umsätze": a month, a range, the direction, an amount

**Goal:** The owner narrows the bookings to what a question needs, and a figure of "Auswertungen" opens exactly the bookings it sums.
**Requirements**: FA-64 · **Depends on**: #48

As of 0.7.0 "Umsätze" filters by text, category and a whole year (`BookingFilter` in `src-tauri/src/commands/money.rs`). A month or a range is set only by a jump from "Auswertungen". No filter tells money in from money out, so "Einnahmen 2026" and "Ausgaben 2026" open the same list, and "Ohne Kategorie" opens nothing (`Evaluations.tsx`).

## Done when

- [x] "Zeitraum" offers every year, every month of the chosen year, and "Von … bis …" with two dates.
- [x] A filter "Richtung": "Eingänge", "Ausgänge", and "Umbuchungen" for the moves between own accounts.
- [x] The category filter gains "Ohne Kategorie".
- [x] The search finds an amount as typed ("34,12", "34") beside party and purpose.
- [x] A figure of "Auswertungen" opens the bookings it sums: "Einnahmen" the incoming ones without moves, "Ausgaben" the outgoing ones, "Ohne Kategorie" the bookings without one. A test in the core proves for a generated year that the sum of the opened list equals the figure to the cent.
- [x] Every filter set shows as a mark with "×" above the list, and "Alle Filter löschen" stands beside them when two or more are set.
- [x] The line of counts and sums follows every filter.
- [x] "Weitere laden" is replaced by loading while scrolling, and the count says how many of how many show.

## Evidence

- The core: `BookingFilter` gains `direction` ("in" and "out" counted as "Auswertungen" counts them, a refund lowers the spending, "moves" for the pairs between own accounts) and `withoutCategory`; a typed amount finds bookings of that amount in or out. `commands::money::tests`: for a year of 300 generated bookings with refunds, money out on a category of income, two moves and bookings without a category, the opened lists of "Einnahmen", "Ausgaben" and "Ohne Kategorie" on each side sum to the figures of `evaluations::year` to the cent and in their counts, the moves are 4 bookings, and an amount typed as printed finds its booking.
- The window: "Zeitraum" with every year, the twelve months of the chosen year and "Von … bis …" with two dates, "Richtung", "Ohne Kategorie", a mark with "×" for each filter set and "Alle Filter löschen" from two on, the count line "N von M Buchungen" with the sums of the filters, and the next rows load as the end comes near. "Einnahmen", "Ausgaben" and the bar "Ohne Kategorie" of "Auswertungen" open their bookings. `describe.test.ts` (3 new).
- Seen on 2026-11-29 in the browser with the stand-in: "Ausgänge" and "Ohne Kategorie" set two marks and "Alle Filter löschen", which cleared both; "Von … bis …" shows two dates. `npm run check:views` gains the probe "endless": scrolled to its end, the list shows all 306 invented bookings. UNVERIFIED in the Tauri window.

## Out of scope

- The filter by document: #63. The jump to one booking: #58.
- Exporting the filtered list: #69.
