# #166 An invoice someone else paid

**Goal:** An invoice that another person paid for the owner counts as paid, and what the owner transferred to that person for it, whole or in part, is linked to it as the owner's share.
**Requirements**: FA-97, FA-29, FA-21, FA-37 · **Depends on**: #24, #63, #163

The owner on 2026-12-02: some of the open invoices were paid by another person, and the owner transferred that person the money or a part of it. On a read-only copy of the archive (counts only): of 15 invoices shown as open, one is such a case, paid by another person and answered by three transfers of the owner to that person over four months, which add up to about half of it and name the trip, not the seller. The other 14 have causes of their own, written in #167.

## What the code does today (read on 2026-12-02)

- An invoice is paid only by a link to a booking or by a PayPal receipt paired with it (`invoices.rs`, `payments`). Otherwise it is open or overdue and counts on Start.
- A transfer of the owner to a private person is a booking of its own. No rule links it to a document, because neither its amount nor its purpose matches the invoice (`links.rs`).
- In the evaluations such a transfer counts by the category of its party, a person, not by what it paid for.

## Required

1. **"Von jemand anderem bezahlt …"** on an open or overdue invoice (Dokumente, Prüfen): a dialog with the person, chosen from the parties the owner transferred money to (no firm, no own account), and the owner's transfers to that person from 30 days before the date of the invoice to 120 days after its due day, as a list to tick. None ticked means the owner paid nothing back. One short input, no sentences (rule 18 of `decision-views.md`).
2. **Stored as decisions.** The invoice gets a payer (`paid_by`: the document, the party, the decision) and each ticked transfer a link with the rule `reimbursement` and the cents it gives this invoice. A transfer can give parts to several invoices, an invoice can take several transfers, the parts never exceed the transfer nor the gross. Each is a decision with "Warum?" and "Rückgängig" (FA-21), and a reader never overwrites it.
3. **Paid, with the owner's share.** `invoices::payments` gives such an invoice the state "bezahlt von <Person>" with the day of the last transfer or, without one, the day of the decision. The owner's share is the sum of the parts. It is not overdue and raises no step on Start.
4. **Evaluations count what left the owner.** A linked transfer counts as spending in the category of the invoice's party, not of the person. The rest of the gross, paid by the other person, is no spending of the owner.
5. **Asked where it fits.** An invoice overdue for 30 days, with no booking of its amount in the window of `links::find` but with transfers to one private person in the window of 1, is asked in Prüfen with the answer "Von <Person> bezahlt" beside the others, the transfers whose purpose shares a word with the invoice or whose sum is the gross or a half, third or quarter of it within 1 € ticked first. It is never decided by itself.

## Done when

- [x] Tests with invented invoices, persons and transfers, failing on the code before: an invoice with one transfer of its whole gross, one with three transfers that make about half, one with no transfer at all, a transfer split over two invoices; each is paid by the person with the right share, and "Rückgängig" gives the open state back.
- [x] A test of the evaluations: a linked transfer counts in the category of the invoice's party, the share of the other person counts nowhere.
- [x] A test of the question of 5: asked with the right transfers first, never linked by itself.
- [x] The migration keeps every document, link and booking (test on a database of the schema before).
- [x] `knowledge/decision-payments.md` has a section "Paid by someone else (#166)", FA-97 says it.
- [ ] The owner marks the case of 2026-12-02 in the installed app and it leaves the open invoices.
- [x] The check passes (2026-12-02, counts in the commit). The new tests pass; on the code before they do not compile, as the payer did not exist.

## Out of scope

- The other way round: another person pays the owner back for an invoice the owner paid. A later issue once the owner wants it.
- Taxes of an invoice paid in part by another person: Steuern keeps the gross until the issues of Steuern decide.
- The other 14 open invoices, belong to #167.

## Built (2026-12-02, unverified)

Required 1 to 5 are built on the branch `feat/166-paid-by-someone-else`, the tests are written. Nothing above is ticked: no test and no check was run in the session that built it, they run with the coordinator. What was decided while building stands in `knowledge/decision-payments.md`, "Paid by someone else (#166)", and `knowledge/decision-evaluations.md`:

- The payer is a row of the new table `paid_by` (migration 0039) that is the decision itself, not a row of `decisions`, which is the filing of a document and would unfile the invoice on "Rückgängig".
- A private person is recognised from what the archive holds, there is no column for it.
- The core gives the parts, the oldest ticked transfer first, each what it still has until the gross is reached. The dialog has no field for an amount.
- Only the sums of "Auswertungen" count a transfer by its invoice. The lists of bookings behind a figure still show it under the person.
