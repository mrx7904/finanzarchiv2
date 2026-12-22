# #219 Start looks ahead

**Goal:** Start says at a glance what is available until the salary, what the owner has, what waits and what is new. Nothing of it repeats "Auswertungen", which looks back.
**Requirements**: FA-114, FA-43, FA-89, FA-98 · **Depends on**: #89, #133, #172, #218

Asked by the owner on 2026-12-22: "es sollte nicht redundant zu Auswertungen sein. Ein Cool Aussehender, nützlicher Startpunkt, der mir eine gute Übersicht bietet." Of what counts as available: "Nur Giro und Bargeld".

## What stood before

The line of time showed the days back and ahead with the balance of all accounts. The half behind today repeated "Auswertungen", and the balance of all accounts held savings and shares, so it did not say what may be spent.

## Required

1. **Available until the salary** is the large figure: the lowest the giro accounts and the cash reach before the next salary, with the span it may lie in. Regular moves to savings and shares count as money that goes out. Where the money does not last, the view says what is missing.
2. **The course** under it shows what is left on each day on an axis of euros, with the amounts written on it. It steps down at each payment and up at the salary. The figure says what it is made of: the last balance, the payments, the everyday. The pointer and the arrows show any day. A salary fewer than 10 days away lets the way go on to the one after it.
3. **What the owner has** in one row: giro, savings, invested and the sum, each with the day it is known to.
4. **What waits,** the overdue first. With nothing waiting, a stamped sheet says so.
5. **New since the last visit:** the documents that came with what became of them, subscriptions that cost more, the payslip that is due.
6. No new color, no new package, and nothing expected is stored.

## Done when

- [x] Tests of the reckoning: which accounts count, a salary that is near, one that may come early, regular moves, no salary, no statement.
- [x] Tests of the course, the parts of a balance, the last visit and the order of what waits.
- [ ] `npm run check:views` without a finding, with a salary that is near, money that does not last and a day where nothing waits.
- [ ] The check passes: `node scripts/check.mjs`.
- [ ] The owner has seen pictures in the size of their window.

## Out of scope

- The open balance of a credit card, and money moved in from savings: neither is foreseen.
- The chat: #216, #217.
