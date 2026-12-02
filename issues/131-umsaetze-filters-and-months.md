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

- [ ] A change of filter, search, jump or account goes back to the newest months.
- [ ] A reload at S keeps as many months as were loaded.
- [ ] A filter the owner sets after a jump replaces the jump's filter of the same kind.
- [ ] Loading more waits while a change loads.
- [ ] A day not shown is no mark.

## Evidence

Open.
