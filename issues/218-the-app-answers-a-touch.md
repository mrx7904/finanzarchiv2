# #218 The app answers every touch

**Goal:** Using the app feels good: an answered question gets its stamp, a figure rolls to its new value, a chart moves from one state to the next, and a choice glides. Nothing of it costs time or color.
**Requirements**: FA-113 · **Depends on**: #84, #89, #106

Asked by the owner on 2026-12-22: "upgrade die App Finanzarchiv. Mach die mal so richtig cool und satisfying." The open issues of the chat (#216, #217) stay apart, the owner builds them on the Windows PC.

## What stood before

The look Graphit was calm and complete, but an action ended where it began: an answered question was replaced by the next without a sign, the last one by "Nichts zu prüfen", a chart jumped to another year, and the line on Start could be read only at its marks.

## Required

1. **Prüfen:** the answered page gets a stamp with its day and leaves the stack, the marks at the top show how far the owner is, and after the last question a page says what was done. Enter is "Ja", N is "Nein", and both keys stand at their buttons.
2. **Figures** that change roll digit by digit. They stay text: a screen reader, a copy and the find read the figure as it is.
3. **Charts** rise and are drawn when they come, and move to their new values when the period changes.
4. **A choice glides** in the sidebar, the lists, the segments and the quick search.
5. **Start:** moving along the line of time shows the day and its balance, at S in a headline above the line.
6. **Strg or ⌘ with 1 to 7** opens the views of the sidebar.
7. **Two sounds in Prüfen,** off until the owner turns them on in Einstellungen › Darstellung.
8. **Hell and Dunkel** change as a circle that opens from the chosen tile.
9. No new color and no new package. Under reduced motion everything stands at once, and no animation holds the next answer back.

## Done when

- [x] Tests of the keys, the line of the finish page, the day on the stamp, the text of a rolling figure and the sounds that are off.
- [x] A run through Prüfen by keys alone in the running dev app, light and dark, up to the finish page.
- [x] `npm run check:views` without a finding.
- [x] The check passes: `node scripts/check.mjs`.
- [ ] The owner looks at it in the installed app on the Mac and on the Windows PC.

## Out of scope

- The chat and its pieces: #216, #217.
