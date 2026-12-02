# #135 The evaluations add up across accounts and categories

**Goal:** The bridge from one balance to the next counts what the balances count, every spending lands in its own group, and a failed load can be tried again.
**Requirements**: FA-37, FA-41, FA-86 · **Depends on**: #86

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The bridge counted income and spending of accounts without an opening or before it, which the balances leave out, and showed the difference as "Abweichung zur Bank"; moves on an opening day were counted the same way.
- Without a group "Übrige" a spending of another category landed on the last named one, in the five years and on Start.
- The fixed costs counted ended recurring payments, the decision says running ones.
- A failed load locked Auswertungen on an error page whose retry reloaded the whole window.
- "Übrig", "Kontostand" and "Ohne Beleg" looked like buttons and did nothing; a line of one value put its end dot at the right edge.

## Done when

- [x] The bridge counts the bookings the balances count.
- [x] A rest group is made whenever anything falls outside the named ones.
- [x] The fixed costs and the decision say the same.
- [x] "Erneut versuchen" loads again.
- [x] A figure without a target is no button; a single point's dot stands on it.
- [x] Tests.

## Evidence

Built, 2026-12-02. `evaluations::steps::tests::the_bridge_counts_only_what_the_balances_count`; the existing tests of the steps and of Start pass with the rest group per booking. The window (retry, figures without a target, the dot of one value) was checked by typecheck and lint. Counts of the check in the commit.
