# #56 Through the pages of a document by the wheel

**Goal:** The owner reads a document of several pages by turning the wheel, as in every PDF reader.
**Requirements**: FA-56 · **Depends on**: #55

Asked by the owner on 2026-11-27 ("Kann man PDF Seiten mit Mausrad scrollen? Das noch dazu bitte"). As of 0.7.0 the wheel moves inside one zoomed page only. At "Ganze Seite" it does nothing, and no wheel leads from one page to the next: pages turn by the buttons and, in "Groß lesen", by the keys (`src/documents/PageView.tsx`).

## Done when

- [x] In "Groß lesen" the pages of a document stand under each other in one column that scrolls by the wheel, the touchpad and the scroll bar. The count "n von m" and the marked small image at the left follow the page that fills most of the view.
- [x] A click on a small image, the buttons back and forward, and the arrow and page keys scroll to that page.
- [x] The page column of Dokumente and of a question in "Prüfen" scrolls the same way through the pages. At "Ganze Seite" one turn of the wheel leads to the next or the previous page.
- [x] Strg with the wheel (⌘ on the Mac) zooms in all three places and keeps the point under the pointer where it is. Without Strg the wheel never zooms.
- [x] A zoomed page is moved by dragging it with the mouse button held, in every direction, with the hand as the pointer (added on the owner's yes of 2026-11-27 to the feel of a canvas for reading). A drag never selects or drags the image out of the window, and a click without a move still does what a click does.
- [x] Only the pages in view and one before and after are asked from the core. Measured on a document of at least 30 pages of the generated corpus: the calls of `page_image` after opening are at most 4, and scrolling to the last page asks no page twice at one width.
- [x] Tests cover which page counts as the current one while scrolling, the wheel at the first and the last page, and a drag that ends at the edges of the page.
- [ ] Seen by the owner on the largest document of the archive.

## Evidence

Seen on 2026-11-27 in the browser with the stand-in of the core at 1600 × 900, on an invented document of 32 pages:

- Opened in Dokumente and zoomed to 100 %: 3 pages of it asked (4 when counted from "Ganze Seite"), scrolling to the last page asked no page twice at one width, the count followed from "1 von 32" to "32 von 32". `npm run check:views` holds this as the probe "scrolling".
- At "Ganze Seite" one notch of the wheel turned one page and was prevented from scrolling, two notches 50 ms apart turned one page, back went back.
- Strg with the wheel zoomed from "Ganze Seite" to 100 % in three notches and was prevented from zooming the window. From 100 % to 125 % the point under the pointer stayed on page 3 at 0.555 of the width and moved from 0.827 to 0.836 of the height, because the room between the pages does not grow with the zoom.
- A drag of 50 and 100 px moved the view by 50 and 100 px with the hand as the pointer, and a click after a drag still opened "Groß lesen". The first version swallowed that click when no click followed the release, found here and fixed.
- In "Groß lesen" the count and the marked small image followed the scrolling ("17 von 32" in the middle), a click on the small image of page 30 and the arrow key led there, the small image stayed in view, Esc closed.

Deviation: measured on a document of the stand-in, not of the generated corpus, which needs the Tauri window. The drag was driven by pointer events of the page, not by a real mouse. UNVERIFIED in the Tauri window and on a touchpad.

## Out of scope

- Searching inside a document and selecting its text: a requirement of its own when the owner asks for it, as in #54.
- Two pages side by side.
- A free canvas as a form of the app: rejected on 2026-11-27, the archive orders by itself and the three forms of `knowledge/decision-views.md` stay. What belongs to a document as a picture: #73.
