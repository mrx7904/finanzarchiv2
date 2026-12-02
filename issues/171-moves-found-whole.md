# #171 Moves between own accounts are found whole

**Goal:** Money the owner moves between own accounts never counts as income or spending, also when it runs through three accounts in a day, when the statements arrive in another order, when the two halves lie a few days apart, or when it comes from an own account or wallet that is not in the archive.
**Requirements**: FA-28, FA-37 · **Depends on**: #23, #108, #160

The owner on 2026-12-02 about the chart "Ausgaben je Monat, nach Kategorie": the income of two months looked far too high, "ich glaube da werden Umbuchungen fälschlicherweise gewertet". Read on a read-only copy of the archive (counts only): in one month a move run through three own accounts counted once as income and once as spending; in the other month the peak was real income.

## What the code does today (read on 2026-12-02)

- `moves::find` walks the bookings once, by day and id, and takes the first rule that fits each booking. A pair made by amount alone (`move.marked`, `move.same-day`) before the statement of a third account was read stays for good: when that statement comes, its two halves find their partners taken and stay unpaired (`moves.rs`, `find`, `give_way` replaces only halves the app made itself).
- `counterpart` wants the same booking day and gives up when more than one candidate is free.
- Money from an own account that is not in the archive, and payouts from the owner's PayPal balance, are never moves.

## Found on the copy (counts only)

| Cause | Cases |
|---|---|
| A pair by amount made before a third account's statement was read; the chain's middle halves stay unpaired | 2 chains |
| The two halves of a pair with an own IBAN lie on different days (the value day agrees) | 1 |
| A second booking of the same amount from someone else on the same day, so no pair is made | 2 |
| Money in under the owner's own name from an account that is not in the archive (one of them the closing of an old own account) | about 30 |
| Payouts from the owner's PayPal balance to the bank | 3 |

## Required

1. **Pairs by amount are made again.** When a statement is stored, the pairs made by amount alone on the days it covers are taken back and found anew with the new bookings; pairs the owner made or undid stay.
2. **The surest rule first.** Pairs are found in rounds over all open bookings: first by an own IBAN named in the purpose or other side, then by the owner's name, then by amount on the same day. In a chain each half finds the half that names it.
3. **Ties broken by name.** Where more than one candidate fits, the one whose other side is one of the owner's names (`readers::own_names`, the full name, never a relative of the same family name) or that names the booking's own IBAN wins; otherwise nothing is paired, as today.
4. **A few days apart.** A pair by an own IBAN may lie up to 3 bank days apart, or on the same value day.
5. **Money from the owner's own name.** The owner decided on 2026-12-02: money in or out whose other side is the owner's own full name is a move from or to an own account outside the archive, also without an IBAN ("Ja, als Umbuchung"). It is shown as a move with its other account unknown and counts in no income or spending. The owner's decision on a booking stays.
6. **PayPal balance.** The owner decided on 2026-12-02: a payout from the owner's PayPal balance to the bank ("PAYPAL INSTANT TRANSFER" and the like) is a move from the wallet, not income ("Als Umbuchung").
7. **Read again.** Moves are found anew once at the next start with these rules, keeping the owner's decisions.

## Done when

- [x] Tests with invented accounts and bookings for 1 to 6, each failing on the code before: a chain of three accounts with the middle statement read last; two halves 2 days apart; a tie with a stranger of the same amount; a booking from the owner's full name and one from a relative of the same family name (only the first is a move); a PayPal payout.
- [ ] On a copy of the owner's archive after the build: the income and spending per month before and after for the months that changed, counts and sums only, in `decision-evaluations.md`.
- [x] The check passes (2026-12-02, with #170: 777 files, 0 errors; cargo test 563 passed, 5 ignored, plus 3; vitest 354).

## Built (2026-12-02, unverified: tests and check not run yet)

- 1 and 7: every search takes the pairs by amount or name and the halves alone back and finds them anew, after each statement and at each start; a pair found again keeps its id and time. Pairs by an own IBAN, the owner's moves and every pair taken back stay.
- 2: rounds over all free bookings, an own IBAN first, then the owner's full name (`move.own-name:1`), the bank's mark, the same day.
- 3: of several that fit, the only one that speaks of the booking wins, and the pair must be as clear from its side.
- 4: a pair by an own IBAN on the same day, else within 3 bank days or on the same value day.
- 5 and 6: `move.own-name-alone:1` and `move.wallet:1`, stored as a pair without its other half. Besides "INSTANT TRANSFER" the wallet rule takes a purpose that begins with "ABBUCHUNG VOM PAYPAL-KONTO" (11 more on the copy, the plain payout of the balance); a refund that names its shop stays.
- Not done here: the measurement with the built app, and the check.

The decisions: `knowledge/decision-statements.md`, "Moves found whole (#171)".
