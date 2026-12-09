# #206 A depot finds its deposits and keeps its values by day

**Goal:** After the owner made a depot by hand, the app offers the bookings that paid into it as moves, so none of them stays spending, and the owner keeps what the depot is worth as a list of values, each with its day, that can be added to, changed and removed.
**Requirements**: FA-94, FA-28 · **Depends on**: #160

The owner on 2026-12-08: "Ich habe Geld auf ein Depot abgebucht bekommen, und dieses per Hand angelegt. Ich kann die Kontostände des Depots nicht mit Zeitstempel aktualisieren und der Wert wird als Ausgabe angezeigt."

## What stands today (read on 2026-12-08, the code of 0.9.1 and the owner's archive as counts only)

What #160 built is there: "Umbuchung nach …" with "Künftig immer" at a booking, and "Wert am …" at a depot (`src-tauri/src/depot.rs`, `src/money/HandDialogs.tsx`). In the owner's archive on that day the depot exists as an account by hand of the kind Depot with a "Startsaldo" of the owner, and it has no booking, no value, no move into it and no rule. The owner made the depot and found neither of the two steps. Why, from the code:

1. **Nothing leads from the depot to the booking that paid into it.** A debit of the current account stays an ordinary booking until the owner opens that booking in "Umsätze" and finds "Umbuchung nach …", a plain button in its detail (`src/money/BookingDetail.tsx`). Until then it counts as spending, in the owner's archive under the category "Sparen und Anlegen", which is a category of money out. Making a depot says nothing of this and offers no booking.
2. **"Konto anlegen …" asks a depot for a "Startsaldo"** (`CreateAccount`), the word of an account with bookings. Whether that is what was paid in or what the depot is worth is not said. It can be set once and changed, never kept as a course.
3. **"Wert am …" is hard to find and shows one value.** It is a small button in the panel of the statements in Konten, only while the depot is the chosen account (`Depot` in `src/money/Accounts.tsx`). Its dialog opens on today with the last value, and only the last value can be removed. The values before it are kept in `depot_values` and shown nowhere, so the owner sees no list of values with their days and cannot correct an older one.
4. **Where the owner saw the value "als Ausgabe"** was not seen by the session. The archive holds no value of the depot, so what showed as spending is the debit of point 1, or the opening balance in some view. The session that works this issue reproduces it with invented values and names the view.

   **Answered on 2026-12-09** (`depot::never_counted::an_unmoved_deposit_shows_in_the_bridge_as_spending_and_the_value_as_a_difference_to_the_bank`, invented values): a depot made with an amount on the day of a savings plan whose debit stays unmoved. **Auswertungen** shows the debit as spending: in the figure "Ausgaben", in the category "Sparen und Anlegen" (the category of its party, as in the owner's archive, where the bookings have no category of their own) and as a step of spending in the bridge "Vom Kontostand zum Kontostand", while the amount of the depot, which has no booking, stands in that bridge as "Abweichung zur Bank". **Start** counts the same debit in "Ausgaben je Tag" of its day. So it is the debit, not the opening, that was spending: what the owner paid into the depot is the depot's value, and it showed as spending because nothing led from the depot to the debit (point 1). The fix is the proposal of requirement 1: once the deposit is moved, the bridge has neither the spending nor the difference (`the_proposed_deposits_moved_leave_only_the_purchase_in_the_bridge`).

## Required

1. **A depot offers its deposits.** Once a depot by hand exists, the app looks for bookings that may have paid into it: money out of an own account, half of no move, never one the owner took back, whose party or category says saving or investing, or whose payee the owner already moved once. They stand at the depot in Konten as "Einzahlung?" with day, payee and amount, each with "Ja, Umbuchung" and "Nein", and "Künftig immer" as #160 has it. The app proposes and the owner says yes: which fund company belongs to which depot is no sure case, so nothing is moved by itself before the first yes. A "Nein" is kept and not asked again.
2. **Making a depot leads on.** After "Konto anlegen …" with the kind Depot the window opens the depot in Konten with its proposed deposits and "Wert am …", so the two steps stand where the owner is.
3. **What still counts as spending is said.** While proposed deposits wait, the depot shows how many there are, and the count goes when they are answered.
4. **The first value has its own word.** For a depot "Konto anlegen …" asks "Wert" and "am", not "Startsaldo", and stores what the owner types as the depot needs it. Whether that is the opening balance, the first value or both is decided in `knowledge/decision-statements.md` with the reckoning of #160 ("the last value entered up to that day plus the deposits and withdrawals after it"), so a depot made with a value and then paid into never counts a deposit twice.
5. **The values as a list.** The depot shows every value with its day, newest first, at every step of Konten. "Wert am …" adds one on any day from the opening on, also a past one. Each row can be changed and removed, not only the last. A value of a day that has one replaces it, as today.
6. **The course follows the values.** The balance of the depot over time (`balances`, #36) and the sum of all accounts take each value from its day on, and a test proves it for a value before, between and after deposits.
7. **A value is never spending or income.** Tests prove for a depot with an opening, two deposits and three values that no sum of `evaluations`, no figure of Start, no recurring payment, no savings hint and no lookup of the chat counts a value, a change of value or a deposit that is a move as money in or out. Where point 4 of "What stands today" finds a view that does, it is fixed with its test.
8. **A move leaves its category.** A booking moved into the depot counts in no category of money out (#160, requirement 5). The test covers a booking that had "Sparen und Anlegen" from its party before it was moved.
9. **Few words in the window.** Values, days, short labels and buttons, no sentence that explains the depot (`knowledge/decision-views.md`).

## To be verified

- Which words mark a deposit well enough to propose it (the category "Sparen und Anlegen", the kind of the booking, a word of the purpose) is tried on a copy of the owner's archive, counts only: how many bookings are proposed and, by the owner's word, how many of them are deposits.

  **Measured on 2026-12-09** on a copy, counts only: 1,601 bookings out of a statement are half of no move. 107 of them carry "Sparen und Anlegen", all from their party (none has the category of its own), from 2 parties. From the opening of the depot on, 4 bookings of 1 party are proposed. Words of the purpose were not taken: one word matched 91 bookings and another 103, far more than the deposits can be, so the category and the payee moved once decide (on the owner's behalf). How many of the 4 are deposits is the owner's word and open.

## Decided on the owner's behalf (2026-12-09)

The owner was away and gave a free hand. Each can be changed:

- **Proposed** is money out of a statement from the depot's opening on whose category (its own or its party's) is "Sparen und Anlegen", or whose payee was moved into this depot once. No word of the purpose (see "To be verified").
- **A depot starts with its value.** "Konto anlegen …" asks "Wert" and "am", the opening of a depot is zero and the amount is its first value. Migration 0043 does the same for a depot made before, so the owner's "Startsaldo" becomes the depot's first value of that day.
- **The values and the proposals stand in the panel of the statements** of Konten while the depot is chosen, since a depot has no statements. A row of a value opens its dialog to change the amount or the day, or to remove it.
- **"Rückgängig"** of a "Ja" stands under the proposals until the next answer. A "Nein" has none: the booking stays what it was, and it is no question to that depot again.
- **Answering "Künftig immer"** is the "Ja" with the rule of #160.
- **"Wertänderung seit …"**, asked by the owner on 2026-12-09 while this was built ("kann ich bei dem Depot dann auch die Wertsteigerung sehen?"): under "Wert am …" the newest value less the first value and the deposits between them, once there are two values (`depot::gain`). Shown only, it counts as no income, as "Out of scope" keeps gains out of income and taxes.

## Done when

- [x] Tests of the core with invented values, failing on the code before (`depot::deposits::tests`, `depot::deposits::proposed` and `decline` did not exist): a booking out with the savings category is proposed for a depot and one that is half of a move is not, a "Ja" makes the move and takes it out of spending, a "Nein" is kept, "Rückgängig" gives the booking back.
- [x] Tests of requirements 4 to 8, each named after what it proves (`depot::never_counted`, the migration in `archive::migrations::tests`).
- [x] A test of the window: the list of values shows three values with their days, one in the middle is changed and one removed, and the balance shown follows (the probe "depot" of `npm run check:views`, with its planted fault in the self-test).
- [x] `npm run check:views` passes for Konten with a depot chosen at the four reference sizes and at 960 × 600 (`view=accounts&account=6`, every size of the check in light and dark, no finding; the self-test finds the planted fault of the probe "depot"). The one finding of the full run on 2026-12-09 was the probe "still" on Prüfen at the cold start of its server, and it passed when run again with `--still`.
- [x] Point 4 of "What stands today" is answered in this issue: the view, with what it showed and why.
- [ ] Shown to the owner on the owner's archive: the debit of the depot is a move, the depot has its values with their days. The owner's words stand in `issues/README.md`, or the row says the look is open. **Open:** the owner was away, the row says the look is open.
- [x] `knowledge/decision-statements.md` and `knowledge/decision-evaluations.md` say how deposits are proposed and how the first value counts. `README.md` says what a depot can do.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- Prices, holdings and units fetched from anywhere. No connection to the outside is added (`knowledge/conventions.md`, "Outside connections").
- Reading a statement or a yearly report of a depot by a reader of its own, once the owner has such a document.
- Gains and losses as income or for the taxes: a change of value stays no income (#160), the taxes of capital gains belong to Steuern.
- The chat: its lookup of a depot is #200.
