# #124 Every column at the right folds by the hill

**Goal:** Wherever a column at the right of a view can be folded away, it folds by the hill on its edge of #119, as the values of a document do.
**Requirements**: FA-53 · **Depends on**: #119

The owner on 2026-12-02: "Das einklappen der rechten Leiste erfolgt jetzt bei Dokumente über den Hügel-Button, bitte sorge dafür, dass das überall so ist."

## Done when

- [x] Umsätze: the detail of a booking folds away by a hill on its left edge and comes back by one on the right edge of the list. The button "Detail" in the top bar is gone. Its state is kept as before (`bookings.detail.shown`).
- [x] Wiederkehrend: the payment folds the same way (it could not fold before), its state kept as `recurring.detail.shown`.
- [x] Chat from the step L on: "Quellen" fold away by a hill on their edge and come back by one on the edge of the "Aufstellung" beside them. Before, "×" closed them with no way back but a new chat.
- [x] Each hill is out of sight until the pointer is over its panel, stands in the middle of the panel's height and is reached by the keyboard.

## Evidence

Built, 2026-12-02. Seen in the dev build with `?mock`: Umsätze at 1024 px, the hill on the detail's edge at x 645 to 660 (the detail starts at 660), folded the list reaches to 1000 and the hill stands at 1000; Wiederkehrend the same; the chat at 3600 × 2100 (step L), the hill at the left edge of "Quellen" and, folded, at the right edge of the "Aufstellung", each in the middle of the height within half a pixel.

## Out of scope

- The "Aufstellung" of the chat keeps its "×": it is opened by an answer and closed, not folded.
