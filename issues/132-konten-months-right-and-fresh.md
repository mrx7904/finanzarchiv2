# #132 Konten shows each month right and current

**Goal:** Each month of an account in Konten is missing when no statement covers it, and Konten follows new statements.
**Requirements**: FA-91, FA-27, FA-28 · **Depends on**: #91, #108

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- A month was taken as covered when only the day of a statement's old balance fell in it, so a missing February showed as covered by March, and the month before the first statement as "stimmt".
- The month fields, "Was den Konten fehlt" and the statements did not refresh after a statement was read, and "Erneut versuchen" did not ask for them again.
- An incoming booking marked as a move with no other half was shown as a move out of its own account with a negative amount.

## Done when

- [x] A month counts as covered only by a statement whose days after its old balance reach into it.
- [x] Months and statements reload with the accounts.
- [x] A move alone is shown in its own direction.
- [x] Tests.

## Evidence

Built, 2026-12-02. `account_months::tests::a_month_is_covered_only_by_the_days_after_the_old_balance` and `a_move_alone_that_came_in_stands_in_its_own_direction`. The reload of the months in Konten was checked by typecheck and lint. Counts of the check in the commit.
