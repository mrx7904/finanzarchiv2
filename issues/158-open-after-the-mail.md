# #158 What stays open after the work on the mail

**Goal:** What #152 to #157 left open or did not verify is written down in one place, so work can go on from another machine.
**Requirements**: FA-29, FA-35, FA-47 · **Depends on**: #152, #153, #154, #155, #156, #157

Written on 2026-12-02 at the owner's word, before the owner went on on the Windows PC. It names no document, amount or party.

## Not verified

- **A mail round cut by its time.** #152 keeps the place of a round after each batch of 50 and treats a round that ran out of its 20 minutes after it got on as no problem. Tested against the fake IMAP server only; every round against Gmail on 2026-12-02 ended within its time.
- **Windows.** #152 to #157 were built and checked on the Mac only. `node scripts/release.mjs` runs the check on Windows before it builds.
- **The Mac's installed app** is the build of #156; #157 is not installed there yet.

## To check

- **A page image of a mail.** "Prüfen" shows a mail kept as its text by its text since #152. Other views show a document by `PageImage`: the documents at a booking (`src/money/Bookings.tsx`, `src/money/BookingDetail.tsx`), the chat (`src/chat/Breakdown.tsx`) and Steuern (`src/taxes/Taxes.tsx`). A mail has no page, so such a view may show an empty frame and log "Ein Befehl des Fensters fand nichts". Seen as a possibility, not tried.

## Known gaps

- The search of Dokumente searches the stored text, not the text #155 mends (`readers::mend`), so a PDF split inside its words is not found by its words.
- A Spanish invoice whose firm stands only in its mail and web address keeps a poor sender (#157).
- The model often fills `iban` with what is no IBAN. It is a finding of a field that decides nothing (#152).
- Card payments whose merchant the bank names otherwise than the document, and orders whose number the bank writes in another form, are asked in "Prüfen" (#156).
- The version is still 0.7.0; no release was cut for #152 to #157.

## Tidying

- The local branches of the bug hunt of the night (`fix/122-…` to `fix/151-…`) are merged and still on the Mac.

## Done when

- [x] Each point above is done, cut into an issue of its own, or decided against.

## Outcome (2026-12-05)

Gone through with the owner point by point.

- **A page image of a mail: done.** It was so: Umsätze, the chat and Steuern asked the core for the page of a mail, showed "Keine Vorschau" and logged "Ein Befehl des Fensters fand nichts". `LinkedDocument` and `DocumentDetail` carry `fileType` now, and `PageOrMail` (`src/documents/MailText.tsx`) shows the text of a mail where there is room and its mark where there is not, and asks for no page while the type is not known yet.
- **The search over mended text: done.** `page_lines_mended` (migration 41) holds the lines mending changes, with an FTS5 index of its own, written by `documents::save_pages`, filled once for an archive of before when it opens, deleted with its document. `knowledge/decision-reading.md`, `knowledge/decision-archive-file.md`.
- **The Spanish invoice: done.** The firm of a document that names it only by its addresses (`name::firm_of_web`), on the owner's word to build it after the risk was named. Readers' version 19. On a copy of the owner's archive 3 of 246 invoices and receipts changed their sender, each to its firm. `knowledge/decision-names.md`.
- **The model's IBAN: decided against.** What the model gives as an IBAN is taken only when its check sum holds (`model::normalize`); anything else is a finding under `image:source`, which "Prüfen" does not count (`review.rs` counts `check:%` only). It decides nothing, so nothing is changed.
- **Card payments and order numbers written otherwise: decided against.** #167, #168 and #170 linked what can be told apart; a booking of the amount that names another payee stays a question on purpose (#170).
- **The version: done.** 0.9.0 was cut after #172; this work goes into 0.9.1.
- **The installed app on the Mac:** replaced by 0.9.1 after this issue (was 0.7.0).
- **Tidying: done.** The merged local branches on the Mac are deleted.
- **Open for the owner:** a mail round cut by its time against Gmail (every round so far ended within its time; the fake IMAP server proves the place is kept) and #152 to #158 on Windows (`node scripts/release.mjs` runs the check there before it builds).
