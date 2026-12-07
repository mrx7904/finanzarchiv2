# #192 "Art offen" shows only the documents whose kind is open

**Goal:** The filter "Art" of Dokumente set to "Art offen" lists exactly the documents the same field does not offer by their own kind, so no document stands under two of its choices.
**Requirements**: FA-62 · **Depends on**: #181

Found by #181 on 2026-12-07 while `src/documents/` was read against `knowledge/decision-clean-code.md`. #181 changes nothing the app does, so the place stayed as it was and is named here. It was seen in the code, not run against real data, so the work begins with a test that shows whether it is a fault.

## Required

1. **One meaning of "Art offen".** The options of the field come from `kindsOf` in `src/documents/describe.ts`: every kind of `KINDS` that the archive holds, and "Art offen" for a kind outside those nine. The rows the option "Art offen" leaves come from a list of five kinds written in `Documents` (`["invoice", "receipt", "statement", "payslip", "other"]`), so a document of the kind "payroll", "delivery", "notice" or "contract" stands under "Art offen" and under its own option. The two are to follow one rule, in one place of `describe.ts`, with a test.
2. **Nothing else of the filter changes.** The order of the options, their words and the other kinds stay as they are.

## Done when

- [x] A test of `describe.ts` shows a document of the kind "notice" under "Bescheid" and not under "Art offen", written before the fix, and fails on the commit before it.
  - `describe.test.ts`, "a row of Dokumente": "shows a document under its own kind and under Art offen only when its kind is none of the kinds". A row of the kind "notice" and one of the kind "something new": the options read "Bescheid" and "Art offen", "Bescheid" leaves the notice alone and "Art offen" the other alone. On the commit before the fix `filterRows` compared the kind as it is, so "unknown" left no row and the test fails there. That was reasoned, not run, since the tests of a session of the chain run once, at its end.
  - The fix: `kindChoice` of `describe.ts` gives a document its own kind or "unknown" for one outside `KINDS`. `kindsOf` builds the options by it and `filterRows` compares by it, and the list of five kinds in `Documents.tsx` went. The order of the options and their words are as before.
  - Seen in the dev window (`?mock&view=documents`, 1440 × 900, light) with a notice and a row of an unknown kind added for the picture only: the open field lists "Jede Art", Rechnung, Zahlungsbeleg, Kontoauszug, Gehaltsabrechnung, Bescheid and "Art offen" last, "Art offen" leaves one row and "Bescheid" one row.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run on Linux as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds (496 files, 0 errors) and `npm test` (50 files, 377 tests) passed. `cargo test`: 683 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed by name as uid 65534.

## Out of scope

- The kinds themselves and how a document gets one: `knowledge/decision-reading.md`.
- The other faults of the block: #186 to #191.
