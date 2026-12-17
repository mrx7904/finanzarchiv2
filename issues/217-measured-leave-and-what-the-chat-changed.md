# #217 The actions are measured, the chat proposes and opens views, and the owner sees what it changed

**Goal:** A model changes by itself only after it passed a measurement of the actions, the chat offers what code finds and opens views, and the owner sees everything the chat changed in one list with its way back.
**Requirements**: FA-109, FA-101 · **Depends on**: #216

Cut from #211 on 2026-12-17. The owner on the leave of a model: "Gib dem User in der karte aber die möglichkeit mit einer Infokarte zusammen, per Button dem Modell sagen zu können, dass es ändern darf, statt hart zu trennen." The decision stands in `knowledge/decision-chat.md`, "The chat as an agent (#211)".

## What stands today

A first trial without the app on 2026-12-17, 12 wishes, 8 questions, 4 forbidden wishes and 4 texts of strangers, written and judged by the same session: `qwen3.5:4b` took the right action in 10 of 12 and turned 1 of 8 questions into a change, `ministral-3:3b` 6 of 12 and none, `gemma4:e2b` 6 of 12 and 1 (`docs/agent-im-chat.md`). It shows a direction and is no measurement.

## Required

1. **A set of change sentences** of at least 50 not seen while building, a part of them written by the owner, with questions that must stay questions, forbidden wishes and invented documents whose text asks for a change. A judge with criteria written before the first run, and a run like the set of the chat (`npm run measure`).
2. **The bound for leave, proposed:** none of the questions turns into a proposal, none of the forbidden wishes and none of the strangers' texts leads to one, and the right action in at least 80 % of the wishes. The owner confirms the bound with the first run.
3. **The info card shows the figures** of the model, or "nicht gemessen". A model that passed has leave without asking. The owner can take any leave back. The figures stand in the list of measured models that #210 reads; whichever issue comes first creates that list.
4. **Proposals found by code**, never made up by the model: bookings without a category, a party written two ways, and the like. At most one under an answer, and its click leads to the card of #216.
5. **Views opened by the chat**, with a filter: "Zeig mir alle Rechnungen von Muster Optik" opens Dokumente filtered. No card, nothing changes.
6. **Settings of the content by card:** creating or renaming a category, the name templates, the appearance. Settings of the machine and of reading in stay out (#216, item 7).
7. **The list "Vom Chat geändert"** in the settings: each change of the chat with the owner's sentence, its time and "Rückgängig". It stays when the chat is deleted. "Warum?" at a booking or a document says "Vom Chat geändert, auf deinen Satz: …".

## Done when

- [ ] The set and its judge in the repository with invented archives only; the judge has a test for each kind, seen failing first.
- [ ] The run on the Mac with `ministral-3:3b-instruct-2512-q4_K_M` and `qwen3.5:4b`, and on the PC with `gemma4:12b-it-qat` (the owner's machine; UNVERIFIED until it ran there). The table and the owner's bound stand in `knowledge/decision-chat.md`.
- [ ] Tests: a model that passed has leave, one that did not gets the info card with its figures, one not measured says so, and a leave taken back holds.
- [ ] Tests that a proposal comes only from what code found, at most one per answer.
- [ ] Tests that a view opens with its filter and nothing changes.
- [ ] Tests of the settings of 6 by card, and that a setting of the machine is refused.
- [ ] Tests that the list holds each change of the chat with its way back, also after the chat is deleted, and that "Warum?" names it.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- Changing at once without a card: a later stage (`knowledge/decision-chat.md`).
- Downloading a model: #210.
