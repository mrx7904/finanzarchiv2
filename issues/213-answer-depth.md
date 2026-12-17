# #213 The chat answers at a depth the owner chooses

**Goal:** The owner chooses how much the chat says, and an answer longer than one value puts it in context in words that vary, while every amount in it stays checked.
**Requirements**: FA-110 · **Depends on**: #209

The owner on 2026-12-17: "gibt es auch eine Möglichkeit, dass das Modell eine längere Antwort als 1 oder 2 Zeiler schreibt wenn Sinnvoll? Quasi eine Art Aufwandsregler. Die Antworten klingen oft sehr monoton. Ist das eine Begrenzung durch die kleinen Modelle, oder müssen die länger nachdenken, oder woran liegt das". And on the answer: "Nur das Issue". Nothing of it is built or tried.

## Why the answers are short and alike today

Read in the code on 2026-12-17. No limit of length is set anywhere: the request of a talk carries no `num_predict` (`ollama/talk.rs`). The shortness comes from our own rules:

1. **What the model is told** (`chat::instructions`, `FORM`): "Der erste Satz nennt den gefragten Wert und seinen Zeitraum. Nenne nichts, wonach nicht gefragt ist." Several values as a list, no offer at the end. Written so, because the set judges an answer by the value it names and by nothing wrong beside it (`knowledge/decision-chat.md`, "The form").
2. **Temperature 0 and seed 1** (`ollama/talk.rs`), so a run of the set can be repeated. The model always takes the likeliest word, so like questions get like sentences. This is the main reason for the sameness.
3. **The check of the amounts.** Every amount must come from a lookup. A sentence with an amount code cannot prove is removed, and the model must not reckon itself. A model that tells more loses sentences more easily.
4. **Little to tell.** A lookup mostly returns the sum asked for. Nothing asks the model to look up the month before or the largest items as well.
5. **The size of the model** plays a smaller part. A model of 3 to 4 billion parameters writes plainer German than `gemma4:12b`, but it can write longer.
6. **Thinking** is off (`chat::THINKING`). With it, `gemma4:12b-it-qat` answered as many right at three to four times the time (`knowledge/decision-model.md`). It plans the lookups, it does not make the words livelier.

## Required

1. **A control at the input of the chat** with the depth of the answer. Proposed: "Knapp", "Ausführlich", "Gründlich", and as the default "Passend", which is "Knapp" for a question after one value and "Ausführlich" for a question after an overview or an explanation ("Wie war mein Jahr?", "Erklär mir …"). Code tells the kind of the question, not the model. The choice is kept with the chat.
2. **"Knapp" is the chat of today**, sent word for word as now, so the set and its gate hold for it unchanged.
3. **"Ausführlich":** the first sentence still names the value and its period, so the check works as today. After it come up to four sentences or a short list that place the value: against the period before or the year before, the largest items, what stands out. Each amount in them comes from a lookup, and the model may run further lookups for it within `MAX_LOOKUPS`. Its temperature is above 0, its value measured, so the words vary.
4. **"Gründlich"** is "Ausführlich" with thinking on, for questions over several steps. It is the slowest, and the control says so.
5. **The answer says nothing invented to sound fuller.** No advice, no guess about the reason of a change, no sentence about the app. A sentence whose amount code cannot prove goes, as today.

## To be decided before building

- The names, the place and the default of the control, on a drawing in `docs/entwurf-layout/` that the owner looks at. The four names above are a proposal.
- Whether "Passend" is wanted at all, or the owner chooses each time.

## Done when

- [x] The owner chose the control on the drawing, and the choice stands with its date in `knowledge/decision-chat.md`. 2026-12-17, in the session: variant A, "Passend" the default, a follow-up keeps the depth before; the drawing `docs/entwurf-layout/ChatTiefe.html` records it.
- [x] Tests of the core with an invented talk: each depth sends its instructions, its temperature and its thinking, and "Knapp" sends the body of today unchanged. `chat/tests/depth.rs` and the pinned body in `ollama/tests.rs`.
- [x] A test on an invented archive: in an answer "Ausführlich" a sentence with an amount no lookup returned is removed, the others stay. The same for a percent.
- [x] A test that "Passend" takes "Ausführlich" for an overview question and "Knapp" for a question after one value, on questions written for the test and not taken from the set.
- [ ] Measured on at least 30 questions not seen while building (`knowledge/conventions.md`, "Breadth before scores"), each depth, on the Mac with the chat's model there and on the PC with `gemma4:12b-it-qat`: right, partly right, wrong, the seconds to an answer, and how many answers begin with the same three words. The table stands in `knowledge/decision-chat.md`. **The PC is done** on 2026-12-17 (`knowledge/decision-chat.md`, "Measured on thirty unseen questions"): at Knapp, Passend, Ausführlich and Gründlich 14, 15, 15 and 15 of 35 right, 3.4, 3.6, 4.5 and 24.4 s, same start 7, 7, 9 and 10. **The Mac is owed, UNVERIFIED.**
- [x] The set passes its gate with "Knapp" (`knowledge/decision-chat.md`, "The gate"). On the PC on 2026-12-17: the generated set 63 of 69, the held-out set 29 of 33 and the owner's copy 61 of 70, each as on `c79e5db`, the answers of the generated set identical.
- [x] `knowledge/decision-chat.md`, "The form" and "Thinking", say what each depth does.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- More that the lookups can return, such as periods over several months: #212.
- Changes to the archive and questions back: #211.
- Which model answers the chat: #209 and #210.
