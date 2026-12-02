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

## Paid by someone else (#166, 2026-12-02)

**Decided:** 2026-12-02 with the owner (FA-97): some open invoices were paid by another person, and the owner transferred that person the money or a part of it · applies to `src-tauri/src/paid_by.rs`, `invoices.rs`, `evaluations.rs`, the group `link:paid-by` of `review.rs`, migration 0039, `src/documents/PaidByDialog.tsx`

- **The owner says it, no rule does.** "Von jemand anderem bezahlt …" at an open or overdue invoice in Dokumente opens a dialog with the person and the owner's transfers to that person, to tick. None ticked means the owner paid nothing back. The persons, the transfers, which are ticked first and what each gives come from the core (`paid_by::offer`, `paid_by::mark`).
- **A private person** (`paid_by::persons`) is a party the owner transferred money to (a booking out that is no move and not replaced) whose name is two to four words of letters, with no legal form and no payment service in any of its spellings (the name of a party has lost its legal form, the spellings have not), that sent no document, and whose IBAN is no own account's and whose name is none of the owner's (`readers::own_names`). There is no column for it: it is read from what the archive holds. The question of "Prüfen" asks only about a person without a category or with one the owner chose, since a rule or the model gives a category to a shop and none to a person.
- **The window of the transfers** is from 30 days before the date of the invoice to 120 days after its due day (`paid_by::parameters`), the due day as `invoices::payments` takes it. A transfer a rule linked to a document of its own is not offered, nor one that has nothing left to give.
- **Stored as decisions.** The invoice gets a row of `paid_by` (migration 0039): the document, the party, the rule `paid-by.owner:1`, what it saw (the person, the gross, the share, the bookings), when, and `undone_at`. The row is the decision itself, as a link and a pair are. It is not a row of `decisions`: that table is the filing of a document, `checks::undo` takes back its newest row and `check:undone` lets a document wait for any undone one, so a payer there would unfile the invoice. Each ticked transfer is a link with the rule `reimbursement` and the cents it gives this invoice, below zero as every link of an invoice.
- **The parts** are given by the core, the oldest transfer first: each gives what it still has until the gross is reached. So a transfer can give parts to several invoices, an invoice can take several transfers, and the parts never exceed the transfer nor the gross. A ticked transfer for which nothing of the gross is left gets no link.
- **Paid, with the owner's share** (`invoices::Payment::PaidBy`): the person, the day of the last transfer or, without one, the owner's day of the decision, and the share as the sum of the parts. It comes before a link and a receipt in `invoices::payments`, since its transfers are links too. It is not overdue and raises no step on Start. To the window: `DocumentRow.paidBy` and `ownShare` ("bezahlt von …" in the list), `DocumentDetail.payer` with "Warum?" and "Rückgängig".
- **"Rückgängig"** (`paid_by::undo`) marks the decision and its links undone: the invoice is open as before and the transfers are free. The undone row stays, so "Prüfen" does not ask about that invoice again. One transfer alone is taken back as every link is (`links::undo`, in "Zusammenhang" and at the booking): the share gets smaller, the invoice keeps its payer, and no answered question is left behind.
- **No reader and no rule overwrites it.** `links::find` leaves an invoice with a payer alone (`open_documents`, `undated`), a corrected gross does not release the owner's share (`corrections::hold_links`), and a pair of invoice and receipt does not hand a transfer on to the receipt (`payments::share_bookings`).
- **Asked where it fits** (`paid_by::questions`, group "Von jemand anderem bezahlt?", key `link:paid-by`). An invoice overdue for 30 days, with no booking of its amount in the days `links::find` looks at, with transfers to exactly one private person in its window and without an answer, is asked "Hat … diese Rechnung bezahlt?". The transfers stand below it, ticked first those whose purpose shares a word of four letters or more with the invoice (its name, sender or item), all of them when together they make the gross or a half, third or quarter of it within 1 €, or one that does so alone. "Von … bezahlt …" opens the dialog of Dokumente with these ticks, "Nein" is kept as a value of the owner (`paid_by_none`) and the invoice is not asked again. The question is computed, stored nowhere, and never decided by itself. An invoice whose booking is asked about in "Zahlung zuordnen" waits for that answer first.

