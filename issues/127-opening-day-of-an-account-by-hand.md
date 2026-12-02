# #127 A booking by hand on the opening day counts

**Goal:** On an account without statements a booking on the day of its opening counts in its balance, and "Startsaldo …" shows the balance it changes.
**Requirements**: FA-68, FA-27 · **Depends on**: #68

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- `accounts::balance_on` and `balances::of_account` count a booking on the opening day only when it belongs to the earliest statement. An account without statements has none, so a booking by hand on the day the owner opened it ("Startsaldo … am" is today by default) never counted in the balance while the evaluations counted it.
- "Startsaldo …" opened with 0 and today instead of the saved value, so saving to look overwrote it, and Enter did nothing.

## Done when

- [ ] The opening the owner typed is the balance at the start of its day: bookings on that day count for such an account.
- [ ] "Startsaldo …" opens with the saved value and day, and Enter saves.
- [ ] Tests in `hand::tests` and `accounts`.

## Evidence

Open.
