# #73 What belongs together, as one picture

**Goal:** At a document or a booking the owner sees in one picture everything the archive joined to it, and reaches each part with a click.
**Requirements**: FA-73 · **Depends on**: #58, #66

Asked by the owner on 2026-11-27 (a canvas "wie in Figma", answered with a yes to this picture and to dragging the page in #56). As of 0.7.0 the joins of the archive show one step at a time: a document names the booking that paid it, the booking names its statement and its party, a receipt names its invoice, an order its invoice. Nobody sees the chain, and a wrong join is found only by walking it.

The picture is drawn by the app from the links, it is not a board the owner arranges: nothing is placed, moved or saved by hand. It is a part of the detail, so the three forms of a view stay (`knowledge/decision-views.md`).

## Done when

- [x] To decide first and record in `knowledge/decision-views.md`: where the picture stands (a section "Zusammenhang" in the detail of a document and of a booking, opened on demand) and how it is laid out. The owner picks from two variants at real size with invented data, as in #37.
- [x] The core returns the joined things of a document or a booking in one command: the document, its paired receipt or invoice, its order, the bookings that paid it, their statement, account and party, the other half of a move, and the tax assignment, each with the rule that joined it. Nothing is derived in the window.
- [x] The picture shows each thing as a small card of the design system with its kind, name, day and amount, and a line to what it is joined to. A line shows "Warum?" with the rule, and "Rückgängig" where the join can be undone.
- [x] A click on a card opens that thing in its view, with the arrow back (#58).
- [x] The picture is fixed in size and never scrolls sideways: more than 12 things fold into "und n weitere" per kind, which opens the list.
- [x] A thing that stands alone shows no picture, only "Nichts verknüpft".
- [x] Every card and line is reached by the keyboard and read by a screen reader as a list of the joins.
- [x] No new package without its row in `knowledge/decision-ui-libraries.md`. To verify there: whether the lines need more than SVG of the design system.
- [x] Tests in the core with invented data: an invoice with receipt, order and booking, a move between two accounts, a thing alone. `npm run check:views` opens the picture in light and dark with 0 findings.
- [ ] Seen by the owner on a real invoice paid through PayPal.

## Evidence

In part, 2026-11-30. Built: the core (`src-tauri/src/joined.rs`, the command `joined_of`): from a document or a booking it follows links, receipts and moves to at most 60 things, and ends a path at a statement, an account, a party, an order and a tax assignment, each line with its rule ("Warum?" from the one table `joined::why`, which "Umsätze" now uses too) and `undoLink` or `undoMove` where the join can be undone; a pairing of a receipt has no "Rückgängig" in the archive. `joined::tests`: an invoice with receipt, order, booking, statement, account, party and tax, the other booking of the same statement left out, the link's "Rückgängig", every line between two cards and none twice, the same from the booking; a move with its two halves and two accounts; a thing alone. The window: `src/joined/layout.ts` (the chain, the columns, the fold after 12 of a kind, the lines in words) with its tests, and both variants as `src/joined/Picture.tsx`, seen in the browser at 1440 × 900 in the showcase. The lines need no more than SVG.

B Spalten was picked on 2026-11-30, with what to set right in it (`decision-views.md`, "What belongs together"). Open: the section in the detail of Dokumente and Umsätze, the jump with the arrow back, `npm run check:views` with the picture, "Seen by the owner".

Built, 2026-12-01: the section "Zusammenhang" (`src/joined/Together.tsx`) stands in the detail of a document in Dokumente and of a booking in "Umsätze". It says "Nichts verknüpft" or how many things are joined, and "Zeigen" opens the picture B in a wide dialog of a fixed width, since three columns do not fit the detail columns of 280 to 520 px. B is set right as recorded (names on two lines with the full name as title, lines and joins following the focus, the joins as rows of two names with "Warum?" and "Rückgängig"). "Rückgängig" undoes the link or the move and draws the picture anew. A click on a card opens the document, the booking, the account with its bookings or the party as the filter of "Umsätze", with the arrow back. Variant A left the code. `src/joined/picture.test.tsx` (3 tests) and `layout.test.ts` (4). `npm run check:views` opens the picture of an invented invoice in light and dark and fails unless it shows its 7 cards without running out of its dialog. Seen in Chromium at 1470 × 956 in dark: the picture, the focus moving the lines, the jump to the booking. Open: "Seen by the owner" on a real invoice paid through PayPal.

## Out of scope

- A free canvas the owner arranges, and a picture of the whole archive.
- A flow of money by category in "Auswertungen": a requirement of its own when the owner asks for it.
