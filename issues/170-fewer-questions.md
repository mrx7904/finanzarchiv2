# #170 Prüfen asks only where a person would have to

**Goal:** What a rule can be sure of is decided by the archive itself, as a decision with "Warum?" and "Rückgängig"; Prüfen keeps only the real doubts, and the owner checks as little as possible.
**Requirements**: FA-21, FA-29, FA-36, FA-22 · **Depends on**: #163, #167, #168, #169

The owner on 2026-12-02, after a case was left to a question: "das soll aber automatisch gehen, ich möchte so wenig prüfen müssen wie möglich." #163, #167 and #168 made many cases "asked, never linked by itself"; this issue turns that around where it is safe.

## What Prüfen held on 2026-12-02 (0.8.3, read-only copy, counts only)

- 33 open questions which booking paid a document. 28 of them have exactly one candidate: 4 of the same amount, 24 of another amount (most within 1 to 7 %, a few 20 % or more). Several documents share the same one candidate: up to 7 receipts of one round amount point at one booking of a slightly smaller amount, days apart (authorisations of a payment service whose final charge is lower).
- 13 documents waiting: 7 without a gross that no reader found (mails, all also "Ohne Absender, Nummer oder Datum lässt sich ein Doppel nicht ausschließen"), 3 whose gross only the model or the page image read, 2 without net or tax, 1 date not plausible (#169), 1 with a foreign currency.

## Required

1. **Measure first.** On a copy of the owner's archive (`%APPDATA%\de.mrx7904.finanzarchiv2`, copied with PowerShell, read only), sort every open question and every waiting document into classes by its cause, counts only, and write the table into `decision-checks.md`. Nothing of the archive enters the repository.
2. **One sure candidate is a decision.** A question with exactly one candidate is decided by itself when the candidate is no candidate of another open document, the payee of the booking names the document's sender or party (or the PayPal purpose names it, #168), and the amount is the same, or differs by a fee or a conversion the rules of #163 accept, or the booking lies up to 14 days before the date (#167). It becomes a link with its own rule and "Warum?", undoable. Where several documents point at one booking, nothing is linked by itself.
3. **Authorisations.** A receipt that only authorises an amount ("autorisiert", "Autorisierung") is no payment of its own: it waits for nothing and asks nothing, it pairs with the final receipt or booking of the same payee and order where one exists, else it is filed as an authorisation without a booking.
4. **Values the archive can trust alone.** A gross that only the model or the page image read files by itself when it stands in the text of the document as an amount at a total word; net or tax missing does not hold a document whose gross is sure; a mail without any amount is no invoice or receipt to wait (it is filed as what it is, or as a document without a gross), never held by "Doppel nicht ausschließen".
5. **What stays asked:** two or more candidates that nothing tells apart, a date that is not plausible, an amount in a foreign currency without a booking, and every case where the owner answered before (an answer of the owner is never overridden).
6. **Count after.** On a copy after the build: the open questions and waiting documents before and after, by class.

## Done when

- [x] Tests with invented documents and bookings for 2 to 5, each failing on the code before, and one that keeps a real doubt asked.
- [ ] The tables of 1 and 6 in `decision-checks.md`, counts only.
- [x] The check passes (2026-12-02: 776 files, 0 errors; cargo test 555 passed, 5 ignored, plus 3; vitest 354).

## Built (2026-12-02, unverified)

Tests and the check were not run in the session that built this, they run with the coordinator. Nothing above is ticked.

- **1, measured:** the tables by cause stand in `knowledge/decision-checks.md`, "Fewer questions": 33 open questions and 13 waiting documents before, 7 and 3 expected after, reckoned from the copy and not counted.
- **2:** `link.near:1` and `link.early:1` decide the one candidate whose payee is the document's own and that no other document points at. On the copy none of the 28 questions with one candidate was such a case: the booking named another payee, or two documents shared it. 26 questions go because they were none (a booking of another payee near the amount, candidates of an older pass that no longer fit, a pair asked twice).
- **3:** a PayPal mail that only authorises is marked by code (`authorised`), linked where a rule is sure, never asked, and takes the final charge of its order by `link.authorised:1`. A till's "Autorisierung erfolgt" is a payment and is left as it is.
- **4:** a gross of the model or the image in a line of the gross, a sure gross without net or tax, a mail without any amount.
- **5:** left asked on purpose: two candidates nothing tells apart, a booking two documents point at, a booking of the amount that names another payee or nobody, the settlement of a credit card, a date that is not plausible, a foreign currency, a gross of the model no line of the gross prints, and every answered question.
- **6, count after:** open, to be taken on a copy after the build.

The rules stand in `knowledge/decision-payments.md` and `knowledge/decision-checks.md`, both "Fewer questions".
