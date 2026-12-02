# #163 Receipts, invoices and bookings link where a person would

**Goal:** A receipt and its invoice stand for one payment, a payment with a fee or in another currency is asked instead of left alone, and the shipments of one order find their bookings.
**Requirements**: FA-29, FA-36, FA-22 · **Depends on**: #156, #161

The owner on 2026-12-02: "Prüfe auch, wie die Belege und Rechnungen verknüpft werden." Read in the code on 2026-12-02.

## How it links today

- **Booking to document** (`links::find`): filed invoices, receipts and payslips with a gross and a date, a booking from 5 days before to 45 days after the date or the due day. Rules in order: a number in the purpose whose documents add up to the booking; the party with the exact amount; a word of the sender with the amount; the nearest booking when the next is 20 days further (#156); exactly one PayPal booking. Else a question with up to 5 bookings.
- **Receipt to invoice** (`payments.rs`): PayPal pairs by the same gross, 10 days, the payee in the invoice or the same order number, and only when exactly one invoice fits. Since #156 an invoice and a receipt with the same number and gross share one booking.
- **Amazon** (`orders.rs`): an order takes the first invoice that names its number (`LIMIT 1`). Orders link to no booking.

## Weak points found

1. **Only the exact amount.** A PayPal fee, a conversion of currency, a discount or a part payment leaves the document without a booking and without a question: nothing is asked when no booking of the exact amount lies in the window.
2. **A receipt and an invoice that do not pair are two payments.** Without the same number, amount or name the second one can take another booking of the same amount (next month's subscription) or ask a question that should not be. The duplicate check compares within one kind only.
3. **Shipments of one order.** Every booking that names the order number collects all invoices of that order, so their sum never equals one charge and the rule of the number fails. An order keeps one invoice only.
4. **Who wins a contested booking is chance.** `open_documents` has no order, so two documents of one amount take the booking in no fixed order.
5. **No date, no link.** A document without a date never links and is not asked for.

## Required

1. A document with no booking of its exact amount in the window, but one within 3 % or within the sum of a known fee, is asked in Prüfen with that booking first ("Betrag weicht um x € ab"), never linked by itself.
2. A receipt whose payee and day fit an invoice of another gross within 1. is asked "Gehört dieser Beleg zu dieser Rechnung?", and once paired both share one booking.
3. An order with several invoices links each invoice to the booking of its own amount that names the order number; the rule of the number matches a booking against one invoice or a sum of some of them.
4. `open_documents` and the candidates have a fixed order (date, then id), so the same archive gives the same links.
5. A document without a date is asked for its date in Prüfen instead of waiting without a word.

## Done when

- [ ] Tests with invented documents and bookings for 1 to 5, each failing on the code before.
- [ ] On a copy of the owner's archive after the reading of #161 (`measure --reader checks`, counts only): the links made by each rule, the questions of LINK and the documents without a booking, before and after, in `decision-payments.md`.
- [x] The check passes (2026-12-02: 745 files, 0 errors; cargo test 483 passed, 5 ignored, plus 3; vitest 303 passed in 45 files). The six new tests pass. Whether each fails on the code before was not run apart: four call functions the code before lacks.

## Out of scope

- Reading the totals of Amazon orders (0 of 39 read in #156), a later issue.
- Card payments whose merchant the bank names otherwise, stays with #158.

## Evidence

Built on 2026-12-02, UNVERIFIED: at the owner's word no test, no check and no build ran in the session that wrote the code. The boxes stay open until the check has run.

- Tests written with invented values, not run: `links::tests::a_booking_near_the_amount_is_asked_about_and_never_linked` (1), `payments::tests::a_receipt_of_another_gross_is_asked_about_and_once_paired_shares_one_booking` (2), `links::tests::the_shipments_of_one_order_each_take_the_booking_of_their_amount` (3), `links::tests::documents_and_candidates_have_a_fixed_order` (4), `review::tests::a_filed_document_without_a_date_is_asked_for_it` (5), and `review::tests::a_near_booking_and_a_receipt_of_another_gross_are_questions_of_their_own` for the wording in "Prüfen". None was run on the code before.
- The three new queries were tried by hand in an empty SQLite with invented rows.
- Not measured on a copy of the owner's archive: it needs a build.

Deviations:
- "The sum of a known fee" is read as a payment service's fee of 2,49 % and 0,39 €, figures assumed and not looked up.
- The question of 2. is computed from the documents and not stored, so no migration was needed. "Nein" is kept as an undone pair of `receipts_of`.
- An order still keeps one invoice in "Bestellungen".
