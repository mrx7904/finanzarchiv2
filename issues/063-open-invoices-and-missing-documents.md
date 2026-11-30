# #63 Invoices open and paid, bookings without a document

**Goal:** The owner sees which invoices are not paid yet and which spendings have no document, without looking at each row.
**Requirements**: FA-63 · **Depends on**: #24, #46, #48

The archive knows the due date of an invoice (FA-16) and the booking that paid it (FA-29), but as of 0.7.0 no list tells "offen" from "bezahlt": the booking shows only inside the values of one document. Nor does "Umsätze" tell which bookings have no document. 1.0 had both ("Rechnungen … bezahlt und offen", the lists "Ohne Beleg" and "Beleg ohne Buchung").

## Done when

- [x] A row of an invoice in Dokumente says "bezahlt" with the day, "offen" with the due date, or "überfällig" when the due date has passed and no booking paid it. The core decides, with the rules recorded in `knowledge/decision-payments.md`: what counts as paid (a link, a paired PayPal receipt), and from when an invoice without a booking is no longer expected (older than the first statement of every account).
- [x] The filter "Zustand" of Dokumente gains "offen" and "überfällig", each with its count.
- [x] "Umsätze" gains the filter "Beleg": "mit Beleg", "ohne Beleg". Moves between own accounts, salary and bookings of a party marked as needing none are not counted as "ohne Beleg". "Braucht keinen Beleg" at a booking and at a party sets and undoes that.
- [x] "Start" lists "n Rechnungen überfällig" as a step that opens the filtered list.
- [x] The chat gains a lookup for open invoices, checked like its other numbers (`knowledge/decision-chat.md`).
- [x] Tests in the core with invented invoices and bookings: paid by a link, paid by a receipt, open, overdue, too old to expect.
- [x] Measured on a copy of the owner's archive, counts only: how many invoices are open and overdue.
- [ ] A sample of 10 checked by the owner.

## Evidence

Built on 2026-11-30. The rules stand in `knowledge/decision-payments.md`, "Open and paid".

- `invoices::tests`: with invented invoices and bookings, one paid by a link (the day of the booking), one by a PayPal receipt (the day of the receipt), one open with its due date, one overdue 30 days after its date without a due date, one older than the first statement and no longer expected, a receipt that is no invoice, a link undone that makes its invoice overdue again, and the chat's lookup `offene_rechnungen` naming the overdue and the open one with the amount as code wrote it and both as sources.
- `commands::money::tests::a_spending_without_a_document_is_found_and_a_marked_one_is_not`: "ohne Beleg" finds the plain spending only, not the linked one, the move, the one marked itself, the one marked by its party, nor the salary. "mit Beleg" finds the linked one.
- The window: `src/documents/describe.test.ts` (the mark and the line "bezahlt am", "fällig am", "fällig seit", the filter "offen" and "überfällig", a waiting invoice stays "prüfen"), `src/start/steps.test.ts` (the step and its target), `src/money/describe.test.ts` (the filter "Beleg").
- On a copy of the owner's archive, 2026-11-30, read only, counts only, the copy deleted afterwards: 23 invoices paid, 2 open, 8 overdue, none too old. 1,600 of 2,331 bookings are spendings without a document. All payments in 0.2 ms, `list_documents` with them 3.7 ms (3.2 ms before).

Open: the sample of 10 checked by the owner. UNVERIFIED in the Tauri window: the row, the filters, "Braucht keinen Beleg" and the step of Start were built against the stand-in of the core and its tests, not clicked in the window.

## Out of scope

- Reminders and notifications: `spec/concept.md`, "Not in scope".
- Paying an invoice from the app.
