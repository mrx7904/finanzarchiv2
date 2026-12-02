# #123 An account made by hand can be removed

**Goal:** An account without statements that the owner made can be removed again, with what it holds.
**Requirements**: FA-68 · **Depends on**: #68

The owner on 2026-12-02: "Kann keine manuell angelegte Bank wieder entfernen." #68 made "Konto anlegen …" but no way back.

## Done when

- [x] "Konto entfernen …" stands in "Mehr" of the account's Umsätze and in its panel in Konten, only for an account without statements.
- [x] The question names what goes: the account, its bookings by hand that count, its moves into it. Its button is red and says "Entfernen".
- [x] The account goes with its bookings, their changes, links and tax assignments, and its moves with their halves, in one transaction. The statement's booking of a move stays and counts again.
- [x] An account with statements is refused.
- [x] After the removal Umsätze leads back to Konten, and Konten chooses another account.

## Evidence

Built, 2026-12-02. `hand::tests::an_account_without_statements_is_removed_with_its_bookings_and_moves` (a cash account with a move, a changed and a removed booking, a tax assignment and a correction; afterwards nothing of it is left, the withdrawal counts as the bank printed it, 0 broken foreign keys) and `removalGoes` in `src/money/hand.test.ts`.

## Out of scope

- "Rückgängig" of the removal: the question says what goes, the daily snapshot keeps it.
