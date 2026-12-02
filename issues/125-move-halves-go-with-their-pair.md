# #125 A half of a move the app made goes with its pair

**Goal:** A half the app made for a move (`made_by` of a rule) never outlives its pair, and the owner's "Rückgängig" of a move survives the statement that brings the other account's own booking.
**Requirements**: FA-28 · **Depends on**: #23, #108

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- `statements::detach` (a statement removed or read anew) deleted the pair but left the half the app made: it went on counting in the other account and, no longer a move, as income; reading the statement again made a second half.
- `moves::give_way` deleted an undone pair with the half, so the move the owner had taken back was found again.
- `moves::give_way` deleted the half while a correction, a tax assignment or a link still pointed at it: the foreign key refused it and the statement of that account could never be read.

## Done when

- [x] When a pair goes because its statement goes, a half the app made by a rule goes with it; a half of the owner's "Umbuchung nach …" stays out of this (#126 keeps it).
- [x] `give_way` keeps an undone pair as the record of the owner's "Rückgängig" on the statement's booking alone, so the rules do not pair it again.
- [x] `give_way` clears what points at the half before removing it, so no statement fails on it.
- [x] Tests for each of the three.

## Evidence

Built, 2026-12-02. `moves::tests::a_made_half_goes_with_the_statement_of_its_other_half` and `an_undone_move_stays_undone_and_a_category_on_the_half_blocks_nothing`; both fail on the code before (2 of 8 failed). Counts of the check in the commit.
