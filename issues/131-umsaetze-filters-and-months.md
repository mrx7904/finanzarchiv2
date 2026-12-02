# #131 Umsätze keeps its months and filters together

**Goal:** What Umsätze shows always matches the filters the owner sees.
**Requirements**: FA-64, FA-87 · **Depends on**: #64, #87

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The month reached with "‹ Früher" stayed after the filters, the search or a jump changed, so the list looked empty and "Später" was off.
- At S a reload after a change collapsed the scrolled list to three months and dropped the chosen booking.
- After a jump from Auswertungen the owner's own Zeitraum, Richtung and Kategorie were ignored while their marks showed.
- At S, months loaded at the end during a change of filter mixed old and new results.
- A marked day that was no longer shown took the strip of days out of the keyboard's reach.

## Done when

- [x] A change of filter, search, jump or account goes back to the newest months.
- [x] A reload at S keeps as many months as were loaded.
- [x] A filter the owner sets after a jump replaces the jump's filter of the same kind.
- [x] Loading more waits while a change loads.
- [x] A day not shown is no mark.

## Evidence

Built, 2026-12-02. Seen in the dev build with `?mock` at 2400 px: the newest months 2026-03 to 2026-01, twice "‹ Früher" to 2026-01 to 2025-11, a search: back to 2026-03 to 2026-01 with "Später" off as the newest are shown. The reload at S, the jump filters and the loading at the end were checked by typecheck and lint only. Counts of the check in the commit.
