# #139 Prüfen and its count stay current

**Goal:** The count of "Prüfen" in the sidebar and the questions follow every change, and its keys do only what they say.
**Requirements**: FA-22, FA-47 · **Depends on**: #22, #99

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The count stayed after the owner corrected, filed, changed the kind of or deleted a waiting document in Dokumente, and "Prüfen" did not refresh on new waiting documents.
- Opening another reason showed the previous reason's questions until it loaded, and a failure stayed.
- Keys of Prüfen ignored ⌘ and Strg, so ⌘K also moved the selection.
- "1 Dokumente sind abgelegt."
- Not done: in the overview of reasons an arrow on a focused row still opens it, as the list clicks the row it moves to.

## Done when

- [x] Dokumente tells the count when it changes something; Prüfen reloads on an intake event.
- [x] Another reason starts empty, failures clear on success, an old answer never overwrites a newer one.
- [x] Keys with ⌘, Strg or Alt are left to the window.
- [x] The singular reads right.

## Evidence

Built, 2026-12-02. Checked by typecheck and lint; the count and the reload depend on events of the core the dev build does not send. Counts of the check in the commit.
