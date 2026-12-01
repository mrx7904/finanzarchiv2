# #68 Accounts without statements, and the opening balance

**Goal:** Money that no statement tells, such as cash, has its account and its bookings, and an account can be given the balance it started with.
**Requirements**: FA-68 · **Depends on**: #48

`spec/concept.md` says: "Cash and accounts without statements get bookings too". As of 0.7.0 an account is made only by its first statement and a booking only by a statement. "Buchung von Hand" was put off on 2026-11-27 on the owner's behalf, because a booking by hand would double one once the statement comes, with the note that accounts without statements need their own kind (`knowledge/decision-views.md`, "Known limits"). An account whose first statement names no old balance reads "ohne Startsaldo" and nothing sets one.

**Needs the owner's word before the work begins:** whether cash and other accounts without statements belong into 2.0 now. Without it only the opening balance is built.

## Done when

- [x] An account whose statements give no opening balance can be given one with its day, in the menu of the account. It is stored as a value of the owner and shows as such, and the balance against the bank (FA-27) counts from it.
- [x] If the owner says yes: "Konto anlegen …" makes an account of the kind "ohne Kontoauszug" with a name and an opening balance. Only such an account takes bookings by hand: day, amount, direction, party, purpose, category. A statement can never be booked into it, so nothing is doubled.
- [x] A booking by hand can be changed and deleted, each a decision with "Rückgängig". A booking of a statement cannot.
- [x] A move between an account with statements and one without is made from the booking of the statement ("Umbuchung nach …"), so both balances change and neither income nor spending counts (FA-28).
- [x] Bookings by hand count in the evaluations, the recurring payments and the taxes as every booking does, and show their source as "von dir".
- [x] Tests in the core with invented accounts: the opening balance, a booking by hand, its change and undoing, a move into cash, the refusal of a statement for such an account.

## Evidence

Built, 2026-12-01. **Decided on the owner's behalf** by Fable 5.2 and Claude ("mach gerne alle offenen Issues fertig"): cash and other accounts without statements belong into 2.0 now, as an account kind of their own, which removes the risk the deferral of 2026-11-27 named. The owner can change it. Recorded in `knowledge/decision-statements.md`, "Accounts without statements".

- The core: `src-tauri/src/hand.rs` (`create_account`, `add`, `change`, `remove`, `undo`, `move_to`), migration 33 (`accounts.by_hand`, `hand_changes`); the commands of `commands/hand.rs`; the link of a document may take a booking by hand (`links.rs`). `hand::tests` (3): an account without statements never takes a statement and one with them never a booking by hand, the opening is the owner's and the balance counts from it; a booking by hand counts as spending, its change and its removal are taken back in order, a later change first; a booking of a statement is never changed by hand, a move into cash counts as neither income nor spending, the statement's booking stays and the move's "Rückgängig" takes the half away.
- The window: "Konto anlegen …" in Konten, "Buchung von Hand …" in the top bar of Umsätze of such an account, "Startsaldo …" in its menu where its statements give none, "Ändern …", "Löschen" and "Rückgängig" at a booking by hand, "Umbuchung nach …" at a booking of a statement (`src/money/HandDialogs.tsx`, `BookingDetail.tsx`; `src/money/hand.test.ts` for the amounts typed). Seen in the dev build with the stand-in.

Open: seen by the owner on the real archive.

## Out of scope

- Direct bank connections: `spec/concept.md`, "Not in scope".
- Daily budget planning.
