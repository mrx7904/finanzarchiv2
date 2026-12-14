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

- [x] The table of requirement 2 stands in `knowledge/decision-chat.md` with the date, the machine, the model and the version of Ollama. ("The chat against its baseline", 2026-12-14, RTX 5080, Ollama 0.40.21, `gemma4:12b-it-qat`.)
- [x] Every question still wrong stands in the issue with its cause and where it goes.
- [x] The list of requirement 4 stands in `issues/README.md` at this block.
- [x] `knowledge/decision-chat.md` reads as one description of the chat, and the check of the links passes.
- [x] `README.md`, "Stand", says what the chat can do now.
- [x] The owner asked ten questions of their own in the installed app and said how the answers and the way to them read. The owner's words stand in `issues/README.md`, or the row says that this look is open. (Open: the row says so. No release was built or installed by the session.)
- [x] The check passes: `node scripts/check.mjs`. (1 094 files, 0 errors.)

## Settled

Worked on 2026-12-14 by one session on Opus 5.5 from `main` at `6af0876`, the owner away with a free hand. On the owner's Windows PC (RTX 5080, 16 GB) with Ollama 0.40.21, started by its app for the runs (it was not running) and closed again after them, `/api/ps` empty after each run. Every run loaded `gemma4:12b-it-qat` once for about two minutes, well within the GPU budget. The owner's archive was read only through a copy in the session's scratch folder, deleted at the end. No question, answer, name or amount of it entered the repository: its counts stand in `measurements/private/` (ignored) and in `knowledge/decision-chat.md`.

### Requirements 1 and 2: the last run, before and after

The table per kind stands in `knowledge/decision-chat.md`, "The chat against its baseline". In short: the corpus 18 → 53 of 53, the owner's copy 20 → 58 of 59, the answer after 1.49 seconds where it came after 2.03 and 2.09, the first sign after 0.68 and 0.65 where it came after 0.82. Every kind is answered right at least as often as before on both archives, and no question right before is wrong after.

