# #114 Einstellungen polished

**Goal:** Every page of Einstellungen stands on one grid, with its sections under a name, its rows with their name at the left and their control on one edge, its full text on hover where it is cut, and an empty, loading and failing state that says what to do, at every size from 1000 × 650 to 2560 × 1440 and in light and dark.
**Requirements**: FA-50 · **Depends on**: #49

Asked by the owner on 2026-12-01: "Die Einstellungen könnten auch nochmal eine Politur vertragen." #107 was the model: what it did for Konten is done here for Einstellungen. All ten pages were gone through in the stand-in of the core (`?mock&view=settings&page=<page>` for Ordner, Postfächer, Namen, Kategorien, Partner, Modell, Archiv, Hintergrund, Darstellung, Über, each with `mock=empty|error|slow`, the dialogs "Ordner hinzufügen …", "Papierkorb leeren …" and the choice of a partner by hand) in light and dark at 1000 × 650, 1280 × 832, 1710 × 1112 and 2560 × 1440, and at 1000 × 650 in the size Groß. The pages, their order, what each holds and every command stay as #49, #66, #67, #71 and #78 built them; no setting the core reads was renamed.

## Done when

- [x] The name of a section, the name of a row and the text of a panel start at one edge, 16 px into the panel, on every page; every control of a row (switch, segments, choice, field) starts at one second edge.
- [x] The space between two sections is the same on every page (24 px), between a name and its panel 8 px.
- [x] A text that is cut shows in full on hover.
- [x] Loading shows gray rows or bars, a failure says so with "Erneut versuchen" where the content would stand, an empty list says what to do (rules 14 to 16 of `knowledge/decision-views.md`), on every page that reads something.
- [x] Nothing runs out sideways at 1000 × 650, also in the size Groß.
- [ ] `npm run check:views` passes on the merged stack: run by the coordinating session.
- [ ] Seen by the owner on the Mac.

## Evidence

Built, 2026-12-01. Every change with its reason:

The frame (`src/settings/Page.tsx`, `src/settings/Settings.tsx`)

1. One grid for every page: `Section` (a name on the edge of the text in the panel, the actions of the part at its right), `Row` (the name in a column of 11 rem, the value or control on the second edge, a short line under the control that says what it does) and `Panel`. Before, the heads "Papierkorb", "Sicherungen", "Tasten" and "Lizenzen" stood 16 px left of the text of their panels, and Ordner, Postfächer, Namen and Kategorien each drew their own boxes with their own paddings.
2. The column of the names grew from 9 to 11 rem: "Mit dem Computer starten" and "Beim Schließen weiterlaufen" broke into two lines. Where the page is narrower than 28 rem (the size Groß at 1000 × 650) the name stands above its value, by a container query, instead of squeezing it.
3. A name and the first line of its value share the height of a control, so a name stands level with its switch, field or choice and not with the middle of the control and its line below.
4. The space between sections is 24 px on every page (16 px before, and 12 or 6 px inside the drawn boxes).
5. `Pending`, `LoadingPanel`, `LoadFailure` and `EmptyPanel` carry rules 14 to 16 on every page: a value that loads is a gray bar after 200 ms where "…" stood, a list that loads gray rows, a failure its sentence with "Erneut versuchen" in place of the content, an empty list `EmptyState` with what to do.
6. The list of pages: the chosen page keeps its tint, weight and icon, the mark of a problem names itself on hover ("Hier stimmt etwas nicht"), a long label is cut instead of pushing the mark out, and the list scrolls by itself when the window is low. The space at the foot scrolls with the page, so a long page ends 24 px above the edge of the window instead of being cut there.

Ordner (`src/documents/Folders.tsx`, `src/documents/describe.ts`)

7. Under the name "Beobachtete Ordner" each folder is one row: its path cut with the full path on hover, then its state and its counts on one line that breaks between the two, never inside "12 übernommen"; before, path, state and counts took three lines.
8. "Downloads beobachten" is a switch in a row like every other on-and-off setting, where it was a button "Einschalten" or "Ausschalten" in a box of its own. The line under it says what it takes, or what it gave once on, without the "Aus." and "Ein:" the switch now shows.
9. A failing list says so with "Erneut versuchen" in its place, an empty one says "Kein Ordner beobachtet" with "Ordner hinzufügen …", a list that loads shows gray rows; before, a failure stood as red text under an empty box.
10. "Entfernen" asks first, so it ends on " …" (rule 20). "Ausgelassene" reads "Ausgelassene ausblenden" while they are shown, and the files left out stand under a hairline with their names in full on hover.
11. The question of a large folder had an empty body; it now says that only the files it can read come in and the others stay where they are.

Postfächer (`src/documents/Mailboxes.tsx`)

