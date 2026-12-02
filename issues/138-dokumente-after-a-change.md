# #138 Dokumente follows a change of kind and reads large on its own

**Goal:** After "Art ändern …" or a correction the values, fields and reasons are those of now, every kind can be chosen, and "Groß lesen" keeps its keys to itself.
**Requirements**: FA-72, FA-54, FA-61 · **Depends on**: #54, #72, #99

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- After "Art ändern …" the values, "Wert hinzufügen" and the reasons stayed those of the old kind; after a correction the reasons stayed.
- The single "Art ändern …" offered 5 of the 9 kinds.
- In "Groß lesen" the arrow keys also moved the selection in the list; for a mail or CSV the large view disappeared but stayed set and opened by itself on the next PDF; Entf and Enter reached the hidden row.

## Done when

- [x] Values, fields and reasons load again after a change of kind, a correction and an undo.
- [x] The dialog offers every kind of `describe.ts`.
- [x] "Groß lesen" takes the focus, keeps its keys, and closes where it cannot show.
- [x] Tests where the logic is pure.

## Evidence

Built, 2026-12-02. Seen in the dev build with `?mock`: the space bar on a PDF opens "Groß lesen" with the focus inside it, two arrows down leave the selection of the list as it was, Escape closes it; the large page fills the window as before. The reload of values, fields and reasons after a change was checked by typecheck and lint. Counts of the check in the commit.
