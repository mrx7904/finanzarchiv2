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

- [ ] The bridge counts the bookings the balances count.
- [ ] A rest group is made whenever anything falls outside the named ones.
- [ ] The fixed costs and the decision say the same.
- [ ] "Erneut versuchen" loads again.
- [ ] A figure without a target is no button; a single point's dot stands on it.
- [ ] Tests.

## Evidence

Open.
