# #145 The kind the owner chose stays

**Goal:** Reading again, by code, by the model or by the page as an image, never changes a kind the owner set.
**Requirements**: FA-14, FA-20, FA-21 · **Depends on**: #99

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- A scan re-read after an update asked the image model without its kind and overwrote the owner's kind.
- The hints of mail re-kinded a waiting mail document whose kind the owner had set.

## Done when

- [x] A kind with the owner's signal is never changed by a reader and is handed to the image model.
- [x] Tests.

## Evidence

Built, 2026-12-02. `documents::tests::the_kind_the_owner_chose_stays` (a reader, the image and a mail's hint leave it, the owner changes it). The path through the image model is not tested end to end. Counts of the check in the commit.
