# #119 The sidebar and the values fold by a hill on their edge

**Goal:** The button that folds the sidebar no longer stands at its top, and the button "Angaben" no longer stands in the top bar of "Dokumente". A hill on the edge of the column shows while the pointer is over it and folds or unfolds it.
**Requirements**: FA-53 · **Depends on**: #53

Asked by the owner on 2026-12-01: "den pfeil zum einklappen der Seitenleiste umlegen auf so ein on hover auftauchenden an der rechten Seite der Seitenleiste", then "den gleichen button auch bei angaben, statt den button "angaben" für die rechte leiste".

## Done when

- [x] The top of the sidebar holds no button, it stays the region by which the window is dragged.
- [x] A hill grows out of the sidebar's edge line into the view, in the middle of its height, filled like the sidebar and with a chevron in it. The owner on 2026-12-01: "bitte den button wie so ein hügel aufbauen, kein kreis". It is out of sight until the pointer is over the sidebar, and shows when the keyboard reaches it.
- [x] It points left while the sidebar is open and right on the rail, names the action and Strg+B (⌘B on the Mac) in its tip.
- [x] Strg+B and the menu entry fold the sidebar as before.
- [x] In "Dokumente" the same hill grows out of the left edge of the values and folds them away, and out of the right edge of the page to bring them back, in the middle of the panel's height. The button "Angaben" in the top bar is gone. From the step M on the values always stand and no hill shows, as the button did nothing there.
- [x] One piece for both, `src/ui/EdgeHill.tsx`.

## Evidence

Built, 2026-12-01. Seen in the dev build with `?mock`: the sidebar open and as a rail; the values beside the page at 1500 px and below it at 1100 px, hidden and shown again, the hill in the middle of its panel within half a pixel. Counts of the check in the commit.

## Out of scope

- Dragging the edge to fold the sidebar.
