# #203 The way to an answer drafted, chosen by the owner

**Goal:** The owner has chosen from drafts at the four reference sizes how the chat shows what the model thinks, which lookups it calls and what they find, how an answer grows and how it is stopped, and the choice stands in `knowledge/decision-views.md`.
**Requirements**: FA-106, FA-90 · **Depends on**: #199

The owner on 2026-12-08: "dass der Denk- und Toolaufrufsprozess klarer und besser dargestellt wird". As for the other views, the drafts come first and the owner chooses (`knowledge/decision-views.md`, "The four steps of a view", and #164 as the example).

## What stands today (read on 2026-12-08 in `src/chat/`)

1. **While the model works:** the question, the lookups done so far as lines under "Schritte bisher", a spinner with "Sieht in deinem Archiv nach …" or "Sieht weiter nach …". Before the first lookup ends there is the spinner alone, and nothing says whether the model is being loaded, thinks or writes.
2. **A step is one line:** the lookup, what it was asked, the first line of what it found (`lookupList`). Of ten bookings found it shows "10 Buchungen, zusammen …" and none of them.
3. **Above a finished answer** stands "Im Archiv nachgeschlagen · n Schritte · x s", folded, with the same lines under it. Its seconds are the time of the lookups only, which #199 corrects.
4. **Nothing of the model's thinking is shown**, since none is asked for until #199.
5. **The answer appears whole** after the wait. On the owner's Windows PC a question takes the time of up to five rounds with the model.
6. **No way to stop.** The button "Fragen" is busy until the answer is there.
7. **A failure is one sentence** in place of the answer, without what was done before it failed.
8. **"n Beträge geprüft"** stands at the right under an answer. Which amount was checked against which step is kept (`proofs`) and shown only as marks of sources.

## Required

1. **Drafts** `docs/entwurf-layout/ChatWeg13.dc.html`, `ChatWeg1440.dc.html`, `ChatWeg4K.dc.html` and `ChatWeg5K.dc.html` in the manner of the drafts of #84 and #90, with invented values, each at its reference size. At least two variants that differ in more than a colour, so the owner chooses between ways and not between shades.
2. **Each variant shows one question through its states:** just asked, the model is loaded, thinking, a call running, a call done with what it found, a second call, the answer being written, the answer checked, the question stopped, a failure after two steps, and the same answer later with its way folded.
3. **Each variant answers 1 to 8 above**, and says for each:
   - what of the thinking is shown, while it runs and after: all of it as written, its last line, or only that it thinks and for how long
   - what a step shows folded and unfolded: what was asked, how many it found, the rows themselves with their jump to "Umsätze" or "Dokumente", its time
   - where the way stands: in the talk above the answer, or in a window beside the talk from M on, as the "Aufstellung" does
   - how the whole time reads: the model's and the lookups' apart or as one
4. **An amount is never shown as checked before it is.** The check of the amounts runs on the whole answer (`knowledge/decision-chat.md`). Each variant says how a growing answer shows that its numbers are not checked yet, and what happens in the window when the check replaces a sentence. One variant may keep the answer back until it is checked and show only the way until then.
5. **The four steps.** S shows the least, each larger step shows more of the way and never only more room (`knowledge/decision-views.md`). Each draft names what its step adds.
6. **Few words.** The owner's rule for the window holds: values, short labels and buttons, no sentence that explains the app. The states are said by a word and a mark, the German words of every state stand in the draft.
7. **Pieces and motion.** The drafts use the pieces of the design system (`src/ui`). A new piece or a motion (a line that writes itself, a step that folds) names its source by the `ui-libraries` skill and keeps `knowledge/decision-ui-libraries.md`, the reduced motion of the system included.
8. **The owner chooses**, and the choice with the measures of each step stands in `knowledge/decision-views.md`, section "The way to an answer (#203)", with the date and the owner's words.

## Done when

- [x] The four drafts lie in `docs/entwurf-layout/`, open in a browser at their size and show every state of requirement 2 for at least two variants.
- [x] Measured in the browser at each size: nothing runs out sideways and no column ends above the lower edge.
- [x] The owner chose variant A on 2026-12-09 ("Ich nehme Variante A"). The decision stands in `knowledge/decision-views.md` with what each step shows.
- [x] FA-106 says what the chosen way owes.
- [x] The check passes (links, no personal data): 2026-12-09, links, traceability and privacy run apart, 0 errors. The full check did not run: no file of the app changed.

## The owner's choice (2026-12-09)

"Ich nehme Variante A". The way stands in the talk, the answer grows under it. What holds stands in `knowledge/decision-views.md`, "The way to an answer (#203)", and in FA-106. Variant B is turned down.

## What the drafts propose (2026-12-09, the owner chooses first)

Four files, `ChatWeg13` (S), `ChatWeg1440` (M), `ChatWeg4K` (L) and `ChatWeg5K` (XL), each at its reference size, with invented values in Graphit dark as the other drafts. Each holds two variants, A and B, each through twelve states and each state with thinking off and on: 2 × 12 × 2 = 48 pictures per file. They are switched in the dashed box at the lower left over the list of chats (a drawing aid, not part of the app): "A" or "B", "Denken aus" or "an", and the state by its number, whose word stands below. No script, a radio per choice and `:has()` as in the drafts of #164 (`mock.css`, section `.w-`). They open on their own and through `ansehen.html?f=ChatWeg13.dc.html`; each opens on state 8, variant A, thinking off.

Measured in the browser at each size, all 192 pictures: nothing runs out sideways, every block and every window reaches the lower edge, no column of the window of B cuts its content. From L on the rows of a lookup share the height of their column, so the window of B ends no list above the edge. Nothing is decided in `knowledge/decision-views.md`, FA-106 is unchanged.

**The states and their words**, the same in both variants, each a word and a mark (spinner of `Button.tsx` for what runs, a check for what is done, a square for stopped, the danger dot for a failure, a ring for not yet):

| # | State | Words in the window |
|---|---|---|
| 1 | just asked | "Gefragt" with a ring, the send button becomes the stop square |
| 2 | the model is loaded | "Modell lädt", then "Modell geladen · 1,3 s" |
| 3 | thinking | thinking on: "Denkt" with its text, done "Gedacht · 3,1 s". Thinking off: "Überlegt" with its time and no text, and nothing of it after |
| 4 | a call running | the lookup in words ("Kategorie") with what it asks as chips ("Lebensmittel", "2026") and "läuft" |
| 5 | a call done | the lookup with what it found ("87 Buchungen · 3.412,18 €"), its rows, "Alle 87 in „Umsätze“ ›", its time |
| 6 | a second call | "Einnahmen und Ausgaben" with "2026", "je Monat", the first call done above it |
| 7 | the answer being written | "Schreibt", the amounts in a dashed frame, "Ungeprüft" |
| 8 | the answer checked | the amounts bold with their marks, "3 Beträge geprüft" |
| 9 | the check replaced the answer | the fixed sentence of the core, "Ersetzt · 1 Betrag ohne Abfrage" |
| 10 | stopped | "Gestoppt · 4,4 s", "Erneut fragen" |
| 11 | a failure after two steps | "Abfrage nicht lesbar · 2 ×", the sentence "Das Modell schrieb zweimal keine lesbare Abfrage.", "Erneut versuchen" |
| 12 | the same answer later | the way folded to "2 Schritte · 6,4 s ›" above the answer, a later question under it |

State 9 is one more than requirement 2 lists, since requirement 4 asks what the window does when the check replaces a sentence.

### Variant A "Im Gespräch": the way stands in the talk, the answer grows under it

After Claude Desktop, which the owner named for the chat in #90. The way is a list of lines above the answer in the centered column of the talk: each step one line with its mark, its word, what it asked, what it found and its time, unfolded with a thin line at its left (Beautiful UI "Thinking State" and "Tool Chips", MIT). The answer is written into the talk as the model writes it. When it is checked, the way folds to one line at S and M and stays open at L and XL.

- **1, the wait:** every phase has its word and its running time from the first moment: "Gefragt", "Modell lädt", "Denkt" or "Überlegt", the lookup, "Schreibt".
- **2, a step:** folded the lookup, what it found and its time. Unfolded its rows (S 3, M 5, L and XL 10) with the jump to "Umsätze". At S only the step that just ended unfolds by itself, at M the latest, from L on every step.
- **3, the time:** one figure per step at S. From M on the model's time and the lookup's apart ("Modell 0,8 s · Archiv 0,1 s"), the folded line from L on as "Modell 6,2 s · Archiv 0,2 s".
- **4, the thinking:** while it runs its last sentence at S, its last two lines at M, all of it as written from L on. After: "Gedacht · 3,1 s ›", folded at S and M, open from L on. With thinking off the lines "Gedacht" are not there and nothing is missing.
- **5, the answer** grows word by word with a caret.
- **6, stopping:** the send button is the stop square while the question runs. Stopped, the way stays as it was with "Gestoppt" and "Erneut fragen".
- **7, a failure** stands under the steps done before it, with its mark, its sentence and "Erneut versuchen".
- **8, the checked amounts:** "3 Beträge geprüft ›" unfolds which amount was checked against which step ("498,30 € · Einnahmen und Ausgaben · Juli"), open from L on.
- **Unchecked amounts (requirement 4):** while the answer grows, every amount stands muted in a dashed frame, never bold, and "Ungeprüft" with a ring stands under the text. The check turns them bold with their marks at once. If the check replaces the answer, the text gives way to the fixed sentence (a fade of Motion, none under reduced motion) and "Ersetzt · 1 Betrag ohne Abfrage ›" says why. The owner has then read an amount that was not kept.
- **What each step adds:** S the lines, one time per step, the last sentence of the thinking. M "Modell geladen", what was asked as chips, the times apart, the latest step with 5 rows, two lines of thinking, an earlier question above. L every step open with 10 rows and the months as bars, all of the thinking, the checked amounts unfolded. XL the rows with category and account, and a strip of the time above the way.
- **For it:** one place at every size, the answer as soon as the model writes, close to what the owner knows from Claude Desktop. **Against it:** the large screens stay empty beside the column of 780 px, and an amount can be read before the check replaces it.

### Variant B "Daneben": one line in the talk, the way in a window beside it, the answer only checked

The talk holds the question and one line of state, and the answer comes into the talk only when the check has passed. From M on the way stands in a window "Weg" beside the talk, as the "Aufstellung" does (#90). At S the line alone, the step count beside it.

- **1, the wait:** the line says what happens now, with its mark, its word, what it asks or found, the time since the question, and "Stoppen".
- **2, a step:** at S the line of the last event ("Kategorie · 87 Buchungen · 3.412,18 €") and "1 Schritt ›". In the window each step with what it asked, what it found and its rows: M 8 rows of bookings and the 10 months as bars, from L on the rows in their own column sharing its height, with day, party, category and account.
- **3, the time:** always apart in the window ("Modell 0,8 s · Archiv 0,1 s"). From L on a strip of the whole time in the head of the window: loading framed, thinking and the model in two grays, the lookups in the ink, what is to come empty.
- **4, the thinking:** at S only "Denkt" in the line. From M on all of it as written, in the window, and kept there.
- **5, the answer** comes whole and checked. While the model writes, the talk says "Schreibt", the window shows the draft as it grows ("Entwurf") with the amounts in the dashed frame and "3 Beträge ungeprüft".
- **6, stopping:** "Stoppen" in the line and in the head of the window, besides the stop square of the field.
- **7, a failure** takes the line ("Fehler · nach 2 Schritten", "Erneut versuchen") with its sentence under it, the window keeps the steps and the call that could not be read.
- **8, the checked amounts:** "Geprüft · 3 von 3" in the window, each amount with the step it came from. Replaced: "Ersetzt" with the amount that was in no lookup, before and after the correction, and the draft with the amount struck through.
- **Unchecked amounts (requirement 4):** never in the talk. They stand only in the draft in the window, in the dashed frame. A replaced answer never stood in the talk, so nothing changes there before the owner's eyes.
- **What each step adds:** S the line, the count of steps, the answer only checked. M the window with the whole way, the thinking, 8 rows, the months, the draft and the check. L the window in two columns, the way at the left and the rows at the right, and the strip of the time. XL three columns, the draft and the check in a column of their own, the draft kept beside the answer after it was checked.
- **For it:** the talk never shows an unchecked amount, the large screens show the whole way with its rows. With thinking off a question takes 2.3 seconds on the owner's PC (`decision-chat.md`, #199), so waiting for the checked answer costs little. **Against it:** at S the way is one line, two places to look from M on, the window "Weg" competes with the "Aufstellung" for the room beside the talk (one window at M), and with thinking on the owner waits about 7 seconds for the first word of the answer.

### Recommendation

**A**, because the owner asked for the thinking and the calls to be shown "klarer und besser", and A shows them in the talk at every size, also on the MacBook Air, where B has one line. A keeps the model of Claude Desktop the owner chose for the chat in #90 and the one centered column of `decision-views.md`. Its weak point is the amount that is read before a check replaces it, and the dashed frame with "Ungeprüft" keeps it from ever looking checked. If the owner weighs it that no unchecked amount may ever stand in the talk, B is the variant for that.

### What #204 needs that the core does not give yet

- **An event when the model is loaded** (`ChatLoading`, told when the model is not yet in memory, as `/api/ps` of Ollama says), for "Modell lädt". Today the time of loading is hidden in the model's time of the first step.
- **The rows of a step while it runs.** `ChatStep` carries the lookup, what it asked as one text, what it found in one line and the two times, not the bookings or months it found. Its sources are kept with the answer, so the rows can come with `ChatStepDone`.
- **A new round of writing.** When the check asks the model for a correction, `ChatWriting` starts again: the window needs to know so it clears the text, and which amounts failed, for "Ersetzt · 1 Betrag ohne Abfrage".
- **Stopped is not kept** (`stop_chat`, `decision-chat.md`): the way of a stopped question stands until the chat is left, then it is gone. Both variants draw it so.

### Pieces and motion if chosen

The spinner of `Button.tsx` (RareUI idea) for what runs. The lines of the way and their fold after Beautiful UI "Thinking State" and "Tool Chips" (MIT, code adapted), the caret of a growing text after Beautiful UI "Streaming Text" (MIT). The fold is the height of Motion, the swap of a replaced answer its opacity, both jump to their end under reduced motion, the spinner and the caret stand still (`decision-ui-libraries.md`). The window "Weg" of B is the window of the "Aufstellung", the strip of the time is drawn for this app in the grays of Graphit. No new color: green only for "geprüft", red only for a failure and an amount that was in no lookup.

## Out of scope

- Building it: #204.
- What the core tells the window: #199 gives the events, and a draft may ask for one more, which #204 then adds.
- The list of the chats, the "Aufstellung" and "Quellen" as #90 built them, except where the way to an answer stands beside them.
