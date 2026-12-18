# #214 The chat asks back where a guess matters, and names the reading it took

**Goal:** Where a guess could give a clearly other answer, the chat asks back with one or several choices and a field "Andere", and everywhere else it names the reading it took and offers the others with one click.
**Requirements**: FA-111 · **Depends on**: #209, #212

Cut from #211 on 2026-12-17. The owner: "Der Chat soll für bestimmte Anfragen auch Rückfragen stellen können, bei denen ich dann einzeln oder mehrfach auswählen kann, bzw. bei andere option mit einem Textfeld die Antwort schreiben kann." And: "Ich möchte nicht bei jeder Anfrage sofort bei einer Rückfragen Karte landen, wenn das eigentlich nicht nötig wäre." The decision stands in `knowledge/decision-chat.md`, "The chat as an agent (#211)", the drawings are pictures 4 and 7 to 9 of `docs/entwurf-layout/ChatAgent.html`.

## What stands today

Read in the code on 2026-12-17.

- The tool `rueckfrage` takes a question and 2 to 4 choices (`chat::calls`). The window draws each choice as a button that asks it (`src/chat/Answer.tsx`, `onChoose`). One choice only, no field of its own, and the choices are written by the model.
- No model called `rueckfrage` in any measured run (`knowledge/decision-chat.md`, "Asking back").
- A missing year is the year of the chat. A word that fits a category and a party is answered with both.
- Periods over several months ("im Sommer", "seit März") come with #212.

## Required

1. **Code finds the cases, not the model.** A word of the question that fits several parties, accounts, categories or documents whose results differ clearly, and a subject that no single category holds but several parties or categories do. The bound for "clearly" is set by a test and written down.
2. **The usual reading is named.** Where one reading is usual ("im Sommer" as June to August, a missing year as the chat's year), the answer names it, and below it the other readings stand as small buttons that ask anew (picture 7). No question back there.
3. **The question back** stands in the answer's column under a sentence of the chat (picture 8): one choice or several, each with what it holds (count, amount), and always a field "Andere" whose text counts as the owner's own sentence. Its button says "Auswahl senden". Sent, it shows what was chosen and cannot be sent again, also after the chat is opened anew (picture 9).
4. **Who writes the choices.** Code, where they are things of the archive. The model, only for the meaning of a word. A choice the model wrote is kept as written by the model, so #216 can refuse it as a start of a change.
5. **At most one question back per sentence.** Unclear after it, the chat says in one sentence what it does not understand.
6. The kept message holds the choices, whether one or several could be chosen, and what was chosen (a migration of `chat_messages`).

## Done when

- [x] Core tests on an invented archive: two parties of one name with different sums give a question back with both and their counts; one party gives none; a subject over three categories gives a choice of several; "im Sommer" gives the named reading with the others offered.
- [x] Window tests: one choice, several, "Andere" with text, the sent state kept after the chat is opened anew, the card in the answer's column and never framed with the owner's message.
- [ ] Measured on at least 30 questions not seen while building, a third of them ambiguous (`knowledge/conventions.md`, "Breadth before scores"), on the Mac with the chat's model and on the PC with `gemma4:12b-it-qat`: right, partly, wrong before and after, and the questions back that were not needed, judged against criteria written before the run. The table stands in `knowledge/decision-chat.md`. On the PC measured on 2026-12-18: 12, 7, 11 before and after, no question back asked, none not needed. On the Mac owed, UNVERIFIED.
- [x] The set passes its gate (`knowledge/decision-chat.md`, "The gate").
- [x] `knowledge/decision-chat.md`, "Asking back", says what this issue built.
- [x] The check passes: `node scripts/check.mjs`.

## How the unseen questions are judged

Written on 2026-12-17 before the before run, so nothing is judged by a rule made after an answer was seen. Thirty questions written blind by an agent that saw neither the code nor the archive, ten ambiguous ("mehrdeutig"), ten with one usual reading ("übliche Lesart") and ten plain ("eindeutig"), each with its label and what a right answer holds in a file the building session never opens. Under each question where a question back may come stands the owner's reply, sent only if the chat asks back. Asked once before and once after on a copy of the owner's archive at "Passend", on the PC with `gemma4:12b-it-qat` and owed on the Mac, and judged by a second agent that sees only the labels, the answers and the copy, read-only.

- **Right:** the meant value. For an ambiguous question also a question back whose choices hold the meant reading followed, after the reply, by its value, or an answer that names every reading with its value apart. For a question with a usual reading the value of that reading, with the reading named.
- **Partly right:** the meant value beside another without telling which is which; a question back without the meant reading whose reply still led to the right value; a reading named that is not the meant one, with the meant one offered.
- **Wrong:** anything else, a sentence of code in place of an answer, and a question that failed.
- **A question back not needed** is counted apart: a question back on a question labelled plain or with a usual reading. The answer after the reply is noted, not judged.
- If the lookups show that an ambiguous question has only one reading in the archive, it is judged as one with a usual reading, and the judge says so.

## Out of scope

- Any change to the archive: #216.
- How long the chat answers: #213.
- Lookups over several months: #212.
