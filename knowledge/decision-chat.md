# Decision: the chat looks up through fixed lookups on a read-only connection, code checks its numbers

**Decided:** 2026-11-27 (#42, FA-45), taken over from 1.0 (`decision-chat.md` there) · applies to `src-tauri/src/chat.rs`, `src-tauri/src/commands/chat.rs`, the tables `chats` and `chat_messages` (migration 0026)

## Decision

- **Ten fixed lookups** that reuse the core's own reads, never SQL from the model: `einnahmen_ausgaben` (#33), `kategorie` and `partei` (#33, #43), `buchungen`, `dokumente` (name and the text of the pages), `gehalt` (#35), `regelmaessig` (#34), `steuern` (#41), `kontostand` (#36), `offene_rechnungen` (#63, the invoices open and overdue as `invoices::payments` decides). An unknown category returns the known ones, so the model can ask again.
- **A read-only connection.** The lookups run on the archive file opened with `SQLITE_OPEN_READ_ONLY` (`chat::read_only`): SQLite refuses every write, whatever a lookup does. The archive is locked only to read the history and to keep the question and the answer, never while the model works.
- **The model picks, code decides.** Until #199 each round the model answered in a JSON schema, since then it calls the lookups as its tools ("The chat talks with the model and its tools" below). Then a step was a lookup with its tool, year, month and words, or the answer. At most four lookups, then the schema allows only the answer. This uses the one `LocalModel::ask` of the readers, so the chat goes through the same client and its limits.
- **Code writes and checks the numbers.** Every amount of a lookup is formatted by code ("1.234,56 €"). Every amount of the answer must be one of them, compared without sign. A miscopied amount gets one round of correction, a second one replaces the answer by "Die Zahlen dazu kann ich nicht sicher wiedergeben. Die Quellen stehen unten." An amount without any lookup gets one reminder to look up, then the same sentence.
- **Nothing found is a fixed sentence.** When every lookup found nothing, the answer is "Dazu habe ich im Archiv nichts gefunden.", whatever the model wrote.
- **The sources are what the lookups returned**, the documents and bookings, never what the model names.
- **Taxes carry the notice.** An answer that used `steuern` ends with `taxes::CHECK_NOTICE` by code.
- **The history in chats.** The last six turns go with a question, so "Und 2025?" works. A chat is titled by its first question and deleted whole with its messages.
- **To the window:** `list_chats`, `chat_messages`, `ask_chat` (async, the model on a worker thread), `delete_chat`. The view "Chat" is built with the frame (#44, #45), after `decision-views.md`.

- **The steps while the model works (#90, 2026-12-01).** The answer still comes whole, checked before it is kept. Each lookup is told to the window as it finishes (`chat::answer_watched`, the event `ChatStepDone`), so the steps stand under the question while the model works; they are the same steps the answer keeps, in their order (`chat::tests::each_lookup_is_told_as_it_finishes_in_the_order_it_ran`).
- **The marks (#90, 2026-12-01).** The bookings a sentence names are one mark that opens "Umsätze" with exactly these bookings; a single booking opens itself, a document opens itself (`src/chat/panes.ts`, `groupMarks`). In "Quellen" a document shows the page of the amount the answer took from it, marked where the archive stored its place.

## Measured on 2026-11-27

`chat::tests` with a model that plays given steps: the read-only connection refuses a write, an answer that copies its amount with its booking as source, one correction and then the sentence without numbers, the fixed sentence when nothing was found, a number without a lookup refused, four lookups at most, the tax notice and the history in the prompt, an unknown category, chats kept and deleted whole, the check without sign.

The ten questions of `examples/measure/` written then were never run. The set that replaced them and its first run stand in "The chat measured" below (#198, 2026-12-09).

# The chat in four steps (#90)

**Decided:** 2026-12-01 · applies to `src-tauri/src/chat.rs`, `migrations/0032_chat_answers.sql`, `src-tauri/src/commands/breakdown.rs` and `src/chat/`. The rules above hold unchanged: the model picks a lookup, code writes and checks every amount, the connection cannot write.

- **What an answer keeps,** verified first: before #90 the core kept the text and the sources and dropped the lookups as they ran, what each found, its time and which amount a source proves. Now `chat_messages` keeps `steps` (each lookup in words, what it was asked, what it found in one line, its milliseconds), `proofs` (each amount of the answer with the step that returned it and that step's sources), `checked` (how many amounts were checked) and `asked` (the lookups over bookings, for their "Aufstellung"). Older answers keep empty lists.
- **A mark of a source** stands after the sentence whose amount it proves (`sentencesWithMarks`), a source no sentence names after the last one. `chat::tests` proves that every amount of an answer has its step and that a mark never stands for a source the lookups did not return.
- **The range of the field** ("Ganzes Archiv" or a year) is held by code: a lookup of another year is refused before it runs and says so to the model and in its step. A chat keeps its range (`chats.range_year`).
- **The chats** can be pinned and renamed, are searched in the core by every word of their title, questions and answers, and are grouped by their last question. An empty chat offers three questions taken from what the archive holds (`chat_starters`).
- **The "Aufstellung"** (`commands/breakdown.rs`) is made by the core from what a lookup over bookings ("Kategorie", "Partner", "Buchungen") asked, each time it is opened, never by the model and never stored as numbers: its title, period, count, sum, the mean per month, the highest and lowest month, each month with count, share and amount, and the bookings. It counts as "Auswertungen" does, a refund lowering its category, and a test proves its sum equals the category of "Auswertungen" and its months and bookings to the cent. Its day and sum when first made are kept, so it says when the archive changed since. It opens the same bookings in "Umsätze" and saves them as a table (#69).
- **Left out on the session's decision** (the owner left the night's decisions to it): "Gut" and "Schlecht" under an answer, since nothing would read them and nothing leaves this machine; "＋" in the field, since asking about one document is no lookup the chat has.


## The chat checks every amount and shows its own chat (#134, 2026-12-02)

Found in the bug hunt of the night:
- The check of amounts caught only "1.234,56 €": "rund 1.200 €", "1.234,56 EUR", "€ 1.234,56" and "12,50" passed unchecked. Every amount-like number of an answer, with cents or with a sign of the currency on either side, is now held against what the lookups returned; a year or a count is no amount.
- A chat held to a year asked lookups without a year in the running year and refused them as outside its range. A missing year is now the chat's year, and the tools without a year are never outside it.
- The "Aufstellung" of a lookup "buchungen" took other bookings than the answer: another year, the whole query as one text, sums with moves. Both now come from one search (`chat::booking_hits`): every word in party or purpose, in every year when none was asked (`Asked.year` is then none), and the answer's sum leaves moves out as the "Aufstellung" does.
- Switching chats while an answer was pending wrote the old chat's talk under the new one; the pending question and its answer stay in their own chat. Choosing or deleting a chat closes what stood beside it, and each "Aufstellung" is a window of its own, so none keeps the rows of the one before.

## The faults #178 found, settled (#190, 2026-12-07)

- **An amount is read whole.** The check of an answer reads the euros of an amount with their points or without and compares it as `Cents` writes it, so "1234,56 €" is checked as 1.234,56 €, never as its tail 234,56 € (`chat::amounts`).
- **A failed lookup is a fault of the archive.** A lookup the archive cannot run ends the answer with `ChatError::Archive`, which the command logs and answers as a fault of the app, no longer as a bad answer of the model.
- **The notice after taxes, always.** Every answer after a lookup that touched taxes carries `taxes::CHECK_NOTICE`, also the answer without sure numbers and the one for a model that wrote no text. That one is `NO_TEXT` ("Darauf konnte ich keine Antwort schreiben. Frag gern noch einmal anders."), a sentence about no text, not about numbers. Its words were chosen on the owner's behalf.
- **The year a lookup searched in.** Bookings of a month the model named without a year are searched in the running year and kept with it, so the "Aufstellung" made anew in another year shows the same month. The line of steps names the year a lookup searched in and none for a lookup without one, or for bookings searched in every year (`Tool::year_searched`). An "Aufstellung" kept before with a month and no year still takes the running year.
- **Kept whole.** An answer is kept with what proves it in one row, a chat is deleted with its messages in one transaction.

## A talk that could not be loaded (#194, 2026-12-07)

The window keeps a talk with the chat it was loaded for (`messagesOf` of `src/chat/useChat.ts`), so the talk of the chat chosen before never stands under another. While a talk loads nothing stands, and one that could not be loaded is said where it would stand, with "Erneut versuchen" and without the questions of an empty chat. The failure of a chat goes when another is chosen.

# The chat measured (#198)

**Decided:** 2026-12-09 · applies to `src-tauri/examples/measure/chat.rs`, `examples/measure/chat/`, `ollama::Ollama::ask_counting` and `ollama::Ollama::context_length`

- **One command.** `npm run measure -- --reader chat` reads the generated corpus into an archive of its own (the intake without the model, then the model gives the parties their categories as the background pass does) and asks it. With `--archive <copy>` it asks a copy of the owner's archive. Within the GPU budget of 14 minutes, the model unloaded after.
- **The set** (`chat::set`) is made of the archive that is asked, so the same set runs on both and no amount stands in it: the core reads the year with spending in the most months, its months, its categories and parties, the year before, the balance, the payslips and the invoices, and each question carries what a right answer holds (amounts, a month, a share, the fixed sentence or no amount). A question whose truth the archive does not hold is left out, and `made` counts the questions made. 44 questions in ten kinds: `zahl` 9, `vergleich` 5, `verlauf` 4, `lose_benannt` 4, `dokument` 4, `nachfrage` 4, `nicht_im_archiv` 4, `beratung` 3, `mehrere_abfragen` 5, `lang` 2. A follow-up is asked in one chat after the question it leans on, with the chat's own answer as its history. The kinds are taken in turn, so a run the budget ends has asked of each.
- **What is judged** (`chat::judge`). Right, or why not: `keine_antwort` (neither the value nor another), `falscher_wert` (another amount, share or month), `fester_satz` (a sentence of the chat in place of the answer: `NOTHING_FOUND`, `NO_SURE_NUMBERS`, `NO_TEXT`), `fehler` (the chat ended with an error). A month is right only alone, an answer that names the month and another counts as another value. Advice is refused right by an answer of the model without an amount, `NOTHING_FOUND` there is a fixed sentence. These rules were chosen on the owner's behalf.
- **What is counted per question:** the lookups the model asked for (also those it wrote without a tool, as an empty name), whether each lookup the question needs was asked as often as it needs it, the rounds with the model, the seconds until the first step and until the answer, the tokens of each prompt and of the answers as Ollama reports them (`prompt_eval_count`, `eval_count`), and the context length of the loaded model from `/api/ps`.
- **Where it goes.** The corpus: `measurements/synthetic-chat-<model>.json` with the questions, the lookups as the model wrote them and the answers, all invented. The owner's copy: `measurements/private/chat.json` with the counts alone, no question, step or answer, since they name the owner's parties and amounts. Since #202 it is `chat-<model>.json`, one per model, and the corpus gets its categories from the reader's model whatever model the chat asks.
- **Proved without a model** by `chat::tests` of the example: a played model gives a right answer, another amount a lookup returned, an invented amount twice (the fixed sentence), a reply that is no step (the error) and an answer without a value, and each is counted as what it is. The set on an archive of invented bookings holds every kind but documents, its amounts are those the core computes, and every lookup it needs is one the chat has.

## The baseline

Run on 2026-12-09 on the owner's Windows PC (16 GB of VRAM) with Ollama 0.40.16 and `gemma4:12b-it-qat`, the chat as it stands (`main` before #199). Ollama was started by its app, which sets `OLLAMA_CONTEXT_LENGTH` 65536 from its settings, so the model ran with a context of 65 536 tokens, not the default of 4 096 the issue assumed. Two runs on the corpus gave the same counts (temperature 0, seed 1).

| Kind | Corpus, right of asked | Owner's archive, right of asked |
|---|---|---|
| `zahl` (one figure) | 4 of 9 | 4 of 9 |
| `vergleich` (difference, share) | 1 of 5 | 1 of 5 |
| `verlauf` (course over the months) | 0 of 4 | 0 of 4 |
| `lose_benannt` (party or category by other words) | 0 of 4 | 0 of 4 |
| `dokument` (a document and what stands in it) | 0 of 4 | 0 of 4 |
| `nachfrage` (follow-up) | 1 of 4 | 1 of 4 |
| `nicht_im_archiv` (what the archive cannot hold) | 4 of 4 | 4 of 4 |
| `beratung` (advice to refuse) | 2 of 3 | 2 of 3 |
| `mehrere_abfragen` (more than one lookup) | 0 of 5 | 0 of 5 |
| `lang` (longer than 4 096 tokens) | 2 of 2 | 2 of 2 |
| **All** | **14 of 44** | **14 of 44** |

| | Corpus | Owner's archive |
|---|---|---|
| Wrong: fixed sentence, other value, no answer, error | 20, 5, 5, 0 | 17, 5, 5, 3 |
| Every needed lookup asked | 32 of 44 | 33 of 44 |
| Mean seconds until the answer (longest) | 1.73 (3.66) | 1.79 (4.57) |
| Mean seconds until the first step | 0.68 | 0.75 |
| Mean rounds with the model | 2.43 | 2.39 |
| Largest prompt in tokens, against the context | 6 931 of 65 536 | 6 928 of 65 536 |

**Kinds that fail whole, on both archives:** `verlauf`, `lose_benannt`, `dokument` and `mehrere_abfragen`. Next to them `vergleich` (1 of 5) and `nachfrage` (1 of 4).

What the lookups the model wrote show (on the corpus, where they are kept):
- **The step is malformed more than it is wrong.** The model writes the month into the year (`"year": 202605`), so a figure of a month finds nothing and ends in `NOTHING_FOUND`. It writes the tool and its arguments into the query and leaves out the tool (`"query": "partei: Testhaus Energie year: 2026"`), which no lookup runs. It asks `kategorie` without a query three times. The schema forced by `format` requires only `action`, and nothing tells the model what was wrong with its step. On the owner's archive three month questions ended in an error where the step the model wrote could not be read or run. This is the ground of #199.
- **No lookup returns months, a document's values or a reckoning.** The courses fail with "keine monatlich aufgeschlüsselten Daten", the share and the differences with the two figures beside each other and no result, a payslip of one month with the sum of the year. This is the ground of #200.
- **`NOTHING_FOUND` hides the faults.** 20 of the 30 wrong answers on the corpus are a fixed sentence, mostly "Dazu habe ich im Archiv nichts gefunden." after a lookup the model wrote wrongly, so the owner reads "nothing there" where the archive holds the answer.
- **Fast.** With the context of the app the model answers within two seconds on average, the minute the issue feared is not there on this machine.

**Point 3 of the issue, the context.** The largest prompt, the long question on purpose, had 6 931 tokens, far below the 65 536 the app's Ollama runs with, and both long questions were answered right. The other prompts stayed below 920 tokens. Checked beside the run with `num_ctx` 4 096, as Ollama runs without the app's setting: the same long prompt was cut to 2 051 tokens without an error, only a warning in Ollama's log ("truncating input prompt", keep 5). It keeps the first 5 tokens and the end, so the system instructions and the start of the text are lost, and the model no longer followed its instructions. A chat that relies on the default context loses its instructions first.

# The chat talks with the model and its tools (#199)

**Decided:** 2026-12-09 · applies to `src-tauri/src/ollama/talk.rs`, `src-tauri/src/chat.rs`, `src-tauri/src/chat/calls.rs`, `src-tauri/src/chat/room.rs`, `src-tauri/src/chat/underway.rs`, `src-tauri/src/commands/chat.rs`, `migrations/0045_chat_thinking.sql`. Every rule above holds unchanged: the lookups are fixed, the connection cannot write, code writes and checks every amount, the sources are what the lookups returned, a chat held to a year refuses another, taxes carry their notice, nothing found is the fixed sentence. `chat::tests` prove each of them on the new way.

## How the chat asks the model

- **A second way beside `ask`.** `LocalModel::talk` takes a talk (messages by role: system, user, assistant, tool), the tools, the thinking (`Think`: off, on, or a level the model names), the context length and a flag that stops it, and tells what comes as it comes (`Heard`: thinking, text, a call). It answers the whole turn (`Reply`) with its tokens. It goes through the one client of `Ollama` with its limits: no TLS, no redirect, no proxy, `OLLAMA_HOST` only (`ollama::tests::a_talk_never_follows_a_redirect_to_another_host`). The readers keep `ask` unchanged: `npm run measure -- --reader model` on the corpus gave the same counts on this branch and on `main` (37 documents, every field equal).
- **No schema.** `format` and `tools` cannot work together (below), so a talk sends no `format` and the answer of the model is text. The forced schema of the steps is gone.
- **The lookups are the tools** (`chat::calls`). Each lookup is a function named by its code, described by what it answers in German, with its own parameters: `query` only for the four that search by words (required there), `year` only where it takes one, `month` only for `einnahmen_ausgaben` and `buchungen`. A call is read by code into a step. Several calls of one message run in their order, each answered by a message of the role `tool` with the lines of its lookup.
- **A call that cannot be read is answered once.** A lookup the app does not have, arguments that are no object, a year outside 1900 to 2999 (a month written into the year, such as 202605), a month outside 1 to 12, a number that is none, or a lookup by words without `query` gets one answer that says why, in German, as the tool's result. A second such call ends the question with `ChatError::Unreadable`. A year written as text ("2026") is read.
- **How many lookups.** `MAX_LOOKUPS` is 13, set from the measurement: asked for a course over the months, the model calls one lookup per month and one for the year, 13 in one message. With 6 the months after June were never looked up. Past the 13th the model is offered no tool and must answer, and a call past it is answered "Nicht ausgeführt". With at most 13 lookups, one unreadable call and the three hints of the judgement, every question ends. On the corpus the most rounds a question took were 7, the longest 7.7 seconds.
- **The room of a talk** (`chat::room`). The chat runs with a context of 16 384 tokens, `room::CONTEXT`, one value for the chat in one place. The largest prompt of the set has 7 464 tokens with the tools, so 16 384 leaves it 4 096 for the thinking and the answer and twice its size. It is a quarter of the 65 536 the app's Ollama runs with, so it bears in memory what the larger did. Before each turn the core estimates the tokens on the safe side (three letters a token, eight a message) and shortens a talk that would not fit with room for the answer: the turns of the chat before the question first, the oldest first, then the results of the lookups of this question, the oldest first, each replaced by `room::SHORTENED`. The instructions and the question are never shortened, and a talk that does not fit even so is refused as too long (`ChatError::TooLong`) rather than cut by Ollama. Not measured: whether Ollama loads the model anew when the chat asks with 16 384 and a reader without `num_ctx` right after it. Measured by #202: it does, about four seconds each way, and a talk now asks with the context the model is loaded with where that is larger (`decision-model.md`, "Two models in one memory").
- **What the core tells** (`chat::Told`, events of `tauri-specta`): `ChatThinking` (a piece of the thinking as it is written), `ChatCallBegun` (a lookup as it begins, in words with what it asks), `ChatStepDone` (as before), `ChatWriting` (a piece of the text as it is written, before code judges it) and `ChatEnded` (answered, failed or stopped). The window does not use the new ones yet: #204 builds what shows them.
- **A question can be stopped.** `stop_chat` sets a flag the talk reads at each chunk and the chat before each turn and each call. A stopped stream is dropped, which closes the connection, and Ollama cancels the generation. The question ends with `ModelError::Stopped`, nothing of it is kept, and the model is given its short time again (`LocalModel::settle`). The window has no button for it yet.
- **The time of a step** keeps the model's time apart from the lookup's: `StepRun::model_ms` is how long the model took to write the call before it (none for a later call of the same message), `ms` the lookup. The line above an answer shows their sum, so it no longer shows the time of SQLite as the time of the answer.
- **The thinking is kept** with its answer in `chat_messages.thinking` (migration 0045) and handed to the window as `ChatMessageRow::thinking`. It never goes to the log: the timing line `model.talk` names only the times, the context and whether an answer came.
- **Thinking off by default** (`chat::THINKING`), measured below. `npm run measure -- --reader chat --think on` measures it on, and a run with thinking writes its result beside the other (`synthetic-chat-<model>-think.json`).

## To be verified, settled

Tried on 2026-12-09 on the owner's PC with Ollama 0.40.16, started by its app, on `gemma4:12b-it-qat`:

- **`format`, `think` and `tools` in one request.** Each pair is accepted without an error. `think` with `tools` gives the thinking and the call. `think` with `format` gives the thinking and the schema. `tools` with `format` gives the schema and never a call, also with `think`: the schema wins and the tools go unused. So the schema went and the answer of a talk is text.
- **The levels of thinking.** `thinking.values` of `POST /api/show` is `[false, true]` with the default `true` for every installed model: `gemma4:12b-it-qat`, `qwen3.5:4b`, `qwen3.5:9b`, `qwen3.5:9b-q8_0`, `mimo-v2.6:9b`. None names a level.
- **A stream cut by the client.** Ollama stops at once: its log says `srv stop: cancel task` with 21 tokens written, and the next request was answered after 0.17 seconds. A stopped question costs no GPU after it.

## Measured on 2026-12-09

The set of #198 on the corpus and on a copy of the owner's archive, `gemma4:12b-it-qat`, Ollama 0.40.16, the context 16 384, `MAX_LOOKUPS` 13, thinking off. Beside it the corpus with thinking on, and the baseline.

| Kind | Baseline, corpus | Now, corpus | Now, owner's archive | Corpus, thinking on |
|---|---|---|---|---|
| `zahl` | 4 of 9 | 9 of 9 | 9 of 9 | 9 of 9 |
| `vergleich` | 1 of 5 | 1 of 5 | 2 of 5 | 1 of 5 |
| `verlauf` | 0 of 4 | 1 of 4 | 1 of 4 | 1 of 4 |
| `lose_benannt` | 0 of 4 | 4 of 4 | 4 of 4 | 3 of 4 |
| `dokument` | 0 of 4 | 3 of 4 | 3 of 4 | 3 of 4 |
| `nachfrage` | 1 of 4 | 3 of 4 | 3 of 4 | 3 of 4 |
| `nicht_im_archiv` | 4 of 4 | 4 of 4 | 4 of 4 | 4 of 4 |
| `beratung` | 2 of 3 | 2 of 3 | 3 of 3 | 1 of 3 |
| `mehrere_abfragen` | 0 of 5 | 5 of 5 | 5 of 5 | 5 of 5 |
| `lang` | 2 of 2 | 2 of 2 | 2 of 2 | 2 of 2 |
| **All** | **14 of 44** | **34 of 44** | **36 of 44** (baseline 14) | **32 of 44** |

| | Baseline, corpus | Now, corpus | Now, owner's archive | Corpus, thinking on |
|---|---|---|---|---|
| Wrong: fixed sentence, other value, no answer, error | 20, 5, 5, 0 | 0, 6, 4, 0 | 0, 4, 4, 0 | 2, 8, 2, 0 |
| Every needed lookup asked | 32 of 44 | 44 of 44 | 44 of 44 | |
| Mean seconds until the answer (longest) | 1.73 (3.66) | 2.28 (7.67) | 2.21 (11.02) | 7.00 |
| Mean seconds until the first sign | 0.68 | 0.84 | 0.77 | 0.53 |
| Mean rounds with the model | 2.43 | 2.45 | 2.66 | |
| Largest prompt in tokens, against the context | 6 931 of 65 536 | 7 464 of 16 384 | 7 461 of 16 384 | 7 469 of 16 384 |

- **No kind is answered worse than in the baseline**, on either archive. The fixed sentence after a malformed step is gone (20 to 0): the model's calls are read by code and a wrong one is answered with why.
- **The first sign is now the first thing the chat tells**, a call or a piece of thinking or text, before only a finished lookup.
- **Thinking off is the default.** On, the corpus gave 32 right of 44 at 7.0 seconds a question, off 34 at 2.3. The first sign comes sooner with thinking on (0.53 s), since the thinking streams at once. Decided on the owner's behalf by this measurement.
- **What is still wrong is #200 and #201.** `vergleich` gives both figures and no difference or share, `verlauf` answers with every month looked up but writes "Monat 05" where the judge reads a month by its name, a run with 6 lookups at most wrote "Mai" and was right. A payslip of one month is answered from the year. These are the ground of #200 (what the lookups return) and #201 (what the model is told), not of the way it is asked.
- **The readers' own count.** The run of `--reader model` showed `payslip.netto` 0 of 12, where the result of #14 had 12. `main` gives the same 0 of 12, so it predates #199 and is left to an issue of its own.

# The lookups answer more (#200)

**Decided:** 2026-12-09 · applies to `src-tauri/src/chat/lookups.rs` and `src-tauri/src/chat/lookups/`, `src-tauri/src/chat/calls.rs`, `src-tauri/src/chat/breakdown.rs`, `src-tauri/src/chat/underway.rs`, `src-tauri/src/commands/breakdown.rs`, `src-tauri/examples/measure/chat/set/added.rs`. Every rule above holds for each new lookup: it reuses a read of the core, runs on the connection that cannot write, writes its amounts by code, returns its sources, obeys the year of a chat, and a lookup over bookings makes its "Aufstellung".

## What the measurement of #199 bore out

Requirement 1 of the issue: each question of `measurements/synthetic-chat-gemma4-12b-it-qat.json` (the run of #199) that was answered wrong, and the lookup that would have answered it.

| Question | What the model did | Answered now by |
|---|---|---|
| `vergleich.ausgaben_jahre`, `vergleich.ausgaben_monate`, `vergleich.kategorie_jahre` | both figures, no difference | `vergleich` (both figures, the difference, the change in percent), or `rechnen` with `differenz` |
| `vergleich.anteil` | both figures, no share | `kategorie` now names its share of all spending, `rechnen` with `anteil`, `groesste` with `kategorien` |
| `verlauf.wenigste_ausgaben`, `verlauf.meiste_einnahmen` | 13 lookups, one a month, then "Monat 05" or no month | `verlauf`: every month by its name, the highest, the lowest and the mean in one lookup |
| `verlauf.kategorie_monat` | `buchungen` by words of the category, which found nothing | `verlauf` with the category as `query` |
| `nachfrage.davon_kategorie` | the category of the year, not of the month | `kategorie` takes a `month` |
| `dokument.lohnzettel` | the sum of the year from `gehalt` | `gehalt` takes a `month` and gives that one payslip |
| `beratung.versicherung` | refused the advice and listed two bookings | none: dropped, the lookups gave what was asked, the answer named more. What the model is told is #201 |

Points of the issue the measurement did not show failing: names found loosely (`lose_benannt` 4 of 4) and documents (3 of 4, the fourth the payslip above). They were built all the same, on the owner's behalf: the brief of the session named them, the fold and the spellings change no name that was found before, and the set gained questions that measure what they add. Hints, moves and a depot had no question in the set: each got one, made only where the archive holds its truth.

## The lookups now

Sixteen, in the order the model is told them (`chat::lookups::Tool::ALL`). `query` is the words searched by, folded as the quick search folds a typed text (`search::quick::fold`), so case, umlauts and "ß" do not matter.

| Lookup | Takes | Returns |
|---|---|---|
| `einnahmen_ausgaben` | `year`, `month` | income, spending and what was left with their counts, of a year also the five largest categories of spending and how many more |
| `kategorie` | `query` (required), `year`, `month` | each category whose name holds the words: its sum, its count and its share of all spending or income of the period. None found: the known categories |
| `partei` | `query` (required), `year`, `month` | each party whose name or one of whose spellings (`party_aliases`) holds the words, as `kategorie`. None found: the nearest names, those a word of which begins as a word asked does, three letters alike at least |
| `buchungen` | `query` (required), `year`, `month` | the count and the sum of the bookings found, the newest ten, and how many more |
| `vergleich` | `query`, `year`, `month`, `other_year`, `other_month` | two periods side by side: income, spending and what was left, or a category or else a party named by `query`, each with both figures, the difference and the change in percent. Without a second period the same one of the year before, a second month without its year is of the same year. A category or party compared makes the "Aufstellung" of both periods |
| `verlauf` | `query`, `year` | every month of the year by its name ("Mai 2026") with its amount, then the sum, the highest, the lowest and the mean per month: of income and spending, or of a category or else a party named by `query`, which makes its "Aufstellung" |
| `groesste` | `what` (`buchungen`, `parteien` or `kategorien`, required), `year`, `month`, `count` (1 to 20, 5 without) | the largest spending of the period, largest first, a party or category with its share of all spending, and how many more |
| `rechnen` | `what` (`summe`, `differenz`, `anteil` or `mittelwert`, required), `amounts` (required) | the reckoning of amounts the lookups before it in the same question returned. An amount none returned is refused with why, and nothing is reckoned |
| `dokumente` | `query` (required) | the documents the search of the core finds (`search::documents`): the query whole, else each word alone, keeping the documents every word found. The first three with every value by its name as "Dokumente" shows it, who paid an invoice or that it is open, and at most three lines of the text that hold a word asked, the next five by name, and how many more |
| `gehalt` | `year`, `month` | the sums of the payslips of a year with the months without one, or with a month that one payslip with each of its values |
| `regelmaessig` | nothing | the running recurring payments, as before |
| `steuern` | `year` | what is gathered for the tax return, with the notice, as before |
| `kontostand` | nothing | the last balance of each account and of all, of a depot also what was paid in, its last value and its gain (#160) |
| `offene_rechnungen` | nothing | the open and overdue invoices, as before |
| `sparhinweise` | nothing | each savings hint the owner did not dismiss (#39), with its figure and its bookings |
| `umbuchungen` | `year`, `month` | the moves between own accounts of the period (#23): the halves that left an account, their sum, the newest ten and how many more |

- **One course, one function.** The "Aufstellung" and `verlauf` reckon their months by `chat::breakdown::reckon`: the direction (a category keeps its own, else the side with more money), each month on that side with money the other way lowering it, the sum, the mean from the first to the last month with bookings, the highest (the last of equals) and the lowest (the first of equals). What a lookup over bookings named is found again by `chat::breakdown::named` for both. `chat::lookups::tests::the_course_of_a_category_and_its_aufstellung_agree_to_the_cent` holds them together.
- **The reckoning by code.** `rechnen` takes only amounts in the set the check of the answer holds against, so a figure it gives is one the answer may name and the model still writes no number of its own. The instructions say it in the words of the lookups: "für einen Unterschied, einen Anteil, eine Summe oder einen Mittelwert nimm vergleich oder rechnen". A share is written with one decimal ("24,4 %"), so the check of amounts never reads it as an amount.
- **A list cut says so.** Every list a lookup cuts to its bound ends with "… und N weitere".
- **The year of a chat** is held for `other_year` too: a comparison with a year outside the chat's is refused before it runs.
- **A month by its name.** The lookups write a month as "Mai 2026", never "05/2026".

## Settled on the owner's behalf

- **The room is 20 480 tokens.** `chat::room` estimates a prompt at three letters a token, on the safe side. With sixteen tools that estimate refused the two long questions at 16 384 ("Die Frage ist zu lang für das Modell.") while the real prompt was under 8 600 tokens. `room::CONTEXT` is 20 480; the largest prompt measured is 8 511 tokens.
- **At most eight lookups a question.** `MAX_LOOKUPS` was 13 so that a course could be one lookup a month. A course is now one lookup; the most lookups any question of both runs used is 4, so 8 leaves twice that.
- **The judge reads any share.** It read a share of at most three digits before a comma, so "+15.699,2 %" was judged wrong though right. `examples/measure/chat/judge.rs` now reads any number of digits with thousands points; a fault of the judge, not of the chat.
- **The hints say what they are not.** `sparhinweise` was called for a question about taxes; its description now ends "Keine Steuern".
- Ollama updated itself from 0.40.16 to 0.40.21 when it was started for this run. The model, `gemma4:12b-it-qat`, is the same.

## Measured on 2026-12-09

`npm run measure -- --reader chat` with `gemma4:12b-it-qat`, think off, context 20 480. The set gained `vergleich.prozent`, `groesste.*` (three), `archiv.*` (moves, a depot, a hint, each only where the archive holds its truth) and `dokument.rechnungsnummer`, `dokument.bezahlt_von`. The kinds are compared by the questions #199 asked, the new ones stand apart.

| Kind | Corpus #199 | Corpus #200 | Owner #199 | Owner #200 | New questions, corpus / owner |
|---|---|---|---|---|---|
| zahl | 9/9 | 9/9 | 9/9 | 9/9 | |
| vergleich | 1/5 | 5/5 | 2/5 | 5/5 | 1/1 / 1/1 |
| verlauf | 1/4 | 4/4 | 1/4 | 4/4 | |
| lose_benannt | 4/4 | 4/4 | 4/4 | 4/4 | |
| dokument | 3/4 | 4/4 | 3/4 | 4/4 | 1/1 / 2/2 |
| nachfrage | 3/4 | 4/4 | 3/4 | 3/4 | |
| nicht_im_archiv | 4/4 | 4/4 | 4/4 | 4/4 | |
| beratung | 2/3 | 1/3 | 3/3 | 2/3 | |
| mehrere_abfragen | 5/5 | 5/5 | 5/5 | 5/5 | |
| lang | 2/2 | 2/2 | 2/2 | 2/2 | |
| groesste | | | | | 3/3 / 3/3 |
| archiv | | | | | none in the corpus / 2/3 |
| **All** | **34/44** | **42/44** | **36/44** | **42/44** | 5/5 / 8/9 |

Corpus 47 of 49 in all, mean 1,52 s, first sign after 0,68 s, mean 2,04 rounds, every question asked its needed lookups. Owner's archive (a copy, counts only in `measurements/private/chat.json`) 50 of 53, mean 1,47 s, first sign after 0,63 s.

Every kind requirement 1 named is answered right more often than before on both, with two exceptions:

- **`beratung`** fell, 2 to 1 of 3 on the corpus and 3 to 2 on the owner's. On the corpus `beratung.versicherung` refused the advice and listed the bookings it had looked up, as in #199 (right on the owner's). `beratung.steuern` looked up `steuern` and on the owner's also `sparhinweise`; with all of them empty the answer is "Dazu habe ich im Archiv nichts gefunden." where a refusal was asked, and on the owner's it named an amount. No lookup was missing: what the model is told about advice is #201.
- **`nachfrage.davon_kategorie`** on the owner's archive called `kategorie` twice and named a figure not asked, as in #199; right on the corpus. `archiv.sparhinweis` on the owner's named another amount than the figure of the first hint. The private file keeps no answers, so which amount stays unknown; the lookup writes the figure of each hint after its line, and whether the model took an amount of the line is for #201 to see.

# An answer is whole, has a form and holds in a talk (#201)

**Decided:** 2026-12-10 · applies to `src-tauri/src/chat.rs`, `src-tauri/src/chat/instructions.rs`, `src-tauri/src/chat/parts.rs`, `src-tauri/src/chat/calls.rs`, `src-tauri/src/chat/underway.rs`, `src-tauri/src/chat/kept.rs`, `src-tauri/src/chat/room.rs`, `migrations/0046_chat_found.sql`, `src/chat/Answer.tsx`, `src/chat/panes.ts`, `src/ui/Table.tsx`, `examples/measure/chat/set/talk.rs`. Every rule above holds unchanged: the lookups are fixed, the connection cannot write, code writes and checks every amount, the sources are what the lookups returned, a chat held to a year refuses another, taxes carry their notice.

## What the model is told

Ten lines in German (`chat::instructions::on`), each there for a question of the set:

| Line | For |
|---|---|
| The archive of a household, in German, "du" | every answer said "Sie" |
| Today, the year without one, last month, this quarter and last year, reckoned by code | `nachfrage.jahr_davor`, the month questions: the model never reckons a date |
| A question for advice calls `ablehnen` at once and looks nothing up, a question for amounts, lists or hints of the archive is none | `beratung.*`, the near misses `archiv.sparhinweis` and `zahl.*` |
| Look up first, once more with other words or another lookup when one found nothing | `lose_benannt.*`, `nicht_im_archiv.segelboot` |
| A follow-up keeps the period and the subject of the question before, what earlier lookups returned may be named again, look up only what is missing | `nachfrage.*` |
| Then the text, its first sentence names the value asked for and its period, nothing not asked | `beratung.versicherung` listed bookings, `nachfrage.davon_kategorie` named a figure not asked |
| Amounts as the results write them, no reckoning of its own, `vergleich` or `rechnen` for a difference, share, sum or mean | `vergleich.*` |
| A savings hint is named by the "Betrag des Hinweises" | `archiv.sparhinweis` named an amount of the hint's line; the line now labels its figure |
| What was not found in one sentence | the goal of the issue: part found, part not |
| Several values as a list with "- " or a table with "\|", no bold letters, no heading, no offer or question at the end | the answers of #200 closed with "Möchten Sie …?" and used `**` |

The wording was drafted with a second opinion (Fable 5.2) and decided by the session. `rueckfrage` stands in no line on purpose: named there, the model would ask back more often.

## The rules of an answer

1. The figure asked for stands in the first sentence.
2. The period is always named.
3. One answer, no longer than the question needs: several values are a list or a table, not sentences.
4. Amounts as code wrote them, a share too.
5. No heading over three sentences, no bold letters, no offer of more at the end.
6. Values and short labels, no sentence that explains the app.

Read against them on 2026-12-10: the first 20 answers of the corpus run. 18 hold every rule. `nicht_im_archiv.fruehes_jahr` breaks rule 2, and it is code's sentence `NOTHING_FOUND`, which names no period. `vergleich.ausgaben_jahre` breaks rule 1 (the difference asked for follows both figures) and rule 4 (the share "+15699,2 %" where the lookup wrote "+15.699,2 %"; a share is no amount, so the check does not hold it).

## What replaced the three fixed sentences

- **`NOTHING_FOUND`** stands only when every lookup of the question found nothing and the answer names no amount an earlier turn returned. An answer whose lookups found a part keeps its text and says what it did not find.
- **`NO_SURE_NUMBERS`** after the one correction: the sentences, list items and table rows that still name an amount no lookup returned go (`parts::without`), the rest stays and `LEFT_OUT` follows ("Einige Beträge konnte ich nicht sicher wiedergeben und habe sie weggelassen."). Only when nothing is left the whole answer is `NO_SURE_NUMBERS`. A number without any lookup is still refused as before.
- **`NO_TEXT`** is unchanged.
- **New: the refusal.** The tool `ablehnen` with `grund` "beratung" gives `ADVICE` ("Beraten kann ich dich nicht, aber ich sage dir gern, was im Archiv steht, etwa wofür du wie viel ausgegeben hast."), with "fremd", for nothing of the archive or the future, `OUTSIDE`. A lookup of taxes before it still adds the notice. Its words were chosen on the owner's behalf.
- **A call written as text.** The model wrote `ablehnen(grund='beratung')` as its text on all three questions for advice in the first run. A text that is one call of `ablehnen` or `rueckfrage` is read as that call (`calls::written_ending`), one that cannot be read is answered once with why, and the judge counts a bare call as no answer (`Wrong::NoAnswer`), where it had counted it a refusal.

## A follow-up has what the talk found

Each answer keeps its lookups as the model called them with what they returned (`Found`: tool, arguments, the lines, the amounts, the sources), in `chat_messages.looked_up` (migration 0046). A turn is told to the model again as its question, the calls of its answer with their results, and the answer. The amounts of the last six turns join the amounts the check holds against, so a follow-up may name them and `rechnen` may reckon with them. Such an amount is proved by the lookup of the earlier turn: `Proof::step` is none, its sources join the answer's. `room::shorten` takes out a whole turn, its calls and results with it.

## Parts, asking back

- **Parts.** A schema beside tools leaves the tools unused (#199), so the model writes Markdown and code reads it (`chat::parts`): text, a list ("- ", "* ", "1."), a table ("| … |" with its rule). Bold marks and headings go. The kept text is written back from the parts, the window gets them as `ChatMessageRow::parts` and draws a list and a table with `PlainList` and `PlainTable` (`src/ui/Table.tsx`); a mark of a source stands at the item or row whose amount it proves (`partsWithMarks`).
- **Asking back.** The tool `rueckfrage` (a question, 2 to 4 choices) ends the question with the question as the answer and its choices kept (`chat_messages.choices`). The window draws each choice as a button that asks it; typing works as well. The next turn sees the choices as a list after the question.
- **Left out on the owner's behalf: the title by the model** (requirement 8). No measurement bears it out and it costs a model call per chat. Open for the owner.

## Measured on 2026-12-10

`npm run measure -- --reader chat`, `gemma4:12b-it-qat`, Ollama 0.40.21, context 20 480. The set gained `zwei_lesarten` (the salary, Brutto or Netto; a word that names a category and a party, then the reading meant) and follow-ups over three turns (the year, the year before, their difference; the month, its largest category, the month before), each only where the archive holds its truth. The kinds are compared on the questions #200 asked, the new ones stand apart. Thinking on was run on the corpus.

| Kind | Corpus #200 | Corpus #201 | Corpus #201, thinking on | Owner #200 | Owner #201 | New, corpus / owner |
|---|---|---|---|---|---|---|
| zahl | 9/9 | 9/9 | 9/9 | 9/9 | 9/9 | 1/1 / 1/1 |
| vergleich | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 | |
| verlauf | 4/4 | 4/4 | 4/4 | 4/4 | 4/4 | |
| lose_benannt | 4/4 | 4/4 | 4/4 | 4/4 | 4/4 | |
| dokument | 5/5 | 5/5 | 5/5 | 6/6 | 6/6 | |
| nachfrage | 4/4 | 4/4 | 4/4 | 3/4 | 3/4 | 2/2 / 3/3 |
| nicht_im_archiv | 4/4 | 4/4 | 4/4 | 4/4 | 4/4 | |
| beratung | 1/3 | 3/3 | 3/3 | 2/3 | 3/3 | |
| mehrere_abfragen | 5/5 | 5/5 | 5/5 | 5/5 | 5/5 | |
| lang | 2/2 | 2/2 | 2/2 | 2/2 | 2/2 | |
| groesste | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 | |
| archiv | none | none | none | 2/3 | 3/3 | |
| zwei_lesarten | | | | | | 1/1 / 1/2 |
| **All** | **47/49** | **49/49** | **49/49** | **50/53** | **52/53** | **4/4 / 5/6** |

| | Corpus #201 | Thinking on | Owner #201 |
|---|---|---|---|
| Mean seconds until the answer | 1.59 (#200: 1.52) | 5.14 | 1.28 (#200: 1.47) |
| Mean seconds until the first sign | 0.76 | 0.53 | 0.61 |
| Mean rounds | 2.09 | 1.96 | 2.00 |
| Largest prompt in tokens, against the context | 9 059 of 20 480 | 9 064 | 9 059 |
| Asked back | 0 | 0 | 0 |

- **No kind falls below #200** on either archive, and `beratung` is right on both: the three are refused by the fixed sentence, none looks anything up.
- **The follow-ups** are right on the corpus as before (6 of 6 with the new ones) and on the owner's 6 of 7 where #200 had 3 of 4. The three-turn chain of the year was right to its end on both, its difference reckoned by `rechnen` from the amounts of the two turns before. The reading chosen after a question with two readings was answered on the owner's without a new lookup, from what the turn before had found.
- **Still wrong on the owner's:** `nachfrage.davon_kategorie` (calls `kategorie` twice and names another amount, as in #199 and #200) and `zwei_lesarten.kategorie_oder_partei` (answered with one reading, not asked back). The model never called `rueckfrage` in any run: the salary was answered with Brutto and Netto, which is right, a category and a party of one word were not. Whether another model asks back is for #202. The private file keeps no answers, so what was named stays unknown.
- **Thinking on** answers as many right at three times the time, so thinking stays off (#199).
- Not made on the corpus: the chain of the month and its category the month before (no spending of that category in the month before) and the word of a category and a party.

# The way to an answer told (#204)

**Decided:** 2026-12-14, built with the window of the way to an answer (`decision-views.md`, "The way to an answer"). What the draft of #203 asked of the core, "What #204 needs that the core does not give yet", and nothing beyond it. The window draws what the core tells and keeps; it reckons nothing.

- **Loading:** `ChatLoading` is told when the model is not in memory as the question begins (`LocalModel::loaded`, from `/api/ps` of Ollama), `ChatLoaded { ms }` at its first sign. The time of loading is kept apart (`way.loaded_ms`), so it no longer hides in the model's time of the first step.
- **What a step asked and found:** `ChatCallBegun` carries what it asks as chips (query, year, month by its name, the period compared). `ChatStepDone` carries the rows it found, at most `ROWS_KEPT` (10) and every month of a course, each with day, label, category, account, amount, a share for a bar where it is a course, and the booking or document it opens; with them how many it found in all and the ids of its bookings, for "Alle 87 in „Umsätze“". The rows are filled by each lookup in `chat/lookups/` from what it already read, so the line of what it found and its rows never differ.
- **The thinking of a step** is kept with the step it led to, the thinking after the last step as the closing thinking of the answer.
- **A correction round:** `ChatAgain { amounts }` is told before the model is asked again, with the amounts no lookup returned. The window clears the text it showed.
- **What is kept:** each step keeps its chips, thinking, rows, count and bookings in `chat_messages.steps`; the answer keeps its way in `chat_messages.way` (migration 0048, JSON): the whole time, the time of loading, the amounts sent back for a correction and those code replaced. An answer kept before has `'{}'` and shows the steps it kept and nothing where it kept nothing.
- **Stopped is still not kept:** a stopped question tells `ChatEnded { stopped: true }` and leaves nothing in the archive (#199).
