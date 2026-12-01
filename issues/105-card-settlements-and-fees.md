# #105 A card's settlement is no fee, a fee is no shop

**Goal:** The monthly settlement of a credit card has no category of its own, a fee a bank books beside a purchase is a bank fee, and a purchase by card, also abroad, is never a bank fee.
**Requirements**: FA-46 · **Depends on**: #43, #98, #100

Seen by the owner on 2026-12-01: "VR Mastercard Abrechnungen werden als Bankgebühren berechnet, das ist falsch", "und bei Visa teilweise auch", "das stimmt aber nur zum Teil, z.B. bei Zahlungen im Ausland". On a read-only copy of the archive: the settlements of the credit card (19, debited from the current account with "MASTERCARD Abrechnung") stood under a party named after the bank, which the small model gave "Bankgebühren". A purchase by debit card abroad is booked twice by the bank, the purchase and a small "AUSLANDSEINSATZENTGELT", both with the shop as the other side; the model gave 8 such shops "Bankgebühren", misled by the card word and the rate of exchange in the purpose.

## Done when

- [x] A settlement of a credit card ("MASTERCARD Abrechnung", "Kreditkartenabrechnung" …) belongs to the party "Kreditkartenabrechnung", which a rule gives no category and the model is never asked for (`parties::card_settlement`, `categorize::by_rule`).
- [x] A fee the bank books on its own ("Auslandseinsatzentgelt", "Fremdwährungsentgelt", "Kontoführungsentgelt" …) belongs to the party "Bankentgelt", which a rule gives "Bankgebühren" (`parties::bank_fee`).
- [x] The model's "Bankgebühren" counts only for a party that looks like a bank or whose purposes look like a fee; the model is told that a card word before a name is a purchase at that shop, also abroad.
- [x] At start the bookings read before move to these parties (after the payees), and a party the model gave "Bankgebühren" that looks like no bank is asked again once; the owner's choice is never touched.
- [x] Tests with invented purposes.

## Evidence

Built, 2026-12-01. `categorize::tests::a_card_settlement_has_no_category_and_a_fee_beside_a_purchase_is_the_banks`, `categorize::tests::the_models_fee_for_a_shop_paid_by_card_is_asked_again_and_never_kept`. Counts of the checks in the commit.

## Out of scope

- The purchases inside a settlement: they stand on the statement of the card, which is not in the archive; once it is, its bookings carry the categories and the settlement is a move between own accounts.
- Withdrawals at a cash machine ("GAA …") as "Bargeld": their party mixes deposits and withdrawals; open.
