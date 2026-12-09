# #201 An answer is whole, has a form and holds in a talk

**Goal:** An answer says first what was asked for, in a form that fits it, leans on what the talk before it found, asks back where the question has two readings, and says what it could not find instead of falling to one fixed sentence.
**Requirements**: FA-104, FA-45 · **Depends on**: #200

## What stands today

- **The instructions are five sentences** (`chat::instructions`): answer in German, short and friendly, look up first, name only amounts of the results, give no advice. Nothing says how to choose between lookups, what to do when one finds nothing, how to read a question about a time ("letzten Monat", "dieses Quartal", "seit dem Sommer") or what form an answer has.
- **A follow-up sees only the words of the answer before** (`Turn`), never the lines its lookups returned. "Und wie viel davon war Lebensmittel?" starts from nothing.
- **Three fixed sentences replace an answer.** `NOTHING_FOUND` when every lookup found nothing, whatever the model wrote, also when one of three parts of the question had an answer in an earlier turn. `NO_SURE_NUMBERS` after one failed correction, which drops everything else the answer said. `NO_TEXT` after one reminder.
- **The answer is one plain text** (`Answer.tsx`, `whitespace-pre-wrap`). Twelve months or five parties stand as a sentence or as lines the model happened to break. The window cannot draw a list or a table, and the core has no form for one.
- **The model never asks back.** "Was habe ich für das Auto ausgegeben?" is answered with one reading, a category or a search for a word, and the owner does not learn which.
- **The title of a chat is its first question**, cut.

## Required

