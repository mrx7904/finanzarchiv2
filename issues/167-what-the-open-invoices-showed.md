# #167 What the open invoices showed

**Goal:** An invoice that was paid does not stand as open because its payment came in parts, by a card settled once a month, from PayPal's balance, or before its date.
**Requirements**: FA-29, FA-36, FA-22 · **Depends on**: #105, #156, #163

Read on 2026-12-02 on a read-only copy of the owner's archive, at the owner's word ("Prüfe die offenen Rechnungen"). It names no document, amount or party, counts only. Of 15 invoices shown as open, one was paid by another person (#166). For the other 14 the cause was traced:

| Cause | Invoices | What a person would do |
|---|---|---|
| A PayPal receipt and its invoice of the same payment did not pair: the sender of the invoice was misread, named otherwise than the payee, or differs by 1 cent | 4 | pair them, #163 Required 2 |
| A receipt paid from PayPal's balance took the bank booking of the next month's invoice, which then stood open, and its own invoice too | 2 | a receipt "bezahlt mit PayPal-Guthaben" takes no bank booking, it stands for the payment itself |
| An invoice paid in two parts (a ride and its tip), each a receipt and a booking of its own, so no booking has the gross | 3 | link the invoice to the receipts of one payee and day whose sum is its gross |
| An invoice paid by credit card, settled by one booking of the month ("MASTERCARD Abrechnung") that holds several purchases | 1 | a part of the next settlement after the invoice that is at least its gross, asked, never linked by itself |
| A PayPal booking taken by an invoice of the same seller and amount that names a credit card as paid with, so the invoice paid by PayPal stood open | 1 | an invoice that names a card takes no PayPal booking |
| A card payment at the counter a week before the date of the invoice, the bank naming the merchant otherwise | 1 | a booking of the exact amount up to 14 days before the date, asked |
| A credit note read as an invoice, its refund a booking into the account | 1 | a credit note is no invoice to pay: its kind, or a link to the booking that brought the money |
| Paid from an account the archive has no statements of | 1 | "Bezahlt über ein Konto ohne Auszüge" by the owner |

One more was dated 20 years too early by a misread year, so it stands as "not expected" and not among the open ones.

## Required

1. A receipt whose text says it was paid from PayPal's balance takes no bank booking. It pairs with its invoice and both are paid by it.
2. An invoice whose gross is the sum of two or three receipts or bookings of the same payee within 2 days is linked to all of them (rule `parts`), each part a decision.
3. An invoice that names a credit card as its means of payment is asked against the next settlement of the card within 45 days whose sum is at least its gross.
4. A booking of the exact amount up to 14 days before the date of an invoice is asked, never linked by itself.
5. An invoice that names a card as its means of payment takes no booking of PayPal, one that names PayPal no booking by card.
6. A credit note is its own kind or carries a sign, and is linked to the booking into the account of its amount.
7. The owner can mark an invoice "Bezahlt über ein Konto ohne Auszüge"; it then counts as paid and its amount as spending of the owner.

## Done when

- [x] Tests with invented documents and bookings for 1 to 7, each failing on the code before.
- [x] On a copy of the owner's archive: the open invoices before and after, counts only, in `decision-payments.md`.
- [x] The check passes (2026-12-02: 767 files, 0 errors; cargo test 530 passed, 5 ignored, plus 3; vitest 305). The new tests pass; most call what the code before lacked (`readers::means`, `paid_outside`).

## Out of scope

- The pairing of a receipt and its invoice by payee and day, belongs to #163.
- Reading the statements of a credit card, a later issue once the owner has them.

## Built

2026-12-02, in one change, the rules in `knowledge/decision-payments.md`, "What the open invoices showed". Tests and the check were not run in the session that wrote it, and the counts on a copy of the owner's archive are not measured yet, so no box above is ticked.

- 1 to 6 in `links::find`, with the three values `paid_with`, `paid_from` and `credit_note` read by code (`readers::means`, `READERS_VERSION` 16).
- 6 as a sign on the invoice, not a kind: the reasons stand in the decision.
- 7 as `paid_outside` (migration 0040), the commands `mark_paid_outside` and `undo_paid_outside`, and a row of `evaluations::PIECES`.
