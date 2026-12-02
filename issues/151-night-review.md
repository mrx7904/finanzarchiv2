# #151 What the review of the night's fixes found

**Goal:** The fixes #123 to #150 bring no new defect: what three agents found when they read them again is fixed or named.
**Requirements**: FA-47, FA-26, FA-45, FA-30 · **Depends on**: #123 to #150

After the fixes of the night three agents read the whole change again, the money core, the rest of the core and the window, looking for defects the fixes themselves brought.

## Found and fixed

- Dokumente: the new hook of "Groß lesen" (#138) stood after the early returns, so the view broke on an empty archive, a failed load or the last document deleted ("Rendered fewer hooks than expected"). It stands above them.
- Umsätze: a refused "Rückgängig" after a removal said nothing; the offer outlived another chosen row or a change of filter; the removed booking stayed among the chosen.
- Auswertungen: "Erneut versuchen" did nothing when the years failed to load; they load again.
- Konten: the months and the statements share no failure any more, each is cleared by its own answer.
- The chat: an "Aufstellung" over every year showed only the 12 newest months; a month without a year searched every year; the amounts the wider check accepts got no proof; the known categories were told to the model by their keys; a pinned "Aufstellung" left an empty column with "Quellen" and their hill in the wrong one.
- "Groß lesen" gives the focus back where it was when it closes.
- A booking by hand changed in its dialog ended "Keine" of the list; one dated before the opening can be changed while its day stays.
- Ollama: only 503 waits; another failure of the server is the answer's finding, so one document never holds the queue.
- "budni" counts again as the start of "Budnikowsky".
- The inbox moved onto the downloads is the inbox, not both.
- "Zahlung zuordnen": a chosen booking that gave way to a twin links the twin; one that went lets the rules look again instead of reading as "unpaid".
- Reading a statement again hands back what an unmapped booking held to the older twin it replaced.
- The cash half of an owner's move stays a move alone when its statement goes, it no longer counts as income.
- Handing over never sets a category on a booking marked "Keine"; an invoice linked by its receipt closes its open question; a category is not added under the key of a renamed one; a savepoint whose release fails is rolled back.
- The hints compare categories by their keys and name them by the owner's names.
- The deletion question says "Die übrigen Buchungen im Konto, auch die, mit denen die anderen bezahlt wurden".

## Not done

- A question asked in one chat whose answer fails while another chat is chosen is not shown again in its chat.
- When `refold` keeps two parties of different owner categories apart, their spellings still share one key, so new bookings of the one go to the other.
- "Rückgängig" of a merge does not take back "Braucht keinen Beleg" and "ist keine" it carried over.
- Amounts above 21 million € break a view (i32), as in #141.

## Evidence

Built, 2026-12-02. `links::tests` (an answer links the twin) and `hand::tests::the_cash_half_of_an_owner_move_stays_a_move_when_its_statement_goes`; the window by typecheck and lint. Counts of the check in the commit.
