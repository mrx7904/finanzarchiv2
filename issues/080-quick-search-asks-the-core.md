# #80 The quick search asks the core

**Goal:** The quick search finds every booking and every party of the archive, and opening it loads nothing the owner did not ask for.
**Requirements**: FA-80 · **Depends on**: #58, #62

Found by reading the code on 2026-11-28 and held against the archive of the Mac. Every time the quick search opens, `loadFindings` in `App.tsx` loads all documents, all accounts and the newest 2,000 bookings, shows 500 of them and takes the parties from those 2,000. The archive of the Mac holds 2,331 bookings after its first import, so the oldest bookings and the parties that occur only there cannot be found. The window filters and sorts them, which is a rule of the core (`knowledge/conventions.md`, "The UI holds no business rule").

## Done when

- [ ] One command of the core answers the typed text with at most 20 hits per group: documents, accounts, parties and bookings. Nothing of the archive is loaded when the quick search opens, the views and actions show at once.
- [ ] A party is found whichever booking carries it, by its name and by a spelling (FA-30). A booking is found by party, purpose and amount as typed ("34,12").
- [ ] The search waits 150 ms after the last key, and an answer to an older text is thrown away (as #59 asks for "Umsätze").
- [ ] A hit opens its place: a booking the one booking (#58), a party its bookings, a document the document.
- [ ] Measured on a copy of the owner's archive and on 50,000 generated bookings: an answer in under 50 ms.
- [ ] Tests in the core with invented data: a party that occurs only in the oldest booking, a hit by amount, the limit per group, umlauts and "ß".

## Out of scope

- Finding a document by the text of its pages: #62, whose hits this command passes on.
