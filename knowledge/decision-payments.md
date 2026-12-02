# Decision: PayPal payments and Amazon orders

**Decided:** 2026-11-26 (#32, FA-36). Amazon: the owner downloads the invoice, the app never signs in at Amazon (the owner's answer of 2026-11-26) · applies to `src-tauri/src/readers/paypal.rs`, `src-tauri/src/payments.rs`, `src-tauri/src/orders.rs`, the order number in `readers/invoice.rs` and `links.rs`, the tables `receipts_of` and `orders` (migration 0021), "Bestellungen" in "Dokumente"

Taken over from 1.0 (`decision-paypal-payments.md` there, 2026-11-15): only PayPal's own domain counts, the seller's invoice first, two mails of one payment are one.

## PayPal

- **Only the text of a mail from PayPal's own domain** (`paypal.de`, `.com`, `.at`, `.ch` and the others, with any subdomain) is a PayPal payment. A document that only names PayPal, or a sender like `paypal.de.example.com`, goes the way of every document.
- **Code reads it** (`readers::paypal`), measured on the owner's 79 PayPal mails (masked):
  - the payee from "Händler …", else PayPal's sentence ("Sie haben 9,99 € EUR an … gezahlt"), else the subject ("Beleg für Ihre Zahlung an …"), the dots of a cut name dropped;
  - the amount from the sentence, else "Gesamtbetrag";
  - the day from "Transaktionsdatum", else the day of the mail;
  - PayPal's transaction code from "Transaktionscode" or "Transaktions-ID", on its line or the next, stored as the number;
  - the seller's order number from "Bestellnummer";
  - the field `paid_via` = PayPal.
  The reader of invoices does not run on such a mail. In the intake it is a receipt by code (signal `paypal`) when payee, amount and day were read.
- **In the mail round** a PayPal mail is read by code and never asked about. A second mail with a transaction code already taken is not taken ("Eine zweite Mail derselben PayPal-Zahlung, nicht übernommen.", `mail_messages.paypal_code`). Documents of one payment already in the archive are merged at start (`payments::merge_twins`): the first stays, the others go to the Papierkorb, unless the owner did something with them.
- **The seller's invoice first** (`payments::pair`): an invoice with the same gross, its date within 10 days of the payment, and the seller's name (folded, one in the other) or the order number makes the PayPal mail its receipt (`receipts_of`, rule `receipt.seller-invoice:1`). Exactly one must fit, else the PayPal mail stays the payment itself. The booking the PayPal mail was linked to then belongs to the invoice as well (rule `link.receipt:1`). The window names the pair in the preview of both.
- **The money counts once.** The bookings are the money of the archive. A PayPal payment paid from the bank is its booking, with the PayPal mail and the seller's invoice as its documents. A payment from the PayPal balance or a card has no booking of a statement here, and its mail stands for it (for the evaluations of stage 5).

## Amazon

- **An order mail is an order, not a document.** A mail from Amazon's own domain is read for its order numbers (`302-1234567-1234567`), the day of the mail and, where it names one order, its total (`orders::read`). Without a PDF it is not taken ("Eine Bestellung bei Amazon (…), die Rechnung lädst du bei Amazon herunter."). Orders are kept in `orders` by number.
- **The owner downloads the invoice** into the inbox or the downloads. The reader of invoices reads the order number (Amazon's form anywhere, else after "Bestellnummer" or "Bestellnr."), `orders::match_invoices` matches the invoice to its order, and `links` finds its booking by that number in the purpose as it does by an invoice number.
- **"Bestellungen …"** in "Dokumente" lists the orders, newest first, with the invoice or "Rechnung fehlt" and how to get it.
- **The mails looked at before #32** are read once more for their orders: migration 0021 sets every mailbox back to the start of its reach, a known mail is skipped by its hash, and a known mail of Amazon whose orders were not read is fetched once more for them (`mail_messages.orders_read`).

## Open and paid

**Decided:** 2026-11-30 (#63, FA-63) · applies to `src-tauri/src/invoices.rs`, the filter "Beleg" of `commands::money::bookings_page`, migration 0029

- **Only a filed invoice** has a payment. A receipt, a statement, a payslip or a document that waits has none.
- **Paid** is an invoice with a link to a booking that was not undone (the day of the booking), or with a paired PayPal receipt (`receipts_of`, the day of the receipt). A link is the evidence of the money, so it wins over the receipt.
- **Due** is the due date read or corrected, else 30 days after the date of the invoice (`invoices::DUE_AFTER_DAYS`), else after the day it came in. **Open** until that day, **overdue** after it.
- **No longer expected**: an invoice dated before the first statement of every account. No booking of the archive could have paid it, so it says nothing, neither open nor paid. Without any statement no invoice is expected to be paid.
- **Without a document** in "Umsätze" is a spending (an amount below zero) without a link, that is no move between own accounts and that the owner did not mark "Braucht keinen Beleg", itself (`bookings.needs_no_document`) or by its party (`parties.needs_no_document`). Income, the salary among it, is never without one. "Mit Beleg" is every booking with a link.
- **To the window**: `DocumentRow.payment` and `paymentDay`, the filter "Zustand" of Dokumente with "offen" and "überfällig", the step "n Rechnungen überfällig" of Start (`overdue_invoices`), the lookup `offene_rechnungen` of the chat, "Braucht keinen Beleg" at a booking (`set_needs_no_document`).

## Reading again keeps a statement's bookings

Found on a copy of the owner's archive: the readers' version 6 re-read every document in one transaction, and re-reading a statement deleted its bookings, which links, moves and the owner's corrections refer to since #23 to #25. The foreign keys refused it and nothing was read again. Now a statement read again as before keeps its bookings and everything on them (`statements::unchanged`). When it reads otherwise, its links, moves and the bookings in corrections are let go first (`statements::detach`), and the rules find the links again.

## Measured

Tests with invented mails, documents and bookings:
- `readers::paypal::tests`: payee, amount, day, code and order of the layout, the payee from the sentence or the subject, the code on the next line, only PayPal's own domains;
- `payments::tests`: the seller's invoice pairs and takes the booking, the order number pairs when the names differ, two fitting invoices pair none, two mails of one payment are one and a held one stays;
- `mail::round::tests`: PayPal by code once, a forged sender to the model, Amazon's orders with total and day, a known Amazon mail read once more for its orders, no command writes;
- `orders::tests`, `statements::tests` (a statement read again keeps its bookings).

On a copy of the owner's archive, 2026-11-26, counts only: 353 documents read again without a broken foreign key. 80 PayPal mails: amount and day read by code in 80, the payee in 71, the transaction code in 62, the order number in 73. 78 filed, 2 waiting (sum, duplicate), 26 linked to a booking. No two of one payment, no seller's invoice that fits yet.

On the owner's two mailboxes, 30 days, read only, counts only (`measure --reader mail --days 30`, gemma4:12b-it-qat, model unloaded afterwards): 281 mails, 14 PayPal payments read by code (all 14 with their transaction code, no second mail of one), 39 Amazon orders told and none taken as a document, 4 mails with PDF attachments and 1 as its text, 207 left out by code, 16 by the model. 21 mails went to the model, 41 did in the same days before #32. 61 s.

On a copy of the owner's archive, 2026-11-30, counts only (`measure --reader commands`, the copy deleted afterwards): of 33 filed invoices 23 paid, 2 open, 8 overdue, none too old to expect. 1,600 of 2,331 bookings are spendings without a document. The payments of all invoices took 0.2 ms, `list_documents` with them 3.7 ms.

## Open

- No total was read of the 39 Amazon orders: their mails print it otherwise than at the start of a line. The order number, which matches invoice and booking, was read in all.
- The payee is missing in 9 of the 80 PayPal mails of the archive, in the text and in the subject.

## A PayPal payment pairs with its own invoice (#150, 2026-12-02)

Found in the bug hunt of the night:
- One invoice was paired with two PayPal mails of the same amount to the same seller; an invoice paired already is no longer offered.
- Pairing read the first stored reading of a field, not the owner's correction; it reads the value that counts (`checks::chosen`).
- The invoice of a pair took the booking of its PayPal mail only when the mail was linked before pairing; at every pass an invoice of a pair without a link takes its receipt's booking (`share_bookings`), unless the owner answered its question.
- `merge_twins` deleted a twin the owner had worked on beyond a value (a name, a link, a tax assignment); such a twin is kept.
- A folded name of fewer than 4 letters is no part of another ("hm" of H&M in "schmidt").

Not done: "Rückgängig" of a pair, and orders still match an invoice by any reading of its order number, which is printed on the invoice either way.

## What PayPal's mails print besides the sentence (#153, 2026-12-02)

From the mails that waited after the first round: the payee under "Zahlung an" on the next line, the amount after "Summe" or "Rückzahlung insgesamt" when the sentence is missing, a refund's sentence of the original payment never its amount, "Zwischensumme" and "Steuer" as net and tax when they make the amount. A payment mail read again is a receipt by code, whatever the model called its mail. Details in `decision-reading.md`, #153.

## Linking where a person would (#163, 2026-12-02)

On the owner's "Prüfe auch, wie die Belege und Rechnungen verknüpft werden." Five gaps read in the code, each closed. Nothing new is linked by itself where a person would have to look: the archive asks.

- **A booking near the amount is asked about** (`links::near`, in `links::find`). When no booking of a document's amount lies in its days, the bookings of the same direction that miss it by at most 3 % (`parameters::NEAR_PERCENT`), or by a payment service's fee of 2,49 % and 0,39 € (`FEE_SHARE`, `FEE_FIXED`), whichever is more, become its question in "Zahlung zuordnen". The booking that names the party, the sender or PayPal stands first, then the nearest amount, then day and id. The question starts with "Betrag weicht um … ab." (`links::difference`). It is never linked by a rule, the answer is a link of `link.owner:1` as every answer is. The two figures of the fee are an assumption of the build, not looked up at PayPal: they only widen what is asked for small amounts, where 3 % is a few cents.
- **A receipt of another gross is asked about** (`payments::pair_questions`, group "Beleg und Rechnung", key `link:pair`). A filed receipt without a pair, whose payee is the sender of a filed invoice (`names_match`), whose day lies within 10 days of it and whose gross is near the invoice's by the same measure, is asked "Gehört dieser Beleg zu dieser Rechnung?" with the invoice's day, gross and name. Each receipt is asked about one invoice, the nearest in amount, then in days, and each invoice once. The question is computed from the documents and stored nowhere, so it goes when a value is corrected. "Ja" pairs them (`receipts_of`, rule `receipt.owner:1`). "Nein" is kept as an undone pair: the receipt stays the payment itself and no rule pairs it later.
- **A pair is one payment.** At the start and the end of every pass the document of a pair without a link takes the booking of the other (`payments::share_bookings`, now both ways: `link.receipt:1` for the invoice, `link.pair:1` for the receipt). The invoice of a pair whose receipt shows another amount does not look for a booking of its own amount, which would be next month's: the receipt is what was paid.
- **The shipments of one order** (`links::paid_by`). A booking that names a number is matched against the documents it names that no earlier booking paid: one of them or a sum of some, the fewest documents first, then the earliest. Before, it had to be the sum of all of them, so an order charged shipment by shipment never linked. Above 12 documents named by one booking only all of them or one alone is tried (`MAX_NAMED`).
- **A fixed order.** The open documents are taken by date, then id, the free bookings by day, then id, and the candidates of a question keep that order. Before, the order of the rows decided which of two documents of one amount took a booking.
- **A filed document without a date is asked for it** (`links::undated`, group "Datum fehlt", key `link:date`): a filed invoice or receipt with a gross and no date, no link and no answer. "Welches Datum hat das Dokument von …?" takes a date as a correction of the owner (`corrections::correct`), after which the rules look for its booking. "Ohne Datum" (the owner's value `no_date`) leaves it and asks no more. A payslip without its month is not asked, its month is checked before it is filed.

Not done:
- An order still keeps one invoice in "Bestellungen" (`orders.document_id`), and an order links to no booking by itself. The invoices of its shipments link by its number.
- "Rückgängig" of a pair, as before.
- The counts on a copy of the owner's archive, before and after: not measured, the build was not run in the session that wrote this.
