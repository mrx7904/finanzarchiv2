# #207 Every document of a sender counts for the taxes, within a period

**Goal:** The owner assigns all documents of one sender to a tax category in one step, bounded by a period from a day to a day, and a document of that sender that comes in later within the period is assigned by itself.
**Requirements**: FA-107, FA-44 · **Depends on**: #41, #66, #92

The owner on 2026-12-08: "Ich möchte alle Belege eines Absenders zur Steuer hinzufügen können. Z.B. meine Studiengebühren für den Master. Die des Bachelors nicht, also muss ein Zeitraum mit angegeben werden können."

## What stands today (read on 2026-12-08, the code of 0.9.1)

- **An assignment belongs to one document or one booking** (`tax_assignments`, `knowledge/decision-taxes.md`): a category, the share used for work, what someone refunded in cents, and the labour share of a craftsman.
- **"Für die Steuer …" stands at one document** (`src/documents/Values.tsx`), **at several chosen in Dokumente** (`src/documents/Several.tsx`) **and at one booking** (`src/money/BookingDetail.tsx`). For a sender the owner filters Dokumente, chooses the rows and assigns them, and does so again for every fee that comes in later.
- **Nothing knows a sender or a period.** No rule assigns by itself. `knowledge/decision-taxes.md` names "the proposals of a category by words" as left out of 1.0.
- **What was refunded is an amount per assignment.** The owner's study is assigned with two thirds as refunded (`knowledge/decision-taxes.md`, "The owner's study"), which today is reckoned and typed for each fee.

## Required

1. **"Für die Steuer …" for a sender.** From a document ("Alle von … für die Steuer …"), from a partner in Einstellungen and from Steuern the owner opens one dialog: the sender, the category, the share used for work, what is refunded, and the period.
2. **The period** is "von" a day and "bis" a day, each optional. Without "bis" the rule runs on, without "von" it reaches back to the first document. A document belongs to the period by its own date (the invoice date, as "Dokumente" shows it), so the fees of the master are told from those of the bachelor by when they were written. The tax year of each document stays the year paid (`knowledge/decision-taxes.md`).
3. **What is refunded can be a share.** For a rule the owner gives the refund as a percentage or a fraction of each document ("zwei Drittel"), and the core reckons the cents per document, rounded as `taxes::counted` rounds. An amount in cents stays possible for a single assignment.
4. **Before it is saved the dialog says what it takes:** how many documents of the sender lie in the period, their sum, what of it counts, and how many are left out because they are assigned already. The figures come from the core.
5. **The owner's own assignment wins.** A document or its payment that is assigned already keeps its assignment. "One payment, one assignment" holds: a document whose linked booking is assigned is left out and counted in 4.
6. **It is kept as a rule.** A document of the sender that comes in later with a date inside the period is assigned by itself when it is filed, as a decision with "Warum?" and "Rückgängig" (FA-21). A document whose date is not known is not assigned and waits for its date.
7. **Who the sender is.** The rule holds the party, with every spelling the party has (`knowledge/decision-parties.md`), so a fee under another spelling of the university is taken too. Two parties joined later keep the rule, a spelling split off leaves it.
8. **Payments without a document.** A switch of the dialog takes the bookings to that party in the period that have no linked document as well, each counted once.
9. **Changing and ending.** A rule can be changed and removed where it is shown. Changing the period or the category sets the assignments the rule made anew. Removing it takes back the assignments it made and keeps each one the owner changed by hand since. Each is one transaction.
10. **Where it shows.** Steuern names at an entry that a rule assigned it, and lists the rules with sender, category and period. Few words: values, short labels and buttons (`knowledge/decision-views.md`).
11. **The export** of a tax year (#69) carries the entries of a rule like any other.

## To be verified

- How a document is tied to its party today, by the value of its sender or by a link of its own, is read in `src-tauri/src/parties` and `checks` before requirement 7 is built. Where a document has only the text of its sender, the issue says how that text finds the party.
  **Settled on 2026-12-09:** by a link of its own, `documents.party_id`. `parties::assign` sets it in the transaction that files the document, from the sender as read, folded as every spelling, else by the IBAN beside it; a join moves the documents, `follow_senders` moves one whose sender was read anew at each start. So the rule holds the party and takes every spelling. On a copy of the owner's archive (counts only) 288 of 288 filed invoices and receipts have a party and a date.
- Whether the date of a document or the day it was paid should bound the period was decided here for the date of the document, from the owner's example. Where a fee of the bachelor was paid in the time of the master, the owner's word decides.
  **Kept:** the code holds it, the date of the document bounds the period and the tax year stays the year paid.

## Done when

- [x] Tests of the core with invented documents, failing on the code before: eight fees of one sender, four before the first day of the period and four inside it, and only the four inside are assigned. A fee filed later inside the period is assigned by itself, one after "bis" is not.
- [x] A test of requirement 3: a refund of two thirds of three fees of different amounts counts the own third of each to the cent.
- [x] Tests of requirements 5, 7, 8 and 9, each named after what it proves: an assignment of the owner kept, a second spelling taken, a booking without a document counted once, a rule removed with one changed entry kept.
- [x] "Warum?" at an entry a rule made names the rule with its sender and period, and "Rückgängig" takes that one entry back without ending the rule.
- [x] A test of the window: the dialog shows the count and the sums of requirement 4 and refuses a "bis" before its "von".
- [x] `npm run check:views` passes for Steuern and the dialog at the four reference sizes and at 960 × 600. Passed on 2026-12-09 with `view=taxes&rules` and `view=taxes&rules=new` added: 0 findings, 661 s.
- [x] `knowledge/decision-taxes.md` says how a rule by sender and period works and how a refund as a share is reckoned. `README.md` says it under "Steuern".
- [ ] Shown to the owner on the owner's archive with the fees of the master. The owner's words stand in `issues/README.md`, or the row says the look is open. **Open:** the owner was away, the row says the look is open.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Decided on the owner's behalf (2026-12-09)

- Only filed invoices and receipts are taken. A receipt paired with its invoice is that invoice's payment and is no document of its own, a payslip never.
- "Auch Zahlungen ohne Beleg" takes the bookings out to the party, none in.
- An entry of a rule is no row of `decisions`: "Rückgängig" there lets a document wait for "Prüfen". The entry carries its rule, "Warum?" and "Rückgängig" stand at it in Steuern ("So zählt …"). "Rückgängig" and "Keine Steuer" keep it back from the rule.
- The rules stand in a dialog "Regeln …" of the top bar of Steuern, so the four steps of the view keep their blocks.
- The refund as a share is typed as "2/3", "66,67 %" or in words ("zwei Drittel") and kept on each entry as cents. A gross corrected later keeps those cents until the rule is changed.
- At each start every rule is applied again, after the parties are merged: what came since is taken, an entry whose document left the party or the period goes.

## Out of scope

- Proposing a category by the words of a document without the owner's rule, left out of 1.0 and still a step of its own.
- A rule by category of spending or by words of the purpose. This issue knows a sender and a period.
- Tax advice, a rate or a refund reckoned. The sums stay sums (FA-44).
- The travel of a part-time study and the meal allowances, named as left out in `knowledge/decision-taxes.md`.
