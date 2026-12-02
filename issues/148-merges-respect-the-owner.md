# #148 Merging parties respects what the owner decided

**Goal:** Merges at start never undo an owner's choice, never join parties kept apart and carry everything of the party they absorb.
**Requirements**: FA-30, FA-66 · **Depends on**: #98, #117

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- `merge_alike` overwrote an owner's "no category".
- Grouping was transitive, so parties the owner kept apart were joined through a third.
- "Autohaus Meyer Hamburg" and "Autohaus Schulz Hamburg" counted as one person's names.
- An owner's "Umbenennen …" was undone at start when the new name folded like a spelling.
- A merge lost "Braucht keinen Beleg" and "ist keine" of the party it absorbed; `refold` merged two parties with different owner categories.
- Automatic merges could not be undone from the window, and undo moved back only the bookings it recorded.
- At start the payees of PayPal bookings were set before documents followed their senders.
- "GmbH & Co. KG" written otherwise did not fold together.

## Done when

- [x] Every pair of a group is checked, an owner's choice counts also when it is none, the person rule needs a name that looks like a person's.
- [x] The owner's name is marked and kept.
- [x] A merge carries "Braucht keinen Beleg" and "ist keine"; different owner categories stay apart.
- [x] The start runs `follow_senders` first.
- [x] Tests.

## Not done

- Automatic merges listed at the party with "Rückgängig", and an undo that also moves back the bookings the intake gave the party since: a view of their own, left for a later issue.

## Evidence

Built, 2026-12-02. `parties::tests::merges_keep_what_the_owner_decided` (fails on the code before) and `a_merge_carries_needs_no_document_and_ist_keine`. Not done: see above. Counts of the check in the commit.
