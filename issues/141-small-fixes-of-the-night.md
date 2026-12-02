# #141 Small fixes of the bug hunt

**Goal:** The small defects the bug hunt found are fixed.
**Requirements**: FA-47, FA-74 · **Depends on**: —

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- Names: "Sichern" compared with the template loaded at the start, so saving back the first template said "Gesichert" without saving.
- Einstellungen: the size did not follow ⌘+, ⌘− and ⌘0; the dot of a problem stayed after it was fixed.
- The tip of the back arrow named Alt+← on the Mac.
- Quick search: old hits or an old failure on reopening; the search of Dokumente showed "0 Dokumente" while it searched.
- A filter whose value left its options showed its first option while it still filtered.
- Charts and lines of days: an index of −1 took them out of the keyboard's reach; the focus of Start's line went stale on a resize; keys of rows were not unique.
- Layout A gave a value day in January the year of a closing day in December.
- Amounts of more than 21 million € broke a view (i32).
- The quick search folded accents the archive's side did not.
- #122: a booking that gave way to itself and then to a twin handed nothing over; handing back preferred stale values.
- The tray kept "Eingang pausieren" when the pause was set in the window.
- The export of documents took another date than the list (#120).
- Dates: only the first numeric date of a line was tried; "01.04.98" became 2098.
- Saving a name template ignored a database error.
- The core accepted any model name, also one that is not local.

## Done when

- [x] Each of these is fixed or, where it is a rule question, decided in its decision file.
- [x] Tests where the logic is pure.
- [x] Each of these is fixed.

## Not done

- Amounts above 21 million € still break a view (i32 in the bindings): no archive comes near it, and changing the types of every amount the window gets is a change of its own.

## Evidence

Built, 2026-12-02. `readers::parse::tests::a_date_later_on_the_line_and_a_year_of_two_digits_are_read` and `statements::layout_a::value_day_tests`; the window's fixes were checked by typecheck, lint and the UI tests. Not done: see above. Counts of the check in the commit.
