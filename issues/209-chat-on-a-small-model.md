# #209 The chat answers on a machine with little memory

**Goal:** On a computer with 8 GB the chat looks an answer up before it writes one, finds what an owner names in other words, and the model that does it is chosen by questions nobody tuned to.
**Requirements**: FA-103, FA-105 · **Depends on**: #199, #200, #201, #202

The owner on 2026-12-17, on why the chat answered as it did: "Liegt es am Modell oder an was anderem?", then "Chat beheben". And while it was built: "Bitte vermeide Benchmaxing, das Modell sollte so breit wie möglich sein und das Toolkit nicht die Testdaten auswendig können."

## What was found (2026-12-17, the Mac, M2 with 8 GB)

1. **The default of small machines looked nothing up.** `gemma4:e2b-it-qat` answered 7 of 53 of the set and called a lookup on none, mostly with "Ich kann dir sagen, wie viel …". Without the instructions it called one on 6 of 6 plain questions, with all of them on none.
2. **A word written otherwise was not found.** A bank writes "ae" for "ä", a direct debit names only a number, and the model got "nothing" without another way.
3. **The refund of the employer stood in the archive and in no lookup.**
4. **A call Ollama could not read ended the question.**
5. **The toolkit was shaped to the set in its words.** An agent that did not know the change audited it: the examples in the instructions, in `ablehnen` and in `rueckfrage` were questions of the set nearly word for word.

## Built

1. A text without a lookup and without an amount of an earlier turn is asked for once more with the instructions for looking up alone. A second text stands.
2. Umlauts written out are found both ways, joining words ("und", "oder") are no words of a query, "Ausgaben" alone names no category, the later of two periods stands first whichever way it was asked.
3. A category or a party not found is looked up in the bookings by code. Bookings of one party name how many more of it the words did not find. No booking found names the known categories. A category or a party asked for without a name gives the largest.
4. `gehalt` gives the refunds of the employer, of a year with the number of months.
5. A call that cannot be read is asked for once more.
6. The examples of the set are gone from the instructions and the tools, with the line on savings hints.
7. The rule "Breadth before scores" stands in `knowledge/conventions.md`.

Two rules built on the way were taken out again at the owner's word, since they recognised single questions: months dropped from a comparison when the question names none, and the strongest month added to the sum of a year.

## Measured

Thirty questions in an owner's words, written by an agent that saw neither the toolkit nor the set, asked of a copy of the owner's archive once the code stood, judged by hand against the archive. Each question came with what a right answer must hold, and one or two answers could be judged otherwise. Nothing was tuned to them afterwards. The one thing they decided in the code is that point 1 stays: without it `ministral-3:3b` said of a document in the archive that it is not there, without having looked. Asked with and without that step, `qwen3.5:4b` gave the same thirty answers and `ministral-3:3b` the same 26. The table is the run with it, made before the step was taken out and put back, so the code as merged was not asked the thirty as a whole.

| Model | Right | In part | Wrong | Mean, seconds |
|---|---|---|---|---|
| `qwen3.5:4b` | 12 | 5 | 13 | 13 |
| `ministral-3:3b-instruct-2512-q4_K_M` | 9 | 7 | 14 | 16 to 23 |
| `gemma4:e2b-it-qat` | 3 | 0 | 27 | 3 |

Reading, on 73 documents of the copy, the values held against those `gemma4:12b-it-qat` had read on the PC: `gemma4:e2b-it-qat` gives the same on 155 of 175 at 3.1 seconds a document, `ministral-3:3b` on 104 at 9.0. So `gemma4:e2b-it-qat` keeps reading.

The known set stands in `knowledge/decision-chat.md`, "The chat on a small model".

## Done when

- [x] Tests of 1 to 5 with invented values.
- [x] No example of the set in an instruction or a tool, by the audit.
- [x] The table above, and the decision in `knowledge/decision-model.md`.
- [ ] The owner chose the model of the chat on the Mac, and the version is installed there.
- [x] The set with `gemma4:12b-it-qat` on the PC. Run by #213 on 2026-12-17 on the set as #212 remade it: 63 of 69 (`knowledge/decision-chat.md`, "The chat with a broader toolkit (#212)").
- [ ] The check passes: `node scripts/check.mjs`. Not run whole at the owner's word ("keine volle Prüfung gerade, dauert zu lange"). Run apart: the tests of the core, clippy, the thresholds, the links, the traceability and the privacy.

## Out of scope

- Periods other than a year or a month, filters by amount, and a set that can tell: #212. Most wrong answers of the thirty ask for such a period.
- A chat that changes something: #211.
- The default model by the graphics memory: #210.
