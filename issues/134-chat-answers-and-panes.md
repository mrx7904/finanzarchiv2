# #134 The chat checks every amount and shows its own chat

**Goal:** The chat's check covers every way an amount is written, a chat held to a year asks in that year, its "Aufstellung" shows the bookings of the answer, and switching chats never mixes two.
**Requirements**: FA-45, FA-90 · **Depends on**: #44, #90

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The check of amounts missed "1.200 €", "1.234,56 EUR", "€ 1.234,56" and amounts without a sign of the currency.
- A chat held to a year asked lookups without a year in the running year and refused them as outside its range.
- The "Aufstellung" of a lookup "buchungen" took other bookings than the answer: another year, the whole query as one text, sums without moves.
- Switching chats while an answer was pending wrote the old chat's talk under the new one.
- The "Aufstellung" and "Quellen" of another or a deleted chat stayed open, and the window kept the rows of the previous one.

## Done when

- [x] Every amount-like number of an answer that no lookup returned is caught.
- [x] A missing year in a chat held to a year is that year.
- [x] The "Aufstellung" lists exactly the bookings the lookup returned.
- [x] An answer is written only into its own chat; choosing or deleting a chat closes what stood beside it.
- [x] Tests.

## Evidence

Built, 2026-12-02. `chat::tests::every_way_of_writing_an_amount_is_checked`; the existing tests of the chat and the breakdown pass with the shared search. The year of a chat held to a year and the window (switching chats, closing the windows beside) were checked by typecheck and lint only. Counts of the check in the commit.
