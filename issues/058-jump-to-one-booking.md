# #58 A jump leads to the one booking

**Goal:** Wherever the window names a booking, a click opens that booking, chosen in "Umsätze" with its detail.
**Requirements**: FA-58 · **Depends on**: #48, #50

Found by reading the code on 2026-11-27. The navigation knows an account, a text and a filter of "Umsätze", but no booking (`src/navigation.ts`). So a source "Buchung" of the chat and an entry of "Steuern" open all bookings (`App.tsx`), the booking that paid a document opens its whole account (`Documents.tsx`), and a booking found in the quick search opens the bookings of its party. Sources of the chat and entries of "Steuern" read only "Dokument" or "Buchung".

## Done when

- [x] The place of "Umsätze" can hold one booking. A jump to it shows the list around that booking with the row chosen, scrolled into view and its detail open, also when the booking lies beyond the first loaded rows.
- [x] These lead to their booking: a source of the chat, an entry of "Steuern", the booking under a document in Dokumente, a booking in the quick search, a booking of a savings hint and of "Wiederkehrend".
- [x] The arrow back leads from the booking to where the jump began.
- [x] A source of the chat and an entry of "Steuern" show what they are: the name of the document, or the party and the day of the booking.
- [x] A booking that no longer exists shows "Die Buchung gibt es nicht mehr" in place of the detail.
- [x] Tests cover the jump in `navigation.test.ts` and the row found beyond the first page.

## Evidence

- The core: `BookingFilter.around` makes the page start 20 rows above the booking wherever it stands, `BookingPage` tells its `offset` and whether the booking is `missing`. `commands::money::tests`: of 300 bookings the 251st is found with the page starting at row 230, the newest at row 0, a booking that does not exist is told as missing. Sources of the chat and entries of "Steuern" carry a `label` (the name of the document, or "Partei · TT.MM.JJJJ"), a payment of "Wiederkehrend" its booking.
- The window: `bookingSpot` in `navigation.ts` (2 tests), the quick search leads a booking to `openBooking` (`frame.test.tsx`). "Neuere laden" above the rows loads what stands before a page that does not start at the top.
- Seen on 2026-11-29 in the browser with the stand-in (306 invented bookings): the source "Beispiel Bäckerei · 03.09.2025" of the chat opened "Umsätze" with that row chosen, in view, its detail open and "Neuere laden" above; the arrow back led to the chat. The booking under a document that the stand-in does not hold showed "Die Buchung gibt es nicht mehr". A bar of "Wiederkehrend" opened its booking. A savings hint and an entry of "Steuern" lead to a booking by the same call, not clicked, since the stand-in has no hint and no entry on a booking. UNVERIFIED in the Tauri window.

## Out of scope

- New filters of "Umsätze": #64.
