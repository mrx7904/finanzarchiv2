# #126 Reading a statement again keeps the owner's decisions

**Goal:** When a statement is read anew and its bookings changed in their text, what the owner decided on them goes to the new bookings instead of being lost.
**Requirements**: FA-25, FA-15 · **Depends on**: #20, #32, #122

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- `statements::store` keeps the bookings only when every booking reads exactly as before. Otherwise `forget` deletes them with the owner's categories, "Braucht keinen Beleg", tax assignments, undone moves, the owner's moves into cash (whose cash half stayed and counted twice) and the owner's links, which the rules never find again.
- On the path where the bookings read the same, the head of the statement (days, balances, IBAN) stayed as first read.
- Questions of "Zahlung zuordnen" kept booking ids that went or were replaced.

## Done when

- [x] Reading again maps each old booking to its new one (the same day and amount, the same text first, then by place) and hands over what hangs on it with `overlap::hand_over` before the old ones go.
- [x] The head of a statement read again is written anew where it changed, and the opening follows.
- [x] An open question whose candidates went or no longer count is asked anew.
- [x] Tests: a statement read again with a changed purpose keeps a category, a tax assignment, an owner link and an owner move.

## Evidence

Built, 2026-12-02. `statements::tests::a_statement_read_again_with_changed_bookings_keeps_the_owners_decisions` (a link of the owner, a category, "Braucht keinen Beleg", a tax assignment and an open question follow the rent read with another purpose, nothing doubled, 0 broken foreign keys) and `a_statement_read_again_writes_its_head_anew`; both fail on the code before. The owner's move into cash follows by the same `hand_over` and is not tested on its own. Counts of the check in the commit.