12. The mailboxes stand under "Postfächer", the form under "Gmail hinzufügen", each field in a row with its name on the grid; before, the form was a box of its own with labels above full-width fields. The hint of the app password lost its colon (owner's style) and the button says under it that the reading is read only and where the password goes.
13. No mailbox: "Noch kein Postfach" says what one brings; a failing list says so with "Erneut versuchen"; a list that loads shows a gray row. Before, a failure showed only under the form, and the page looked as if there were none.
14. A refusal stands where it happened, at the list or at the form, no longer always at the foot. "Entfernen" ends on " …".

Namen (`src/documents/Names.tsx`)

15. A failure of the templates was dropped and left an empty page; it now says so with "Erneut versuchen". While they load, gray rows stand.
16. Each template is a row with the kind as its name, the default as the placeholder of its field and "Leer gilt „…“" under it; the placeholders stand as rows of their own under "Platzhalter" instead of one line joined by "·".

Kategorien (`src/money/Categories.tsx`)

17. Spending and income stand under "Ausgaben · 26" and "Einnahmen · 2". Before, every field carried the label "Ausgabe" or "Einnahme" above it, 28 times.
18. "Neue Kategorie" stands at the top, so it is in sight without scrolling past the 28 categories; "Hinzufügen" waits for a name.
19. A refusal stands under the row it concerns or under "Neue Kategorie", in the red of `Failure` (it was a plain red line at the foot). The list shows its failure with "Erneut versuchen", gray rows while it loads and "Noch keine Kategorien" when empty.

Partner (`src/settings/Parties.tsx`)

20. At 1000 × 650 the detail of a partner had 130 px: its spellings were cut to nothing and "Abtrennen" ran out of the panel. The list and the detail now share the page by 2 to 3 with 200 and 280 px at least, and stand one above the other below 480 px of the page.
21. The search, the count and the names of the rows start at one edge, 16 px into the panel, with the tint of the chosen row around them.
22. An empty list says "Noch keine Partner" and where they come from, a search that finds nothing "Kein Partner passt" with "Suche leeren", the count says "2 von 3 Partnern" while a search is set. A failure of the list says so with "Erneut versuchen" in the list (it stood above the detail), and a failure of the spellings too.
23. "Kein Partner gewählt", a gray line at the top of an empty column, is an `EmptyState` on a panel that says what choosing one shows.
24. A spelling shows its counts under it, so its name keeps its room; "Abtrennen" of the only spelling says on hover why it waits. Who chose the category stands under its field ("Gewählt vom Modell").

Modell, Archiv, Hintergrund, Darstellung, Über (`src/settings/Settings.tsx`)

25. Modell: the choice of the model lost the label "Modell" above it that repeated the name of its row, and the switch "Ohne Modell lesen" the label beside it that repeated it too. The rows stand under "Lokales Modell" and "Lesen", and each setting says what it does under it ("So viele Dokumente liest das Archiv zugleich, ab dem nächsten Start. Standard 2.").
26. Modell: a status that could not be read says so with "Erneut versuchen" in place of the rows, a change the core refused stands under the rows where it was made. The command of a step is cut with its full text on hover.
27. Archiv: the counts stand in tabular digits under "Ort und Inhalt", a failure of the archive or of the trash says so with "Erneut versuchen" in its place, and "Sicherungen" says "Noch keine. Das Archiv sichert sich von selbst, einmal am Tag." where it was missing. The question before emptying the trash asks ("Papierkorb leeren?", rule 18).
28. Hintergrund: the paragraph under the panel is split into the line of the switch it belongs to, and the switches lost the labels beside them that repeated the names of their rows. A failure says so with "Erneut versuchen".
29. Darstellung: "Größe" says that ⌘ or Strg with +, − or 0 does the same.
30. Über: the keys stand as keys (`Kbd`), and what a key does and where are cut with their full text on hover; at 1000 × 650 "Dokumente, Umsätze, Partner" ran into the text beside it.

Shared and the stand-in

31. `Switch`, `ChooseField`, `SelectField` and `TextField` (`src/ui/`) take `hideLabel`, which keeps the label for a screen reader only. Without it nothing changes, so the other views look as before.
32. Under `view=settings` the stand-in answers what the pages read empty, failing and after 1.5 s for `mock=empty|error|slow`, and shows a second folder with a long path and a problem and a mailbox (`src/dev/mock.ts`). Before, `mock=empty|error|slow` changed nothing in Einstellungen, and Postfächer was never seen with a mailbox. The other views keep their answers.

Seen in Chromium with the stand-in, light and dark, at the sizes above.

`node scripts/check.mjs` 675 files, 0 errors, 292 window tests, 343 core tests and 3 more. `npm run check:views -- --still` 0 findings. The full `npm run check:views` was not run in this change: the coordinating session runs it once on the merged stack. UNVERIFIED until then: the other views unchanged by `hideLabel`, and the ten pages of Einstellungen under its rules at every size.

## Out of scope

- The order and the names of the pages, and what each holds: #49.
- Restoring a snapshot or moving the archive: stage 6.
- Asking before a category is removed: it is removed at once, as before.
- The dialogs' own look (`src/ui/Dialog.tsx`).
