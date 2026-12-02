# #128 Tax amounts are read as German amounts and counted once

**Goal:** Amounts typed in Steuern mean what they say, "Zuordnung ändern …" keeps what it does not change, and no payment counts twice.
**Requirements**: FA-44, FA-92 · **Depends on**: #41, #92

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The tax profile parsed its fields on every key, so "12,50" became 1.250 € and "18,5" km became 185.
- "Erstattet" and "Lohnanteil" of "Für die Steuer …" read "1.234,56" as 0 and "1.200" as 1,20 €.
- "Zuordnung ändern …" opened with defaults or the last entry's values and saving overwrote the share and the refund.
- An invoice and the booking that pays it, both assigned before they were linked, counted twice; an assignment on a booking that no longer counts was counted.
- The group "Sonderausgaben" summed the Erstausbildung uncapped while its own line was capped.

## Done when

- [ ] Every amount and number field of Steuern keeps the text as typed and reads it once, with the German reader `typedCents`; a text that is no amount is refused with a reason.
- [ ] "Zuordnung ändern …" opens with the entry's category, share, refund and labour.
- [ ] `taxes::entries` skips a booking whose linked document is assigned, and a booking that no longer counts.
- [ ] The group sums the capped Erstausbildung.
- [ ] Tests.

## Evidence

Open.