Not done:
- A person is recognised, not stored: a shop named like a person ("Erika Beispiel", a hairdresser) without a document and without a category can stand in the list of the dialog. It is only offered, never chosen by the archive.
- The lists of bookings (Umsätze by category, the months, the days of Start, the hints) still show such a transfer under the person. Only the sums of "Auswertungen" count it by the invoice, see `decision-evaluations.md`.
- A gross corrected below the owner's share keeps the parts as they were.
- A statement read anew with other bookings lets go of the links of its bookings as before (`statements::detach`): the invoice keeps its payer and loses that part of the share.
- A merge of two persons moves the payer to the merged party, splitting them again does not move it back.
- Taxes keep the gross of such an invoice (out of scope of #166), and the other way round, a person who pays the owner back, is a later issue.
- Tests and the check were not run in the session that wrote this, and nothing was measured on a copy of the owner's archive.

Tests with invented invoices, persons and transfers: `paid_by::tests` (one transfer of the whole gross, three that make about half, none at all, one split over two invoices, each with "Rückgängig"; who is a person; the question with the right transfers first, "Nein" and "Ja"; no question with a booking of the amount or with two persons), `evaluations::tests::a_transfer_for_an_invoice_someone_else_paid_counts_in_the_category_of_the_invoices_party`, `archive::tests::the_migration_of_paid_by_keeps_every_document_link_and_booking`.

## What the open invoices showed (#167, 2026-12-02)

**Decided:** 2026-12-02 on the owner's word ("Prüfe die offenen Rechnungen"), after the causes of 14 invoices that stood open were traced on a read-only copy of the archive (the table of the issue, counts only) · applies to `src-tauri/src/readers/means.rs`, `links.rs`, `payments.rs`, `invoices.rs`, `paid_outside.rs`, `evaluations::PIECES`, the group `link:choose` of `review.rs`, migration 0040, the menu of an invoice in `src/documents/Documents.tsx`

Three values are read by code from the words of a document, never by the model (`readers::means`, `READERS_VERSION` 16, so every document is read again once):

- `paid_with`, the means of payment an invoice or a receipt names: `paypal`, `credit_card` (Mastercard, Visa, "Kreditkarte", American Express), `card` (girocard, a debit card, Apple Pay, Google Pay), `debit` (Lastschrift) or `transfer`. Only a line that tells how it was paid counts ("Zahlungsart", "bezahlt mit", "wird … eingezogen", "paid with"), a label alone with the means on the next line. Every such line must name the same one means, so "Wir akzeptieren Visa, Mastercard und PayPal" and "per PayPal oder Kreditkarte" tell nothing. A card settled once a month wins over a wallet named beside it.
- `paid_from` = `balance` on a PayPal mail: a short line names PayPal's balance ("PayPal-Guthaben"), and its amount is the amount paid, or it prints none and no other source (a bank account, a card) is named. A payment split between the balance and the bank is not one: its bank part is a booking.
- `credit_note` on an invoice: a title among the first 15 lines ("Gutschrift", "Rechnungskorrektur", "Stornorechnung", "Credit Note") or a label only a credit note prints ("Gutschriftsnummer"). "Gutschriftverfahren" and a "Gutschrift" inside a sentence are none.

The seven rules:

1. **A receipt paid from PayPal's balance takes no bank booking** (`links::open_documents`). It stands for the payment itself. It pairs with its invoice as every PayPal mail does, the invoice is paid by it (`invoices::payments`, the day of the receipt) and looks for no booking of its own amount (`links::paid_by_receipts`). A bank booking a rule gave such a receipt or its invoice before the text was read so is let go at the next pass (`links::release_balance`): the owner's links stay, and a booking that names the invoice's number. So next month's booking of the same amount is free for next month's invoice.
2. **An invoice paid in two or three parts** (rules `receipt.parts:1` and `link.parts:1`, `links::parts_of`). When no rule is sure of a booking of its amount: the filed receipts without a pair of its payee (the same party, or `payments::names_match`) within 10 days of its date, two or three of them within 2 days of each other (`parameters::PARTS_DAYS`) whose gross together is the invoice's, become its parts, each a row of `receipts_of`. At the end of the pass the invoice takes the booking of each of them (`payments::share_parts`), each a link with that receipt's cents. Without such receipts the same is tried with the free bookings of its payee in its days, each a link with its own cents. Exactly one choice of parts must exist, two are no sure one, and more than 12 candidates are not tried. Each part is a decision of its own with "Rückgängig" (`links::undo`), and a part taken back is not made again. A correction of the gross lets the parts go only when they no longer make it (`corrections::hold_links`).
3. **An invoice that names a credit card is asked against the next settlement** (`links::settlements`). When no booking of its amount lies in its days and none before them (rule 4): the first settlement of a card (`parties::card_settlement`, #105) from the date of the invoice to 45 days after it (`SETTLED_WITHIN`) that still holds its amount, what documents took of it already left out. It is a question of "Zahlung zuordnen" ("Mit Kreditkarte bezahlt. Gehört das Dokument von … zu dieser Abrechnung?"), never linked by itself. The answer links the invoice with its own amount of the settlement (`links::answer`), so one settlement takes several invoices.
4. **A booking of the exact amount up to 14 days before the date** (`EARLY_DAYS`, the rules link from 5 days before) is asked about ("Buchung 8 Tage vor dem Datum. Welche Buchung …"), the nearest to the date first, also when it names the party. Never linked by itself.
5. **The means of payment keep bookings apart** (`links::takes`). An invoice that names a card takes no booking of PayPal ("paypal" in its other side or purpose), one that names PayPal, or a PayPal mail, takes no booking by card (the bank's kind or purpose says "Kartenzahlung", "Visa", "Mastercard", "girocard", "Kreditkarte", and not PayPal: a card behind PayPal is PayPal's booking, #111). This holds for the rules of the amount, the parts and every question. A booking that names the invoice's number still links.
6. **A credit note is a sign on the invoice, not a kind.** Decided by what the code of kinds allows with least change: a new kind would have to enter `Kind::ALL`, the signals, the checks of a kind, the fields of the model, the templates of names, the taxes and every list of kinds in the window, while a credit note is read, checked, named and filed exactly as an invoice is and differs only in the direction of its money. So it carries the field `credit_note`, the rules look for its amount as money in (`links::amount_of`), and it is linked by the rules of every document: the booking of its amount with its party, a word of its sender, else a question. It is never open or overdue: without its booking it says nothing, with it `invoices::Payment::Credited` ("erstattet am …" in the list).
7. **"Bezahlt über ein Konto ohne Auszüge"** (`paid_outside`, migration 0040) at an open or overdue invoice in Dokumente, the owner's word and no rule's. Stored as a decision as `paid_by` of #166 is: the document, the rule `paid-outside.owner:1`, what it saw (the gross and the day of the invoice), when, `undone_at`, one live row per invoice. The invoice is paid (`invoices::Payment::Outside`, on its own date, "bezahlt, Konto ohne Auszüge" in the list), no rule and no question touches it, and its gross counts as spending of the owner on that day (`decision-evaluations.md`). In the preview it stands with its amount, "Warum?" and "Rückgängig" (`paid_outside::undo`), after which it is open as before. A credit note, a paid invoice or one without a gross is refused.

Not done:
- The three values have no row in the values of a document and cannot be corrected by the owner: `fields_of` lists what the model is asked for, and these are never the model's. A means or a credit note read wrongly can only be answered around (the question, "Art ändern …").
- A stored question is not taken back when its candidates no longer fit the means of payment; it is replaced when the rules find others.
- The pair shown in the preview of an invoice paid in parts is one of its receipts, "Rückgängig" of a pair is still missing, and parts let go by a corrected gross leave their receipts paired.
- A settlement keeps the party "Kreditkartenabrechnung" in the evaluations, also the part an invoice took of it.
- The gross and the day of an invoice paid outside are kept as they stood at the decision, a later correction does not move them. Taxes take a credit note as an invoice.
- The statements of a credit card are not read (out of scope, a later issue).
- The counts on a copy of the owner's archive, before and after: not measured. Tests and the check were not run in the session that wrote this.

Tests with invented documents and bookings: `links::tests` (a receipt from the balance that gives back its booking and pays its invoice, parts by receipts and by bookings with one taken back and two choices, the settlement with the invoice's own amount and what is left of it, the booking before the date, a card against PayPal both ways, the credit note and the money in), `paid_outside::tests` (paid, spending under the seller's category, the rules leave it, "Rückgängig", what is refused, the states of a credit note), `readers::means::tests`, `readers::invoice::means_tests`, `readers::paypal::tests::a_payment_from_the_balance_alone_is_marked_and_one_from_the_bank_is_not`, `review::tests::a_settlement_and_a_booking_before_the_date_say_what_they_are`, `archive::tests::the_migration_of_paid_outside_keeps_every_document_link_and_payer`, `src/documents/describe.test.ts`.
