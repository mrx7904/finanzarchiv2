# #108 Moves between own accounts are found, also alone

**Goal:** Money moved between the owner's own accounts counts as neither income nor spending: savings of change, several equal moves of a day, and a move the bank marks whose other account has no statement in the archive.
**Requirements**: FA-28 · **Depends on**: #23, #97

Asked by the owner on 2026-12-01: "kann es sein, dass in der Ansicht Ausgaben je Monat die Umbuchungen mit einbezogen werden?" On a read-only copy of the archive, 64 moves counted as spending: 36 bookings of saved change between two accounts of one bank (the check whether the other side is the account's own bank found the bank's short name inside a word of the other side's name), several equal moves of one day (the rule wanted exactly one counterpart), and moves the bank marks as "Umbuchung" or "interne Umbuchung" in years whose other account has no statement in the archive.

## Done when

- [x] The bank of an account is the other side only when its folded name starts the other's or the other's starts it (`moves::is_the_bank`).
- [x] Several moves of one amount on one day pair in the order they were booked when as many go out of one account as come into the other.
- [x] A booking the bank marks as a move ("Umbuchung" as its kind, "interne Umbuchung" in its purpose) without any other half in the archive is a move alone (`move.marked-alone:1`, `in_booking` empty), made anew at each search so an other half read later takes its place; "Rückgängig" keeps it undone.
- [x] The moves are looked for again once at each start.
- [x] A test with invented bookings proves each.

## Evidence

Built, 2026-12-01. `moves::tests::saved_change_equal_moves_of_a_day_and_a_move_without_its_other_half_are_moves`. On a copy of the owner's archive: 60 moves more (45 by the same day, 8 marked, 19 alone, against 9, 8 and 0 before; by own IBAN 105); of the transfers to the owner's own name 5 still count as spending, whose other half is a few days apart or names an IBAN that is no own account. Counts of the checks in the commit.

## Out of scope

- A move whose other half is booked days later at another bank: open, a rule over several days needs care against payments of the same amount.
