# #130 The dialogs of bookings by hand keep what is typed

**Goal:** Changing or removing a booking by hand behaves as promised: "Rückgängig" stays in reach, typing is never undone by a reload, and the category fits the direction.
**Requirements**: FA-68 · **Depends on**: #68

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- After "Löschen" of a booking by hand the list reloaded without it, the detail unmounted and its "Rückgängig" went with it.
- "Buchung ändern" put back the first values whenever the list re-rendered, such as on every intake event.
- Switching between Ausgabe and Einnahme kept a hidden category of the other direction, and it was saved.
- The dialogs proposed the UTC day, yesterday just after midnight.

## Done when

- [x] After a removal the panel shows "Buchung gelöscht" with "Rückgängig" until the owner chooses another booking.
- [x] The dialog takes its values only when it opens.
- [x] A category of the other direction is cleared on the switch.
- [x] The proposed day is the local day.

## Evidence

Built, 2026-12-02. `localDay` in `src/ui/day.test.ts`; the dialogs and the kept "Rückgängig" were checked by typecheck and lint, not in the window. Counts of the check in the commit.
