# #200 The lookups answer what an owner asks

**Goal:** The kinds of questions the baseline of #198 shows as failing for want of data have a lookup that returns it: two periods side by side, a course over months, the largest of something, one document with its values and its text, and every figure that needs reckoning is reckoned by code.
**Requirements**: FA-103, FA-45 · **Depends on**: #199

## What stands today

Points 4 to 6 of "What stands today" in [#198](198-chat-measured.md). In `src-tauri/src/chat/lookups.rs`:

- `einnahmen_ausgaben` gives one year or one month. Two years need two calls, and the difference between them is a number no lookup returned, so the check of the amounts refuses it.
- `kategorie` and `partei` match every word of the query as a part of the name. "Essen" finds no "Lebensmittel", a party is found only by a word of its name. A category not found returns the known ones, a party not found returns nothing.
- `buchungen` shows ten bookings and the sum of all, with three words of the query at most.
- `dokumente` returns name, kind, gross and date of eight documents. It reads the text of every document one by one until eight match, and returns none of that text, so a question about what stands in a contract has no answer.
- No lookup returns the months of a category or a party, the largest bookings of a period, the savings hints, the moves between own accounts, a depot or the payslip of one month.

## Required

1. **The list follows the measurement.** The session takes the kinds of questions that failed in the tables of #198 and #199 and names for each the lookup that would have answered it. The points below are what reading the code suggests. A point the measurement does not bear out is dropped with its reason, a gap it shows beyond them is added.
2. **Two periods side by side.** A lookup takes two periods (two years, two months, a month of two years) for income and spending, a category or a party, and returns both figures, their difference and the change in percent, each written by code and noted as an amount the answer may name.
3. **A course over months.** The months of a year for income and spending, a category or a party, with the highest, the lowest and the mean, as the "Aufstellung" already reckons them (`chat/breakdown.rs`), from the one function both use.
4. **The largest.** The largest bookings, parties or categories of a period, with how many are wanted.
5. **Reckoning by code.** Where the model needs a sum, a difference, a share or a mean of amounts lookups returned, a lookup reckons it from the amounts it is given, refuses an amount no lookup returned, and its result is an amount the answer may name. The model still writes no number of its own, and the instructions say so in the words of the new lookup.
6. **One document.** A lookup returns the values of a document with their names as "Dokumente" shows them, and the lines of its text that hold the words asked for, a bounded number of them. The search over the text of the documents uses the search of the core (`knowledge/decision-search.md`) in place of reading every document in a loop.
7. **Names found loosely.** A category or a party is found by the fold of the quick search, by a spelling of the party (`knowledge/decision-parties.md`) and by the names the core knows as near. A party not found returns the nearest names, as a category does.
8. **What the archive knows and the chat cannot reach:** the savings hints (#39), the moves between own accounts (#23), the value of a depot (#160), the payslip of one month (#35), an invoice with who paid it (#63, #166). Each gets a lookup or joins one that exists, where a question of the set needs it.
9. **A result says when it is cut.** A list shortened to its bound ends with how many more there are, so the model never takes ten bookings for all.
10. **The rules hold for every new lookup** (`knowledge/decision-chat.md`): it reuses a read of the core, runs on the connection that cannot write, writes its amounts by code, returns its sources, obeys the year of a chat, and a lookup over bookings can make its "Aufstellung".
11. **The descriptions are part of the work.** What a tool is told to do in one German sentence decides whether the model picks it. Each description is tried on the questions of the set that should lead to it.

## Done when

- [x] Every new or changed lookup has its test in `chat::tests` with an invented archive: what it returns, that its amounts equal the read of the core to the cent, its sources, and the refusal of a year outside the chat's.
- [x] A test proves that a difference and a share the reckoning lookup returned pass the check of the amounts, and that the same number written by the model without it is refused.
- [x] A test proves that the course over months and the "Aufstellung" of the same question agree to the cent.
- [x] The set of #198 gains the questions each new lookup is for, with their truth from the core, and is run again: the table stands in `knowledge/decision-chat.md` beside the earlier ones, and each kind of question named in requirement 1 is answered right more often than before, or the issue says why not.
- [x] `knowledge/decision-chat.md` lists the lookups as they are now, with what each takes and returns.
- [x] The check passes: `node scripts/check.mjs`.

**Status:** Done on 2026-12-09. Sixteen lookups, their tests in `chat::lookups::tests` (the tests of `chat`, one file of their own): a value of the core to the cent, sources, a comparison with a year outside the chat's refused, a difference and a share of `rechnen` passing the check and the same difference without it refused, `verlauf` and the "Aufstellung" agreeing to the cent. Measured: 42 of the 44 questions of #199 right on the corpus (34 before) and on the owner's archive (36 before), the new questions 5 of 5 and 8 of 9. Every kind requirement 1 named is right more often, but for `beratung` (advice, no lookup missing, #201) and `nachfrage.davon_kategorie` on the owner's archive, as `knowledge/decision-chat.md` "The lookups answer more" says.

## Out of scope

- Free SQL from the model, in any form. The lookups stay fixed.
- A lookup that writes: correcting a value, a category or a link from the chat. The connection cannot write, and that stays.
- Asking about a file that is not in the archive ("＋" in the field), left out in #90.
- Charts in an answer: #203 decides whether a course is drawn, #204 draws it.
