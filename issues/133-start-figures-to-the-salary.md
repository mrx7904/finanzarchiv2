# #133 Start reckons to the salary from what is known

**Goal:** "Geht raus bis zum Gehalt" and "Tiefster Stand bis dahin" reach the next salary and start where the statements end, and Start follows new statements.
**Requirements**: FA-43, FA-89 · **Depends on**: #89

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The expected days ran only as far as the line of days reached, so both figures stopped days before the salary.
- The expected balance started at the last known balance but expected payments only from tomorrow, so payments due since the last statement were missing; without any opening it started at 0.
- The line of days and "Kontostand heute" did not refresh on a new statement.

## Done when

- [ ] Both figures are reckoned by the core up to the next salary, whatever the width.
- [ ] Payments are expected from the day after the last known day; without an opening there is no expected balance.
- [ ] Start reloads its days on an intake event.
- [ ] Tests in `days`.

## Evidence

Open.
