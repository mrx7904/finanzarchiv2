# #160 A depot kept by hand

**Goal:** The owner keeps a fund depot without statements: what goes from the current account into it is a move between own accounts, not spending, and the depot stands in the sum of all accounts with the value the owner last entered.
**Requirements**: FA-94, FA-68, FA-28, FA-37, FA-40 · **Depends on**: #68, #159

Asked by the owner on 2026-12-02: a fund depot was opened, money will soon go into it from the current account, and there are not necessarily statements for it.

## What the code does today (read on 2026-12-02)

- An account by hand exists (#68): "Konto anlegen …" with the kind Bargeld or Anderes, a "Startsaldo …", bookings by hand, and "Umbuchung nach …" on a booking of the current account, which writes the other half on the account by hand and a pair in `booking_pairs` (`hand.rs`, `move_to`). Such a move is neither income nor spending.
- Without that step a transfer to the fund company is an ordinary booking. Its party may get the category "Sparen und Anlegen", which is a category of money out, so it counts as spending in the evaluations and may become a recurring payment.
- Moves are found by themselves only between accounts with an IBAN (`moves.rs`), and bookings by hand are never paired by themselves.
- Nothing stores a value of a depot apart from its bookings.

## Required

1. **"Konto anlegen …" offers Depot** (the kind of #159). A depot has no IBAN and expects no statement.
2. **Deposits are moves.** "Umbuchung nach …" on a booking of the current account moves it into the depot, as today. In the same dialog a switch "Künftig immer" makes a rule: later bookings to the same payee (by IBAN, else by party) are moved into the depot by themselves, each a decision with "Warum?" and "Rückgängig" (FA-21). A savings plan then needs one click once.
3. **The value of the depot.** The owner enters "Wert am …" (a day and an amount in cents) as often as they like. The balance of the depot on a day is the last value entered up to that day plus the deposits and withdrawals after it; before the first value it is the sum of the moves. Deposits and values are kept apart, so the window can say "eingezahlt" and "Wert".
4. **Where it shows.** Konten shows the depot like an account by hand, with "eingezahlt", "Wert" and the day of the value, no months "fehlt". The sum of all accounts takes its balance from 3. The evaluations count a deposit as a move and a change of value as no income (a change of value is not money that came in).
5. **Category.** A booking moved into the depot leaves "Sparen und Anlegen" as spending: it counts in no category of money out.

## Done when

- [x] Tests with invented values, failing on the code before: a deposit moved into a depot is in no sum of spending of `evaluations`; the balance of a depot on a day follows 3 for a value before, between and after deposits; a rule of "Künftig immer" moves the next booking of the same payee and "Rückgängig" gives it back.
- [x] A value is stored in integer cents with its day and the owner as its source, and is never overwritten by a reader.
- [x] `knowledge/decision-statements.md` (accounts without statements) and `decision-evaluations.md` say how a depot counts. FA-94 holds it.
- [ ] Shown to the owner with a depot of invented values in the dev window (`?mock`), then on the owner's archive after the first deposit.
- [x] The check passes (2026-12-02, on main with #159 and #163: 751 files, 0 errors; cargo test 494 passed, 5 ignored, plus 3; vitest 303). The five new tests pass; on the code before they do not compile, as the depot did not exist.

## Out of scope

- Prices, holdings and units of funds, fetched from anywhere: no connection to the outside is added (`conventions.md`, "Outside connections").
- Reading a statement or a yearly report of a depot as a document kind with its own reader, a later issue once the owner has such a document.
- Taxes of capital gains, belongs to the issues of Steuern.
