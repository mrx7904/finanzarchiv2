# #156 A booking that surely paid a document is linked without asking

**Goal:** "Prüfen" asks which booking paid a document only where the archive cannot tell, not for a subscription paid every month, not for a PayPal payment with its one PayPal booking, and not twice for an invoice and its receipt.
**Requirements**: FA-29, FA-36 · **Depends on**: #24, #32, #150, #155

On the owner's word on 2026-12-02 ("Ja, angehen"), after the owner counted 45 in "Prüfen" where the documents waiting were 9: the other 36 are link questions. Traced on the owner's archive, the shapes here invented:

- Receipts of subscriptions (a music service, a cloud service, rides) had two bookings of their amount and their name within their days, this month's and the next month's, and no rule chose.
- PayPal receipts of payments to persons had one PayPal booking of their amount in their days, whose purpose names no one ("…, Ihr Einkauf bei").
- An English invoice and its receipt carry the same invoice number; nothing paired them, and each would take its own booking.
- A question once asked was never looked at again, so a rule that is sure now could not answer it.

## Required

1. **The nearest booking of several sure ones.** When more than one booking of a document's amount in its days names its party or its sender, the one nearest the document's date is linked when the next is at least 20 days further, as a subscription's next booking lies a month on; two bookings closer together are still asked.
2. **A PayPal receipt and its one PayPal booking.** A receipt paid over PayPal (`paid_via`) whose days hold exactly one PayPal booking of its amount is linked to it.
3. **An invoice and its receipt by their number.** A receipt and an invoice with the same invoice number and the same gross are a pair (`receipts_of`), and a pair takes one booking: when one of them is linked, the other is linked to the same booking.
4. **An open question is looked at again.** A question the owner has not answered is decided again at each pass of the rules, and the rules pass once at each start: a rule that is sure now links and the question goes. An answered question and an undone link stay the owner's.
5. **Common words tell no party.** "Payment", "Europe", "Limited", "Services" and the like are no word a booking is matched by: deciding the open questions again linked a payment service's receipt to a shop's booking by "Payment".

## Not required

- Card payments whose merchant the bank names otherwise than the document, and orders whose number the bank writes in another form: they are asked.

## Done when

- [x] Each of 1 to 5 has a test with invented values, failing on the code before.
- [x] `decision-statements.md`, where the links are decided, carries the rules.
- [x] The check passes; measured on a copy of the owner's archive, every new link checked against its booking.

## Evidence

Built, 2026-12-02.

- The tests of 1 to 4 were run on the code of `main` with only the tests added (the new rule ids as text): 4 of 4 failed. The test of 5 was not run on `main`.
- Two tests of `main` failed on the first draft, whose gap was 7 days: two bookings of one party 2 and 19 days after an invoice are a question by an earlier decision. The gap is 20 days.
- On a copy of the owner's archive, the rules run once (counts only): of 36 open questions, 25 got a link and 11 stay. Each new link was compared with its booking (day, amount, other side): 9 by the nearest, 10 by PayPal, 2 by the pair, 3 by party and amount and 1 by name, which rules could decide now that open questions are looked at again. The first run made a 26th link by the word "Payment" to a shop's booking; item 5 stops it. No link that existed went.
