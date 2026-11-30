# #66 Parties in the window

**Goal:** The owner sees every party with its spellings and its category, joins two that are one and parts two that are not.
**Requirements**: FA-66 · **Depends on**: #25, #49

Parties with their spellings carry the categories, the recurring payments and the evaluations (FA-30), but as of 0.7.0 no view lists them and no command reaches them: the owner sets a category through one booking ("Für alle von …") and cannot see or mend which spellings were taken as one party. A wrong join puts every figure by party wrong.

To verify before the work: what `src-tauri/src/parties.rs` already offers for joining and parting, and what `knowledge/decision-parties.md` decided about corrections.

## Done when

- [x] A page "Partner" in Einstellungen lists the parties with their category, the count of their bookings and documents, searched by name or spelling.
- [x] A chosen party shows its spellings, with where each came from (a booking, a document), and its bookings as a jump to "Umsätze".
- [x] "Umbenennen …" sets the name shown. A statement or document read later keeps it.
- [x] "Zusammenführen …" joins the chosen party with another: spellings, bookings, documents and recurring payments follow, the category of the one the owner keeps counts. "Schreibweise abtrennen" makes a spelling its own party again. Both are decisions with "Rückgängig".
- [x] The category of a party is set here, with the mark whether the owner or the model chose it (FA-46). A category the owner chose is never changed by the model.
- [x] Evaluations, recurring payments and hints follow a join or a parting at once.
- [x] Tests in the core with invented parties: a join, its undoing, a parting, the category that counts, the sums before and after.

## Evidence

Built on 2026-11-30. What `parties.rs` offered before: `merge`, `split` and `undo` as corrections (`decision-parties.md`), no list, no rename, no command. Added: `parties::overview` (the list without parties a join emptied, the spellings with the bookings and documents each was seen on, `rename`, `set_category` by the owner) and the commands `list_parties`, `party_spellings`, `rename_party`, `set_party_category`, `merge_parties`, `split_spelling`, `undo_party_change`.

- `parties::overview::tests` with invented parties: a join moves spellings and bookings, the party emptied leaves the list, the category of the party kept counts for the bookings that came over, the spending of Auswertungen follows at once (700 and 300 before, 1,000 after, 700 and 300 after "Rückgängig"); a spelling parted takes its bookings (1,000 and 250) and comes back with "Rückgängig"; a name given stays when a later booking of a known spelling is read; an empty name is refused.
- The window: `src/settings/partyRows.test.ts` (search by name or spelling with umlauts folded, the counts, "von dir" or "vom Modell").
- Seen on 2026-11-30 in the browser with the stand-in at 1440 × 900: the page "Einstellungen › Partner" with the list, the search, a chosen party with its category and "vom Modell", its spellings with their counts, "Abtrennen" giving the line with "Rückgängig", the dialog "Zusammenführen" naming what goes. "Buchungen" jumps to Umsätze with the party (`BookingFilter.party` of #65). `npm run check:views`: 0 findings with the page.

Deviation: the join keeps the chosen party, the other one goes into it. Recurring payments and hints are derived from the bookings of a party each time (`decision-recurring.md`), so they follow without a step of their own, not tested apart. UNVERIFIED in the Tauri window and on the owner's archive.

## Out of scope

- Rules that file by party: stage 2 owns the checks.
