# #06 Text and pages of a PDF in the core

**Goal:** The core takes the text of every page with positions and renders pages as images, through PDFium, on Windows and macOS.
**Requirements**: FA-10 · **Depends on**: #05

## Done when

- [x] Which PDFium binaries `pdfium-render` expects, where they come from and their licence is checked at the primary source and stands in `decision-pdf.md` with the date (done with #04).
- [x] The text of each page is stored with the box of each line in `pages`. A test on a generated invoice finds every printed amount with its line.
- [x] A page renders as an image for the preview, cached, and the first page shows in the list of #04.
- [x] A scan without a text layer is marked as such, for the reading by image of stage 2.
- [x] The installer of #08 carries the library, checked by starting the installed app on Windows and on the Mac. Windows: the installed 0.1.0 read an invoice with its own PDFium on 2026-11-25. The Mac is open. The Mac: on 2026-12-01 the app copied out of the dmg bound its own PDFium and read 48 of 48 PDFs of the corpus, once it carried the entitlement of #82 (`--probe-pdf`, which `scripts/release.mjs` now runs before every release).

## Out of scope

- Character recognition of scans, decided in stage 2
