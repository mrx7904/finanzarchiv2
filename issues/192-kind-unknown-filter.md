# #192 "Art offen" shows only the documents whose kind is open

**Goal:** The filter "Art" of Dokumente set to "Art offen" lists exactly the documents the same field does not offer by their own kind, so no document stands under two of its choices.
**Requirements**: FA-62 · **Depends on**: #181

Found by #181 on 2026-12-07 while `src/documents/` was read against `knowledge/decision-clean-code.md`. #181 changes nothing the app does, so the place stayed as it was and is named here. It was seen in the code, not run against real data, so the work begins with a test that shows whether it is a fault.

## Required

1. **One meaning of "Art offen".** The options of the field come from `kindsOf` in `src/documents/describe.ts`: every kind of `KINDS` that the archive holds, and "Art offen" for a kind outside those nine. The rows the option "Art offen" leaves come from a list of five kinds written in `Documents` (`["invoice", "receipt", "statement", "payslip", "other"]`), so a document of the kind "payroll", "delivery", "notice" or "contract" stands under "Art offen" and under its own option. The two are to follow one rule, in one place of `describe.ts`, with a test.
2. **Nothing else of the filter changes.** The order of the options, their words and the other kinds stay as they are.

## Done when

- [ ] A test of `describe.ts` shows a document of the kind "notice" under "Bescheid" and not under "Art offen", written before the fix, and fails on the commit before it.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The kinds themselves and how a document gets one: `knowledge/decision-reading.md`.
- The other faults of the block: #186 to #191.
