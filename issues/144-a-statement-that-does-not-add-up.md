# #144 A statement that does not add up is asked in Prüfen

**Goal:** A statement waiting on its balance shows in "Prüfen", in the count and in the tray, and an undone filing stays undone.
**Requirements**: FA-21, FA-22, FA-25 · **Depends on**: #20, #99

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- A statement that failed `check:balance` waited with no group in "Prüfen", was not counted, and "Zur Frage" found nothing.
- After a second "Rückgängig" of a filing the owner's earlier "Ja" stayed and the next check filed it again by itself.

## Done when

- [ ] `check:balance` has its group with the sums and an answer.
- [ ] "Rückgängig" clears the owner's earlier acceptance.
- [ ] Tests.

## Evidence

Open.
