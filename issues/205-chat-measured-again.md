# #205 The chat measured against its baseline, and kept

**Goal:** The chat as #199 to #204 left it is measured once more against the baseline of #198 on both archives, the result stands in the decisions, and what is still answered wrong is named with the issue that takes it.
**Requirements**: FA-101 · **Depends on**: #198, #199, #200, #201, #202, #203, #204

## Required

1. **The last run.** The whole set, as it grew in #200 and #201, is asked of the chat with the model and the thinking #202 chose, on the generated corpus and on a copy of the owner's archive.
2. **Before and after, on the same questions.** The baseline of #198 asked fewer questions than the set holds now. The old chat is asked the questions added since, from the commit of the baseline, so every row of the table compares the same question. The table has per kind of question: right of asked before and after, the seconds until the first sign and until the answer before and after.
3. **Every question still wrong is read.** For each: what was asked, what went wrong (the wrong lookup, a lookup that is missing, the wrong reading of a time, a rule of the check that dropped a right sentence), and whether it is fixed here in a small change with its test or named for an issue of its own.
4. **What the block promised is held against what it did**, in one list: more right answers (the table), the way to an answer shown (#204), a model chosen by measurement (#202). A point not reached is said so.
5. **The decisions are whole.** `knowledge/decision-chat.md` describes the chat as it is, not as a history of changes: how the model is asked, the lookups, the rules of an answer, what is kept. What no longer holds goes from it, the git history keeps it. `knowledge/decision-model.md` holds the model of the chat. `spec/concept.md` follows where the chat became something the concept does not say.
6. **The set stays a gate.** How a later change to the chat is held to the set is written into `knowledge/decision-chat.md`: which run a change of the instructions, of a lookup or of the model owes before it is merged, and the bound below which it is not.
7. **The Mac.** What of the block was seen on the Mac and what was not stands in `issues/README.md`.

## How it is worked

- **On the owner's Windows PC with Ollama.** The GPU budget holds: at most 15 minutes per loaded model, unloaded afterwards.
- The tests run once, at the end.

## Done when

- [ ] The table of requirement 2 stands in `knowledge/decision-chat.md` with the date, the machine, the model and the version of Ollama.
- [ ] Every question still wrong stands in the issue with its cause and where it goes.
- [ ] The list of requirement 4 stands in `issues/README.md` at this block.
- [ ] `knowledge/decision-chat.md` reads as one description of the chat, and the check of the links passes.
- [ ] `README.md`, "Stand", says what the chat can do now.
- [ ] The owner asked ten questions of their own in the installed app and said how the answers and the way to them read. The owner's words stand in `issues/README.md`, or the row says that this look is open.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- New lookups and new forms of an answer beyond a small fix with its test: an issue of its own.
- The model that reads the documents.
