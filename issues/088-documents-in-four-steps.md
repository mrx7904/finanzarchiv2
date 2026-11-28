# #88 Dokumente in four steps

**Goal:** Dokumente shows list, page and values on the MacBook Air and, with more room, what the document belongs to, why it was filed, what else its sender sent and the text of the page, so a larger screen answers more questions without a click.
**Requirements**: FA-88 · **Depends on**: #84, #56, #61, #62, #63, #73

The drafts are `Dok13`, `Dok1440`, `Dok4K` and `Dok5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). As of 0.7.0 Dokumente is a list of 330 px, the page and the values, at every width (`src/documents/Documents.tsx`). At 5120 × 1440 the page stands alone in about 3,200 px (#84). The steps and the pieces come from #84. Much of what the larger steps show is built by other issues, which is why this one depends on them and comes last of the three.

## What each step shows

| Step | Draft | New in this step |
|---|---|---|
| S | `Dok13` | A compact list: name, day and amount, the state as a dot. One page with the place of the chosen value marked. The values. The booking that paid as one card. One row each for the checks ("Warum?") and for the sender's other documents. |
| M | `Dok1440` | The list as a table with kind, date, amount and state. Each value names its reader. "Gehört zusammen" with the booking and the recurring payment. "Warum abgelegt?" with each check in a sentence. "Vom selben Absender": the amounts of the last twelve months as bars. |
| L | `Dok4K` | A strip above the list: documents that came in per month by kind, the month of the chosen document marked. The table gains sender and "Bezahlt". The page at the whole width with its pages as small images beside it. Each value names its page. The whole chain from the mail to the recurring payment, each join with its reason. Each check with its numbers. The sender over all its documents, its last ten invoices as a table, and the text of the page with the lines that carry a value marked. |
| XL | `Dok5K` | Both pages side by side at the whole height. Values and chain, checks and text, and the sender each as a column of their own. No strip of the months, since the height is that of 1440p. |

## Done when

- [ ] To verify first, and written into this file: which of the blocks above the core can already give as of the day of the work, by the issues #61 (values and their correction), #62 (the text and its hits), #63 (paid, open, overdue), #73 (what belongs together) and FA-15 (the reader and the place of a value). A block whose issue is not done is left out of its step and named here, never drawn with made-up content.
- [ ] The core gives what is new: the documents that came in per month by kind for the strip, and for a sender its documents with day, number, amount and the day they were paid. A test with invented documents proves the counts of the strip against the list, and the list of a sender against its documents.
- [ ] The marked place on the page is the place the archive stored for the value (FA-15), drawn by the piece of #57. Choosing a value in the list of values turns to its page and marks it. A value without a place shows no mark.
- [ ] A document of one page shows one page at XL and gives the room to the columns beside it. A document of more than two pages shows two side by side and scrolls through the rest as #56 decides.
- [ ] A kind without values or without a sender, such as a statement or an image, shows the blocks it has and no empty frame: a statement shows its account, its period and its balance against the bank in place of "Vom selben Absender".
- [ ] The table of the list sorts by the columns it shows (#62), and its columns follow the room: a column appears only when the name keeps at least 280 px. A test gives widths and expects the columns.
- [ ] Every block leads on: a card of the chain to its thing with the arrow back (#58), a row of the sender's invoices to that document, a bar of the sender's course to its document, a bar of the strip to the list filtered to that month, a line of the text to its place on the page.
- [ ] "Rückgängig" of a filing and "Warum?" stand where the draft puts them and do what they do in 0.7.0 (FA-21). No function of the detail of 0.7.0 is lost at any step: renaming, deleting, showing in the folder, the tax assignment, linking a booking.
- [ ] The pages are asked from the core at the width they are shown and each once per width (#55). Measured in the check of the views at XL with a document of two pages: at most two calls of `page_image` for the pages and one per small image.
- [ ] Measured on a copy of the owner's archive, counts and times only: choosing a document fills every block of its step within 200 ms.
- [ ] `npm run check:views` opens the view at the eight sizes of #84 in light and dark with 0 findings, with an invoice of two pages, a statement and a document that waits, and compares at the four reference sizes which blocks stand there with the table above.
- [ ] Seen by the owner on the real archive with an invoice that came by mail and was paid by a booking.

## Out of scope

- Correcting a value: #61. Finding by text: #62. Paid and open: #63. The picture of what belongs together and its two variants: #73, whose pick this issue uses.
- Scrolling through the pages and dragging a zoomed page: #56.
- Several documents side by side for comparing: after the owner has used the steps.
