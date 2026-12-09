# #198 The chat is measured by a fixed set of questions

**Goal:** One command asks the chat a fixed set of questions whose right answer the core knows, on the generated corpus and on a copy of the owner's archive, and its first run with the chat as it stands is the baseline every later issue of this block is held against.
**Requirements**: FA-101 · **Depends on**: none

At the owner's word on 2026-12-08: "Ich möchte, dass dieser qualitativere Antworten liefert, dass der Denk- und Toolaufrufsprozess klarer und besser dargestellt wird, und dass die Modelle generell schlauer werden. Führe eine Analyse durch und erstelle danach die Issues auf main. Nichts implementieren." Better can only be said against a number, so the number comes first.

## What stands today (read on 2026-12-08, `main` at 0.9.1)

How the chat works, from `src-tauri/src/chat.rs`, `chat/lookups.rs`, `ollama.rs`, `commands/chat.rs` and `src/chat/`:

1. **The model answers one JSON object per round** (`chat::schema`): `action` "lookup" or "answer", `tool`, `year`, `month`, `query`, `text`. It is no tool call of the model's own, the schema is forced by `format`. A reply that is no such object ends the question with an error (`ask_step`, `ModelError::BadAnswer`), without a second try.
2. **Thinking is switched off and nothing is streamed.** `Ollama::chat` sends `"think": false` and `"stream": false` for every question, the chat included, since the client is the one of the readers.
3. **No context length is set.** The request carries no `num_ctx`. Ollama then takes its default, which is 4k tokens below 24 GiB of VRAM (`https://docs.ollama.com/context-length`, read on 2026-12-08). The owner's Windows PC has 16 GB. The instructions, up to six turns of history and the lines of up to four lookups go into that room. Whether a prompt of the chat was ever cut is not known: nothing counts its tokens.
4. **At most four lookups, one after the other** (`MAX_LOOKUPS`), each with at most three words of a query (`MAX_WORDS_OF_A_QUERY`), matched as parts of a text.
5. **The model may not reckon** ("rechne nicht selbst"), and no lookup reckons for it. A question that needs a difference, a share, a mean or the larger of two years has no way to a checked number.
6. **The ten lookups return totals and short lists**: ten bookings at most, eight documents at most, five categories of a year. None returns the months of a category, two periods side by side, the largest spendings, the values or the text of one document, the hints or a depot.
7. **A follow-up sees only words.** The history is the question and the text of the answer (`Turn`), never what the lookups returned.
8. **One model for everything.** The chat asks the model that reads the documents (`model.name`, `gemma4:12b-it-qat` on the Windows PC). It was chosen by how it reads fields (`knowledge/decision-model.md`), never by how it answers questions.
9. **The window shows a spinner and then the whole answer.** While the model works the lookups appear one by one ("Schritte bisher"). The line above an answer says "Im Archiv nachgeschlagen · n Schritte · x s", and its seconds are the time of the lookups in SQLite only (`StepRun.ms` starts after the model answered), so the minute the model took shows as a tenth of a second. A step shows the first line of what it found. The answer is plain text, no list and no table. A question cannot be stopped.
10. **The chat was never measured.** `examples/measure/` with `--reader chat` asks ten questions and counts the answers that name the right amount. `knowledge/decision-chat.md` says "Not run yet", `issues/README.md` carries #42 as "built, measurement open".

What the model could do and is not asked for, read from Ollama 0.40.16 on the owner's Windows PC on 2026-12-08 (`POST /api/show`, no model loaded): all five installed models (`gemma4:12b-it-qat`, `qwen3.5:9b`, `qwen3.5:9b-q8_0`, `qwen3.5:4b`, `mimo-v2.6:9b`) name the capabilities `tools` and `thinking` and a context length of 262 144.

## Required

