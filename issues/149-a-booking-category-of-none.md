# #149 "Keine" for a booking and splitting a spelling work

**Goal:** Choosing "Keine" for one booking holds against its party's category, and splitting a spelling takes its bookings.
**Requirements**: FA-30, FA-31 · **Depends on**: #25, #117

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- "Keine" wrote NULL, so the party's category still showed and counted while the window reported success.
- Splitting off a spelling marked by `refold` moved no booking, and such spellings showed 0 bookings.

## Done when

- [x] A booking can hold "no category" apart from "follow the party".
- [x] Split and count by the spelling's own key.
- [x] Tests.

## Evidence

Built, 2026-12-02. `parties::tests::keine_for_one_booking_holds_against_its_partys_category` and `a_marked_spelling_counts_and_splits_its_own_bookings`. Not done: a split spelling's own key (see decision-parties.md). Counts of the check in the commit.
