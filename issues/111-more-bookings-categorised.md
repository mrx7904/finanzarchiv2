# #111 More bookings get their category

**Goal:** A booking of a shop, a cash machine or Amazon gets its category without the owner, and the model is asked once more, with a better question, for the parties it left without one.
**Requirements**: FA-46 · **Depends on**: #43, #100, #105

Said by the owner on 2026-12-01: "mir sind noch zu viele Rechnungen nicht richtig oder gar nicht kategorisiert. Das muss besser werden." On a read-only copy of the archive 329 of 1,646 counted spending bookings (moves between own accounts left out), 36,140 of 120,879 €, had no category. The causes:

1. Amazon's own collector ("AMAZON PAYMENTS EUROPE S.C.A.", 145 bookings of the marketplace) counted as a payment service, because the list of payment services held "amazon pay", so it was never given a category.
2. The bank's own cash machines stand under the bank's name, their purposes say "GAA <place>/…". The model answered none.
3. The rules of #100 stood above the model's categories only. A party the model had asked and answered none for never met a rule, so "VISA … BISTRO …" stayed without one although "bistro" is a rule.
4. The small model (gemma4:e2b on 8 GB) answers none for many shops paid by card: a restaurant, a brewery inn, a confectioner, a rest stop, Peek & Cloppenburg, TK Maxx, the Apple store, Bose. It was told to answer none whenever the purpose is unclear, and it got the name with the card word and the store number.
5. Card payments at a till over a payment service ("Adyen N.V.", purpose "<shop>/<street>/<town>/DE <day> um <time>") stood under the service.

## Done when

- [x] "Amazon Payments Europe" is Amazon's shop, "Amazon Pay" alone stays a payment service (`categorize::payment_service`). Amazon takes "Sonstige Ausgaben" by rule, as the hint of that category says, "Amazon Digital", "Amazon Media", "Amazon Prime" and "Prime Video" take "Abos und Medien", the longest word found wins.
- [x] A party most of whose bookings name a cash machine ("GAA …", "Geldautomat", "Bargeldauszahlung", "Auszahlung GA") takes "Bargeld" by rule, a party with more deposits than withdrawals takes none (`categorize::cash_machine`, `categorize::rule_of`).
- [x] At each start the rules stand above the model's categories and above its "keine" (`category_by` empty, `category_asked_at` set), never above the owner's choice and never for a payment service (`categorize::rules_over_model`).
- [x] `categorize::RULES` knows general words of a trade at the start of a word, a word ending in a space ends there too ("gastro " is no "Gastroenterologie", "bar " no "Barbara"): restaurants, inns, breweries, bars, rest stops, bakeries, confectioners, clothing and shoe shops, DIY stores, electronics, hotels, transport, pharmacies and opticians, donations, and more brand names.
- [x] The model gets the shop's name without the card word and the store number (`parties::shop_name`, the case kept), is told when the bookings are card payments, is asked to give a shop the closest category and to answer none only for a private person, an own account or a payment service whose payee is unknown. The checks of the direction and of the fee (#105) stay.
- [x] Once per archive, at start, the parties the model answered none for and no rule knows are asked again with the new question (`categorize::ask_again_once`, the setting `categorize.asked_again`). Never a party the owner chose, a payment service or a party of moves between own accounts only.
- [x] A card payment at a till over a payment service belongs to the shop named before the first "/", and "VISA PAYPAL *<shop>" to the shop after the star (`parties::payee_of`).
- [x] A booking of a payment service whose purpose names no payee takes the party of the invoice or receipt linked to it, when they name one party, the seller's invoice before the PayPal mail paired with it (`parties::payees_by_documents`).
- [x] Tests with invented names for every rule and step.

## Evidence

Built, 2026-12-01. `categorize::tests` (8 new): the general words and their false friends, Amazon Payments against Amazon Pay, the cash machine by its purposes and its direction, the rules over a "keine" and never over the owner's choice, the question asked once again and only once, the shop's name without the card word in the question, the shop at a till and after "PAYPAL *", the seller of a linked document.

A copy of the owner's archive, the start steps run without the model, counts only (counted spending, moves left out):

| Step | Bookings without a category | € without a category |
|---|---|---|
| Before | 329 of 1,646 | 36,140 of 120,879 |
| After the payees (8 card payments at a till moved to their shops) | 327 | 36,042 |
| After the payees of linked documents (0 moved, the copy has no PayPal mail) | 327 | 36,042 |
| After the rules over the model's categories and its "keine" (22 parties changed) | 144 | 25,573 |
| After the first pass, a stub model answering "keine" to the 21 parties it asked | 141 | 25,547 |

19 parties were marked to be asked again. What stays, 141 bookings: 79 PayPal bookings whose purpose names no payee (1,910 €), 28 transfers to the owner's own name at an account outside the archive (16,120 €), 18 settlements of the credit card, which have no category on purpose (#105, 5,214 €), 1 giropay payment over Adyen without a shop (1,307 €), 2 bookings without a party (0 €), and 13 bookings of 12 parties, single shops, payees and private persons, that wait for the model's new question (996 €). UNVERIFIED: what the small model answers to the new question, the model was not run on the owner's data.

## Out of scope

- PayPal bookings whose purpose names no payee: they take their seller once a PayPal mail or the seller's invoice is linked to them (`parties::payees_by_documents`). The copy holds no mailbox and no PayPal mail, so none is linked: a mailbox in "Postfächer" (#29, #32) brings the mails, the links of #24 and the pairs of #32 do the rest at the next start.
- Transfers to the owner's own name: they are moves to an account the archive does not know. The owner can add that account (#68) or choose a category.
- The split of an Amazon order into the categories of its items (#32 reads the orders, a category per item would be a decision of its own).