1. **The instructions are written for the work**, in German, and say: how to read a time against today, which lookup is for which kind of question, to look again with other words when a lookup found nothing, to say plainly what was not found, to answer first and explain after, and to end without an offer of more. They are tried against the set of #198, and each sentence that stays has a question of the set it is there for.
2. **A follow-up has what the talk found.** The turns that go with a question carry what their lookups returned, shortened by rule to the room of the context (#199, requirement 4). An amount of an earlier turn's results may be named again and passes the check, with its proof and its sources.
3. **An answer in parts, where the question has parts.** The core takes from the model an answer whose parts are text, a list or a table with named columns. Every amount in every part is checked as today. The window draws a list as a list and a table as a table of the design system. A model that writes plain text is taken as one part of text. How the parts are asked of the model follows what #199 found about `format` beside tools.
4. **Part of the answer found, part not.** Where some lookups found something and the model answers that part, the answer stands and says what it did not find. `NOTHING_FOUND` is for a question no lookup found anything for. Where an amount is wrong after the correction, the sentences without a wrong amount stay and the others go, in place of the whole answer.
5. **Asking back.** The model may answer with one question to the owner and up to four choices, in place of an answer, where the question has more than one reading. A choice is answered by a click or by typing. It is one turn of the talk like any other.
6. **A question outside the archive.** Advice on taxes, investing or what to buy is refused in one sentence that says what the chat can do in its place, a question about nothing of the archive likewise. The notice of the taxes holds unchanged.
7. **How an answer reads** is set down as rules in `knowledge/decision-chat.md`: the figure asked for in the first sentence, the period always named, one answer no longer than the question needs, amounts as code wrote them, no heading over three sentences. The owner's words on the app hold for the chat too: values and short labels, no sentences that explain the app.
8. **The title of a chat** is a few words of what it is about, written by the model after the first answer and replaced by the first question where it writes none. The owner's own name of a chat stays.

## To be verified

- Whether a model with thinking on holds to a form of parts as well as with it off is not known. The set of #198 is run both ways.

## Done when

- [ ] `chat::tests` with a played model: a follow-up names an amount of the turn before and passes the check with its proof (2), a table whose one amount is wrong is corrected once and then loses that row and keeps the rest (3, 4), a question with one part found and one not keeps its answer (4), a question back with its choices is kept as a turn and answered by the next (5), advice is refused in the fixed way (6).
- [ ] A test of the window: a list and a table of an answer are drawn by the pieces of the design system, and a mark of a source stands at the row whose amount it proves.
- [ ] The set of #198 gains follow-ups over two and three turns and questions with two readings, and is run again: the table stands beside the earlier ones. The follow-ups are right more often than before, and no kind falls below the run of #200.
- [ ] A sample of 20 answers of that run is read against the rules of requirement 7, and each answer that breaks one is named with its rule. The counts stand in the issue.
- [ ] `knowledge/decision-chat.md` holds the rules of an answer and what replaced the three fixed sentences.
- [ ] `npm run check:views` passes for the chat at the four reference sizes.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- Charts inside an answer, the look of thinking and calls: #203 and #204.
- A memory across chats. Each chat knows only its own turns.
- "Gut" and "Schlecht" under an answer, left out in #90 with its reason.

## Hand-over (2026-12-09)

Paused by the owner. Branch `claude/issue-201-answers-whole-3d3a72`, commit `wip(#201)`, no check ran on it (only `cargo test --lib chat` 73 passed, `cargo test --example measure` 23 passed, clippy, typecheck, lint and `vitest src/chat src/ui` 158 passed, before the last findings).

**Done (not checked by `node scripts/check.mjs`):**
- Instructions rewritten (`src-tauri/src/chat/instructions.rs`): du, the words of time reckoned by code, advice to `ablehnen` first, look again, a follow-up keeps the period, answer first with its period, nothing not asked, lists and tables, no bold, heading or offer.
- A follow-up has what the talk found: each answer keeps its lookups (`Found`, migration 0046 `looked_up`, `choices`), a turn is told again as calls and results, an earlier amount passes the check with `Proof::step` none and its sources. `room::shorten` drops a whole turn.
- Parts: `chat/parts.rs` reads the model's Markdown into text, list and table, the kept text is written back from them. After the one correction the sentences, items and rows with a wrong amount go and `LEFT_OUT` is said, `NO_SURE_NUMBERS` only when nothing is left. `NOTHING_FOUND` only when every lookup found nothing and no earlier amount is named.
- Tools `ablehnen` (fixed `ADVICE` or `OUTSIDE`, the tax notice kept) and `rueckfrage` (2 to 4 choices, kept as a turn).
- The hint line names "Betrag des Hinweises".
- Window: `src/ui/Table.tsx` (`PlainTable`, `PlainList`), `Answer.tsx` draws the parts with the marks per item and row, choices as buttons, `panes.ts` `partsWithMarks`, tests in `talk.test.tsx` and `panes.test.ts`.
- Set: kind `zwei_lesarten`, follow-ups over three turns (`examples/measure/chat/set/talk.rs`), the judge takes `Expected::Readings` and a question back.
- Requirement 8 (title by the model) dropped on the owner's behalf: no measurement bears it out and it costs a model call per chat. Open.

**Measured so far:** corpus once, `gemma4:12b-it-qat`, think off: 53 of 53 judged right (`measurements/synthetic-chat-gemma4-12b-it-qat.json`). Not to be trusted as it stands: the three `beratung` answers are the text `ablehnen(grund='beratung')`, the model wrote the call as text and the judge counted it as a refusal. The owner's copy and thinking on were not run.

**Next, in this order:**
1. Read a text that is a call of `ablehnen` or `rueckfrage` as that call (`calls.rs`, in `talk` before `judge`), and make the judge count a text that is a bare call as no answer. Give `ablehnen` "fremd" also for the future (Rente, künftige Ausgaben).
2. `cargo fmt`, clippy, `count-code.mjs`, then run the set again on the corpus, with `--think on`, and on a copy of the owner's archive; check the asked-back count and the new chains (on the corpus the chain category or party was not made).
3. Read 20 answers against requirement 7, write the rules and the table into `knowledge/decision-chat.md`, `npm run check:views`, `README.md` of the chat, `issues/README.md`.
4. `node scripts/check.mjs`, then the pull request.