**How before was asked.** A second worktree of `c6e2ece` (the merge of #198) in the session's scratch folder, never committed. The run after kept, for this once, the set it made and the archive it asked (the corpus read into its archive, the owner's copy as the measure migrates it): the set as a file of JSON with each question, its kind, what a right answer holds and the lookups it needs. In the old worktree three files changed: `examples/measure/chat/set.rs` read that file in place of making the set, `examples/measure/chat/judge.rs` was today's judge, and `measure_chat` opened the given archive read-only without migrating it. So before and after asked the same questions of the same archives on the same day and were judged by the same rules. The chat of `c6e2ece` read today's schema without a failure of the archive: its errors are those of the model, as in the baseline. On the 44 questions the baseline of 2026-12-09 asked, it gave 14 of 44 on both archives, the baseline's count.

**What the chat before could not do.** Every question was asked of it; none could be left out. What it lacks, it answered without: it has ten lookups and no `vergleich`, `verlauf`, `groesste`, `rechnen`, `sparhinweise` or `umbuchungen`, no lookup of a month of a category or of one payslip, no tool `ablehnen` or `rueckfrage`, and a follow-up that sees only the words of the answer before. Its run is kept as `measurements/synthetic-chat-gemma4-12b-it-qat-c6e2ece.json`. Its first sign is its first finished lookup, the only sign it gave.

**A fault of the measure, fixed.** Since #204 the chat tells `ChatLoading` before the model is asked where the model is not in memory, and the model of the measure never says it is, so the first sign was taken at once (0.00001 seconds in the first run). The first sign is the model's now: `Loading` does not count. Test: `chat::tests::the_first_sign_is_the_models_and_not_the_loading_the_chat_tells_before_it` of the example `measure`, which fails without the fix. The corpus was asked again for its seconds.

### Requirement 3: every question still wrong, read

On the corpus none. On the owner's copy two in the first run, read in a run of their two chains alone whose answers went to the scratch folder and nowhere else:

- **`zwei_lesarten.kategorie_oder_partei`**, a word that names a category and a party, asked for the year. The model called `kategorie` alone and answered with the category, as in #201 and #202 and with every model #202 measured. Neither the lookup nor the instructions told it that a party has the same words, and no model calls `rueckfrage`. **Fixed here:** `kategorie` names the parties of the period whose name holds the same words, with the call to look them up too and name both. Tried first as a bare line ("Auch Partner heißen so: …"), which the model passed over; with the call it looked up `partei` and named both readings. The window shows only the first line of a lookup, so the owner does not read it in the step. Test: `chat::lookups::tests::readings::a_category_whose_words_also_name_a_party_of_the_period_says_so`, which fails without the fix. The whole set again with it: the corpus 53 of 53, the owner's copy 58 of 59, no question fell, this question right, its follow-up right.
- **`nachfrage.davon_kategorie`**, "and how much of it for <category>?" after the spending of a month. The model looked the category up for the whole year, word by word, and named the year's figure: it did not carry the month of the question before into its call, though the instructions say a follow-up keeps the period. Asked alone the same chain was right, with the month carried on the third call, so the model does it sometimes. Not fixed here: carrying the period of a turn into the next by code, or telling it per turn, changes how a follow-up is asked, which is more than a small fix and owes its own measurement. **An issue of its own** (below).

### Requirement 4: what the block promised against what it did

It stands at the block in `issues/README.md`.

### Requirements 5 and 6: the decisions whole, and the gate

`knowledge/decision-chat.md` is written anew as one description of the chat as it is: how the model is asked, what Ollama was found to do, what the model is told, the lookups, the rules of an answer, what a chat keeps and tells the window, how it is measured, the last run against its baseline, the gate and what is open. What held only for a time went (the ten lookups of #42, the forced schema, `MAX_LOOKUPS` 13, the context 16 384, the tables of each run of #199 to #201); the git history of the file keeps it. `knowledge/decision-model.md` keeps the model of the chat and names the last run. `spec/concept.md` gained the principle "The chat answers from the archive" and, out of scope, advice on money of any kind. `knowledge/decision-views.md` points at the new section.

The gate stands in `knowledge/decision-chat.md`, "The gate": what owes a run, the whole set on both archives on the owner's PC, a question fallen only when wrong in two whole runs, on the corpus none fallen, on the owner's copy at most one fewer right and no kind more than one lower, under 3.5 seconds, and the bar replaced only by a run nowhere below it. Weighed with a second opinion (Fable 5.2), which turned the draft's retest of a question alone into a second whole run and stopped the bar from sinking one at a time.

### Requirement 7: the Mac

It stands at the block in `issues/README.md`: nothing of the block was seen on the Mac.

### Beside it: the two leftovers of #197

- The role of a message of the chat crosses as `ChatRole` ("owner", "archive"), stored and sent as before, no migration. Test: `chat::tests::answers::the_role_of_a_message_crosses_the_border_as_the_word_it_is_stored_as`. `src/bindings.ts` regenerated; two objects of `src/chat/way.test.tsx` write the role `as const`.
- The copy of `ready` in `src-tauri/src/chat/tests.rs` went: the chat tests take `testing::ready_at`.
- `src-tauri/src/chat/lookups/tests.rs` stood at 1 020 lines with the new test, over the bound of a file, so the test of two readings is a file of its own, `lookups/tests/readings.rs`.

### Decided on the owner's behalf

- Before was asked the whole set of today, not only the questions added since #198, so every row compares the same questions on the same day.
- The line of `kategorie` that names the parties of the same words, with its call to look them up and name both.
- The bound of the gate.
- No release was built or installed: the owner's ten questions in the installed app stay open.

### What needs an issue of its own

- A follow-up keeps the period of the question before in its lookups (`nachfrage.davon_kategorie` on the owner's copy).
- The readers' run gave `payslip.netto` 0 of 12, against 12 at #14, already on `main` before #199 (`issues/199-model-thinks-and-calls.md`, "Left open").
- No model asks back (`rueckfrage`): whether the chat should ask back where it cannot tell the reading, and how.
- The Mac: the set with `gemma4:e2b-it-qat` there, and the window of the way to an answer seen there.

## Out of scope

- New lookups and new forms of an answer beyond a small fix with its test: an issue of its own.
- The model that reads the documents.
