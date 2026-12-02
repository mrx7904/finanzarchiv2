# #129 Deleting says truly what goes, and goes whole

**Goal:** The question before deleting documents names the bookings of a statement as going, and a deletion of several documents is one change.
**Requirements**: FA-72, FA-59 · **Depends on**: #72

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- Deleting several documents, or one by the key Entf, listed "Die Buchungen im Konto" as staying, while the bookings of a statement were deleted.
- Abbrechen in the delete dialogs kept the failure for the next opening.
- `delete_documents` removed statements outside a transaction and did not look for moves and links afterwards.
- Page previews of deleted documents stayed in `Vorschau` after "Papierkorb leeren".
- A move to the Papierkorb that failed (a long name, a name taken) left the file in the archive unreferenced and was reported as "already missing".

## Done when

- [x] The question lists the bookings as going whenever a statement is among the documents.
- [x] Abbrechen clears the failure as Escape does.
- [x] The deletion runs in one transaction and moves and links are looked for after it.
- [x] The previews of a deleted document go with it.
- [x] A name in the Papierkorb is shortened to fit and numbered when taken, a failure is logged.

## Evidence

Built, 2026-12-02. `commands::document_view::tests::deleting_several_documents_is_one_change_and_takes_their_page_images` (a failure on the third keeps both others, the page image goes) and `deleteConsequences` in `src/documents/describe.test.ts`. Counts of the check in the commit.
