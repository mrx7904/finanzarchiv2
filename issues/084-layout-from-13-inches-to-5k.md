# #84 The layout holds from 13 inches to a wide 5K screen

**Goal:** Every view keeps the arrangement it has and uses the room it gets well, from the screen of a MacBook Air 13 to a wide 5K screen: nothing cramped, nothing lost in empty room, nothing stretched beyond what the eye reads.
**Requirements**: FA-84 · **Depends on**: #44, #45, #53, #74

Asked by the owner on 2026-11-28 ("keine neu gedachte Anordnung, sondern eine Optimierung der bestehenden", "intuitiv sowie visually pleasing", and "benutze vielleicht den Designer für das Layout"). The arrangement of `knowledge/decision-views.md` stays: the sidebar, the three forms of a view, the place of every action.

Seen on the same day in Chromium with the stand-in of the core, dark. At 1470 × 956 (a MacBook Air 13 as it comes) Dokumente and "Umsätze" read well. At 5120 × 1440 they do not: "Auswertungen" and "Start" are a column of about 1,100 px in the middle with about 2,000 px of nothing at each side, a row of "Umsätze" is about 4,500 px long with the day at its left end and the amount at its right, and the page of a document stands alone in a column of about 3,200 px while the list beside it keeps 330 px. `npm run check:views` opens no window wider than 2,560 px and judges no proportion (`scripts/check-views.mjs`, `SIZES`), and rule 4 says "Nothing is centered but an empty state" while the overviews are centered.

## Done when

- [ ] Done with the skills `frontend-design` and `ui-libraries` (the designer the owner named): first a look at every view and sub page at the sizes below, with a list of what is cramped, empty, stretched or out of line, as pictures in light and dark. The list stands in this file before anything is changed.
- [ ] The sizes are fixed and recorded in `knowledge/decision-views.md`, in the pixels a view really has: 1280 × 832, 1470 × 956 and 1710 × 1112 (MacBook Air 13 with larger text, as it comes and with more room), 1920 × 1080, 2560 × 1440, 3440 × 1440 and 5120 × 1440, each also with the sizes Klein and Groß of #53. To verify: the sizes of the screens of the current MacBook Air 13 at apple.com on the day of the work.
- [ ] To decide first, with two variants at real size at 1470 × 956 and 5120 × 1440 from which the owner picks: what a view does with room it does not need. The rules to settle are the greatest width of a row of a list or table, where an overview stands when the window is wider than it (at the left as rule 4 says, or centered, and rule 4 then says so), whether a wide window shows more beside each other (the detail beside the list in "Umsätze", two documents or page and values in Dokumente, more sections of "Auswertungen" in a row), and how wide the sidebar and the columns start per width.
- [ ] No row of a list or table is longer than the width decided, so the day, the name and the amount of a booking are read in one look at every size.
- [ ] At 5120 × 1440 no view leaves more than a third of its width empty beside its content, an empty state excepted, and at 1280 × 832 no text is cut that has room in its detail, no control is covered and nothing scrolls sideways.
- [ ] The widths the columns start with follow the window: a width the owner dragged (#53) still counts and is held between the least and the greatest width of its column at the new size.
- [ ] Spacing, type sizes and the heights of rows come from the tokens only (`src/ui/tokens.css`). A new token or a changed one gets its row in `knowledge/decision-ui-libraries.md`, and the showcase shows it.
- [ ] Moving the window between a screen of 1470 px and one of 5120 px, and dragging its edge through every fold, moves nothing by a jump of more than one column and loses neither the chosen row nor the place scrolled to.
- [ ] `npm run check:views` opens every view at the sizes above and fails on the new rules: a row longer than the greatest width, more than a third empty at the widest size, a column below its least width. Each rule has its probe that proves it can fail.
- [ ] Seen by the owner on the MacBook Air and on the wide screen, in light and dark.

## Out of scope

- A new arrangement, new views or actions in new places: `knowledge/decision-views.md` stays.
- The opened list of a choosing field: #74.
- Scrolling through the pages of a document: #56.
- A window narrower than 960 px, and touch.