1. **A set of questions with their truth.** At least 40 questions in German, as an owner asks them, each with what a right answer holds, computed by the core on the same archive and never written by hand. They cover, each with several questions:
   - one figure of a year or a month (what the ten questions of today ask)
   - a comparison of two periods and a difference or a share
   - a course over months ("in welchem Monat am meisten")
   - a party named loosely, a category named by another word than its name
   - a document and what stands in it
   - a follow-up that leans on the answer before it ("Und 2025?", "Und davon nur Lebensmittel?")
   - a question the archive cannot answer, and one that asks for advice the chat must refuse
   - a question that needs more than one lookup
2. **What is counted per question:** right or wrong, and why wrong (no answer, a wrong figure, a fixed sentence in place of an answer, an error), the lookups asked and whether they were the ones needed, the rounds with the model, the seconds until the first sign and until the answer, and the tokens of the prompt and of the answer as Ollama reports them (`prompt_eval_count`, `eval_count`) beside the context length the model ran with.
3. **Two archives.** The generated corpus read into an archive of its own, so the measurement can stand in the public repository and run on any machine with a model, and a copy of the owner's archive with counts only under `measurements/private/` (`knowledge/decision-corpus.md`, `knowledge/decision-public-repository.md`).
4. **A run without a model proves the command.** With a model that plays given steps, as `chat::tests` has it, the command counts a right answer as right and each kind of wrong answer as its kind.
5. **The baseline.** One run with the chat as it stands and `gemma4:12b-it-qat`, on both archives. Its table stands in `knowledge/decision-chat.md` with the date, the machine and the version of Ollama, and names the kinds of questions that fail whole.
6. **What the baseline says of point 3 above** stands beside it: the largest prompt in tokens against the context length it had.

## To be verified

- Whether Ollama cuts a prompt longer than the context without a word, and at which end, is not confirmed (the page on the context length says only the default). The baseline settles it by the counts of requirement 2 and one question made long on purpose.

## How it is worked

- **On a machine with Ollama.** Requirements 1 to 4 need no model and can be worked anywhere. The baseline needs the owner's Windows PC with Ollama running. A session without Ollama builds 1 to 4, leaves the baseline open and says so in `issues/README.md`.
- **The owner's GPU budget holds** (`knowledge/decision-model.md`): a run stays under 15 minutes per model and unloads the model afterwards (`keep_alive` 0, checked with `/api/ps`).
- **The tests run once**, at the end, as in the block before (`issues/173-clean-code-rules.md`, "How it is worked").

## Done when

- [x] `npm run measure -- --reader chat` asks the set of requirement 1 and writes the counts of requirement 2, for the corpus into `measurements/` and for a copy of the owner's archive into `measurements/private/`.
- [x] A test with a played model: a right answer, a wrong figure, a fixed sentence and an error are each counted as what they are.
- [x] Every expected value of the set comes from a read of the core. No amount stands as a literal in the set.
- [x] The baseline of `gemma4:12b-it-qat` stands in `knowledge/decision-chat.md`: right of asked per kind of question, the mean seconds, the largest prompt in tokens.
- [x] `issues/README.md` no longer carries #42 as "measurement open", or says what is still open.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

**Result (2026-12-09).** 44 questions in ten kinds, made of the archive that is asked. Baseline with `gemma4:12b-it-qat` on Ollama 0.40.16: 14 of 44 right on the corpus and on the owner's copy, mean 1.7 s, largest prompt 6 931 tokens of a context of 65 536 that the app of Ollama sets. `verlauf`, `lose_benannt`, `dokument` and `mehrere_abfragen` fail whole. "To be verified" is settled: with a context of 4 096 Ollama cuts a long prompt without an error and keeps its first 5 tokens and its end. The table and what it shows stand in `knowledge/decision-chat.md`, "The chat measured". Decided on the owner's behalf: how an answer is judged (a month only alone, advice refused by an answer without an amount, `NOTHING_FOUND` for advice a fixed sentence), and that the owner's copy keeps counts only, no question, step or answer.

## Out of scope

- Changing how the chat asks the model: #199.
- New lookups: #200.
- Another model: #202.
