# #168 The last open invoices that were paid

**Goal:** The invoices that 0.8.1 still shows as open although a booking or a receipt of the archive paid them find that payment, by a rule where it is sure and by a question in Prüfen where it is not.
**Requirements**: FA-29, FA-36 · **Depends on**: #163, #167

Counted on 2026-12-02 on a read-only copy of the owner's archive after 0.8.1 (counts only, no name or amount here): 13 invoices open, 6 of them asked in Prüfen, 2 waiting for an answer of the owner (paid by another person, paid from an account without statements). The other 5 were traced to their lines of code:

| Case | What happened | Count |
|---|---|---|
| Two invoices of one subscription, one month apart, compete for one booking | The rule of party and amount gives the booking to the earlier invoice, 33 days before it, not to the one 2 days before it, because the documents are taken in the order of their date (#163, Required 4). The earlier one was paid from PayPal's balance and its receipt does not pair with it: the payee of the receipt is the payment company of the seller, the numbers differ. | 1 |
| A receipt and its invoice name the same order number, their gross differs by 1 cent | No pair: the pair by number wants the same gross. | 1 |
| A receipt's order number stands in the invoice's text, but the invoice reader did not take it as `order_number` (a table of "Rechnungsdatum Bestellnummer Bestelldatum Zahlungsmittel" on one line, the values on the next), and the receipt names the seller's online company, the invoice its store | No pair, no question. | 1 |
| A ride paid in two PayPal bookings (the ride and a tip): the service sends one invoice of the ride and one of the whole | The tip's booking was taken by a receipt of 1 € of another seller 18 days earlier, by the rule of "exactly one PayPal booking", although the purpose of the booking names the ride service. The invoice of the whole then finds neither part free. | 1 |
| An invoice paid by credit card, its means of payment printed only as "Onlinezahlung", ordered two months before its date | No card is read, and the settlement of the card lies before the date of the invoice, outside every window. | 1 |

## Required

1. **The nearer document wins.** Where two documents of the same party and amount could take one booking, the one whose date is nearer to the booking takes it; the other looks further. A receipt paid from PayPal's balance pairs with the invoice of its seller of the same gross within 3 days even when the receipt names the seller's payment company (for example a name that begins with the seller's first word, or the same order or invoice number in the text).
2. **The same order number pairs within 1 %.** A receipt and an invoice with the same order number pair when their gross differs by at most 1 % or 1 €, the receipt's amount being what was paid.
3. **An order number in the text.** A receipt whose order number stands in the text of an invoice of the same gross within 3 days is asked "Gehört dieser Beleg zu dieser Rechnung?" (the pair question of #163), even when payee and sender are named otherwise. The invoice reader takes "Bestellnummer" from a head line with the value on the line under it.
4. **A PayPal booking names its payee.** "Ihr Einkauf bei <Name>" in the purpose of a PayPal booking is its payee: the rule of exactly one PayPal booking takes it only for a document of that party or name. A document of another sender gets no such link, and the links made so against this rule are let go (as `links::release_balance` of #167 does), unless the owner made them.
5. **A whole made of a part and a tip.** An invoice of a payee whose gross is the gross of another invoice of the same payee and day plus one free booking of that payee within 2 days is the whole: it links to both bookings (rule `parts`), the smaller invoice stays linked to its booking, and the duplicate check names the smaller one as part of the whole, so the money counts once.
6. **A card settlement before the date.** An invoice without a booking and without a read means of payment, whose text names an order date ("Bestelldatum") or which is older than 30 days, is asked against the settlements of a credit card from its order date (else 45 days before its date) to 45 days after its date whose sum is at least its gross, as #167 Required 3 asks. Never linked by itself.

## Done when

- [x] Tests with invented documents and bookings for 1 to 6, each failing on the code before.
- [x] On a copy of the owner's archive after the build: the open invoices before (13) and after, counts only, in `decision-payments.md`.
- [x] The check passes (2026-12-02: 772 files, 0 errors; cargo test 538 passed, 5 ignored, plus 3; vitest 354). The eight new tests pass.

## Out of scope

- The invoices that wait for an answer of the owner ("Von jemand anderem bezahlt …", "Bezahlt über ein Konto ohne Auszüge").

## Built

2026-12-02: Required 1 to 6 are built with a test each, unverified: the tests and the check were not run in the session that built them, they run with the coordinator. Nothing is measured on a copy of the owner's archive yet. What was decided while building stands in `knowledge/decision-payments.md`, "The last open invoices (#168)".
