# #107 Konten polished

**Goal:** Every state of Konten, "Umsätze" and "Wiederkehrend" stands on one grid, with its figures in columns, its full text on hover, a tint with room around the text of a row, and an empty, loading and failing state that says what to do, at every size from 1000 × 650 to 2560 × 1440 and in light and dark.
**Requirements**: FA-87, FA-91 · **Depends on**: #87, #91

Asked by the owner on 2026-12-01: "einen generellen Feinschliff bei Konten, was das UI angeht". Elsewhere the owner had noticed a control in a head that was not flush with the panels below it. Konten was gone through in the stand-in of the core (`?mock&view=accounts`, `&bookings=1`, `&bookings=4`, `&bookings=all`, `&recurring`, `mock=empty|error|slow`, the dialogs of #68 by hand) in light and dark at 1000 × 650, 1280 × 832, 1710 × 1112, 2560 × 1440, 3840 × 2160 and 5120 × 1440. The four steps, the drafts and what each view shows stay as #87, #91 and #101 built them; nothing was moved between views.

## Done when

- [x] The text of every row, head and filter of a panel starts at one edge, and a tinted row (chosen or under the pointer) has room around its text instead of ending at its first letter.
- [x] Amounts stand right-aligned in tabular digits in columns that keep their width from row to row.
- [x] A text that is cut shows in full on hover.
- [x] Loading shows gray rows in the shape of the list, a failure says so with "Erneut versuchen", an empty list says what to do (rules 14 to 16 of `knowledge/decision-views.md`), in Konten, "Umsätze" and "Wiederkehrend".
- [x] Nothing breaks or overlaps at 1000 × 650.
- [ ] `npm run check:views` opens "Umsätze" and "Wiederkehrend" empty, failing and loading for real, and passes: built, run by the coordinating session on the merged stack.
- [ ] Seen by the owner on the Mac.

## Evidence

Built, 2026-12-01. Every change with its reason:

Konten (`src/money/Accounts.tsx`)

1. The sum of all accounts keeps its place while it loads, where a lone "…" stood as large as the sum. The stand-in now gives the sum its text (`balances_by_month` gave "", so the sum was missing in every picture and run of the check).
2. A row of an account has 8 px of room around its text inside its tint, its text still flush with the head of the panel; before, the tint of the chosen row ended at the first letter of its name. The line between two rows is drawn inside that room and leaves out beside the chosen row.
3. The whole row of an account chooses it, and shows a tint under the pointer; before, only its name did and nothing showed that it could. The month fields and the balance lead on as before. The name shows in full on hover.
4. While the accounts load, four gray rows in the shape of an account stand (rule 15), not an empty panel under a "…".
5. A failure says its sentence with "Erneut versuchen" (rule 16). The legend and the row "Wiederkehrend" leave while no account stands, and the panel of the statements no longer says "Kein Konto gewählt" while the accounts load or failed.
6. "Noch keine Konten" offers the two first steps, "Kontoauszug importieren …" and "Konto anlegen …" (rule 14), and what the import queued stands under it (rule 19).
7. The statements at S give the month its room: at 1000 × 650 "Oktober 20…", "September …" and "Februar 20…" were cut, as month and balance had half the row each. The balance column takes the width of its figure, the column of the dot or the difference 4.5rem. The period shows in full on hover.
8. A row of the statements, a missing month and a move between own accounts take the same tint with room and the same inset line as an account.
9. "Zwischen den eigenen Konten": the count, the amount and "unsicher" stand in columns of fixed width, so the amounts stand under each other; at 3840 × 2160 "5.000,00 €" and "70,00 €" ended 67 px apart, as only the second row carried "1 unsicher". The list scrolls by itself. A pair shows in full on hover.
10. "Was den Konten fehlt" shows each sentence in full on hover; its "Auszug hinzufügen …" and the top bar share one way to import.

"Umsätze" (`src/money/Bookings.tsx`, `src/money/BookingDetail.tsx`)

11. The filters fold by the width of the list, not of the window (a container query): at 1000 × 650 the search was squeezed to nothing and its label "Suchen" lay under "Kategorie". Now the search stands above the four choices where the list is narrow, beside two of them from 576 px, and all five stand in one line from 1,024 px, which #101 gives the list at S on a wide window. Before, "Richtung" and "Beleg" took a line of their own under an empty cell at every width of S.
12. The filters, the heads of the months, the shares and the text of the rows start at one edge: 14 px into the panel at S (they were at 12, 10, 10 and 14 px), 18 px from M on (12, 16 and 18 px).
13. An empty list says why: "Keine Buchung passt" with "Alle Filter löschen" when a filter is set, "Noch keine Buchungen" without one; the line of counts leaves while it reads "0 Buchungen in 0 Monaten".
14. A failure of the list says its sentence with "Erneut versuchen".
15. The detail of a booking stands on its panel without a card of its own: the card doubled the padding (its text 32 px from the edge of a 340 px panel) and showed as a box in a box in dark.
16. "Für die Steuer …" and "Umbuchung nach …" stand on a line of their own under the category, the text of the first flush with the labels above; before, the second wrapped under the field of the category, 8 px off its edge by the padding of a plain button. "Seite zeigen" and "In Dokumente öffnen" are flush too.

"Wiederkehrend" (`src/money/Recurring.tsx`)

17. The sum of the month never breaks before its "€" (at 1000 × 650 it stood as "791,99" over "€"), the words beside it wrap under it, and it starts at the edge of the rows.
18. While the payments load or failed no sum stands; it said "0,00 € im Monat · 0 laufend" beside the failure. A failure says its sentence with "Erneut versuchen".

Shared and dialogs

19. `ListRow` and `DenseRow` (`src/ui/List.tsx`) show their full text on hover where it is cut. Nothing else changes in them, so the other views look as before.
20. The amount of the three dialogs of #68 ("Konto anlegen", "Startsaldo", "Buchung von Hand") carries "€" in its field and "Betrag" or "Startsaldo" as its label, in place of "Betrag in €".

The stand-in and the check

21. `list_booking_months` and `list_recurring` answer empty, failing and after 1.5 s under `mock=empty|error|slow` (`src/dev/mock.ts`). Since #87 "Umsätze" asks `list_booking_months`, so the check opened it "empty" with all its 306 bookings and never saw its empty or failing state.
22. `npm run check:views` opens "Wiederkehrend" empty, failing and loading too.

Seen in Chromium with the stand-in, light and dark, at the sizes above.

`node scripts/check.mjs` 660 files, 0 errors, 276 window tests, 330 core tests and 3 more. `npm run check:views` was not run in this change: the coordinating session runs it once on the merged stack. UNVERIFIED until then: the other views unchanged by the titles of `ListRow` and `DenseRow`, and the new runs of "Umsätze" and "Wiederkehrend" empty, failing and loading.

## Out of scope

- The preview of the page or the table of a statement: #102.
- The charts and their tooltips (`src/ui/Charts.tsx`, `src/evaluations/`).
- The line of the shares under a month: it is the draft `Ums13`.
- The names the stand-in gives an account opened by its number (`&bookings=4` shows "Konto" in the path): only the stand-in.
- What each step shows and where a view stands: #87, #91.
