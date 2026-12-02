# #140 Today is the local day everywhere

**Goal:** Every "today" and every day of a time stamp is the owner's local day, in the core and in the window.
**Requirements**: FA-05, FA-47 · **Depends on**: #01

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The core took today as the UTC date (`commands/recurring.rs`, hints, chat), so between midnight and 01:00 or 02:00 it was yesterday; on New Year's night the new year was taken as over.
- The window proposed the UTC day in its dialogs, grouped chats by the UTC day and dated documents without a date of their own by the UTC day of their import.

## Done when

- [x] One function for today in the core, `jiff::Zoned::now().date()`, used everywhere.
- [x] One function for today and for the local day of a time stamp in the window, used everywhere.
- [x] Tests.

## Evidence

Built, 2026-12-02. `localDay` (`src/ui/day.test.ts`), `dayOf` and `formatDay` of a document of the night (`src/documents/describe.test.ts`); the core's four places take `days::local_today()`. Counts of the check in the commit.
