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
- **Where it goes.** The corpus: `measurements/synthetic-chat-<model>.json` with the questions, the lookups as the model wrote them and the answers, all invented. The owner's copy: `measurements/private/chat.json` with the counts alone, no question, step or answer, since they name the owner's parties and amounts.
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

**Decided:** 2026-12-09 · applies to `src-tauri/src/ollama/talk.rs`, `src-tauri/src/chat.rs`, `src-tauri/src/chat/calls.rs`, `src-tauri/src/chat/room.rs`, `src-tauri/src/chat/underway.rs`, `src-tauri/src/commands/chat.rs`, `migrations/0044_chat_thinking.sql`. Every rule above holds unchanged: the lookups are fixed, the connection cannot write, code writes and checks every amount, the sources are what the lookups returned, a chat held to a year refuses another, taxes carry their notice, nothing found is the fixed sentence. `chat::tests` prove each of them on the new way.

## How the chat asks the model

- **A second way beside `ask`.** `LocalModel::talk` takes a talk (messages by role: system, user, assistant, tool), the tools, the thinking (`Think`: off, on, or a level the model names), the context length and a flag that stops it, and tells what comes as it comes (`Heard`: thinking, text, a call). It answers the whole turn (`Reply`) with its tokens. It goes through the one client of `Ollama` with its limits: no TLS, no redirect, no proxy, `OLLAMA_HOST` only (`ollama::tests::a_talk_never_follows_a_redirect_to_another_host`). The readers keep `ask` unchanged: `npm run measure -- --reader model` on the corpus gave the same counts on this branch and on `main` (37 documents, every field equal).
- **No schema.** `format` and `tools` cannot work together (below), so a talk sends no `format` and the answer of the model is text. The forced schema of the steps is gone.
- **The lookups are the tools** (`chat::calls`). Each lookup is a function named by its code, described by what it answers in German, with its own parameters: `query` only for the four that search by words (required there), `year` only where it takes one, `month` only for `einnahmen_ausgaben` and `buchungen`. A call is read by code into a step. Several calls of one message run in their order, each answered by a message of the role `tool` with the lines of its lookup.
- **A call that cannot be read is answered once.** A lookup the app does not have, arguments that are no object, a year outside 1900 to 2999 (a month written into the year, such as 202605), a month outside 1 to 12, a number that is none, or a lookup by words without `query` gets one answer that says why, in German, as the tool's result. A second such call ends the question with `ChatError::Unreadable`. A year written as text ("2026") is read.
- **How many lookups.** `MAX_LOOKUPS` is 13, set from the measurement: asked for a course over the months, the model calls one lookup per month and one for the year, 13 in one message. With 6 the months after June were never looked up. Past the 13th the model is offered no tool and must answer, and a call past it is answered "Nicht ausgeführt". With at most 13 lookups, one unreadable call and the three hints of the judgement, every question ends. On the corpus the most rounds a question took were 7, the longest 7.7 seconds.
- **The room of a talk** (`chat::room`). The chat runs with a context of 16 384 tokens, `room::CONTEXT`, one value for the chat in one place. The largest prompt of the set has 7 464 tokens with the tools, so 16 384 leaves it 4 096 for the thinking and the answer and twice its size. It is a quarter of the 65 536 the app's Ollama runs with, so it bears in memory what the larger did. Before each turn the core estimates the tokens on the safe side (three letters a token, eight a message) and shortens a talk that would not fit with room for the answer: the turns of the chat before the question first, the oldest first, then the results of the lookups of this question, the oldest first, each replaced by `room::SHORTENED`. The instructions and the question are never shortened, and a talk that does not fit even so is refused as too long (`ChatError::TooLong`) rather than cut by Ollama. Not measured: whether Ollama loads the model anew when the chat asks with 16 384 and a reader without `num_ctx` right after it.
- **What the core tells** (`chat::Told`, events of `tauri-specta`): `ChatThinking` (a piece of the thinking as it is written), `ChatCallBegun` (a lookup as it begins, in words with what it asks), `ChatStepDone` (as before), `ChatWriting` (a piece of the text as it is written, before code judges it) and `ChatEnded` (answered, failed or stopped). The window does not use the new ones yet: #204 builds what shows them.
- **A question can be stopped.** `stop_chat` sets a flag the talk reads at each chunk and the chat before each turn and each call. A stopped stream is dropped, which closes the connection, and Ollama cancels the generation. The question ends with `ModelError::Stopped`, nothing of it is kept, and the model is given its short time again (`LocalModel::settle`). The window has no button for it yet.
- **The time of a step** keeps the model's time apart from the lookup's: `StepRun::model_ms` is how long the model took to write the call before it (none for a later call of the same message), `ms` the lookup. The line above an answer shows their sum, so it no longer shows the time of SQLite as the time of the answer.
- **The thinking is kept** with its answer in `chat_messages.thinking` (migration 0044) and handed to the window as `ChatMessageRow::thinking`. It never goes to the log: the timing line `model.talk` names only the times, the context and whether an answer came.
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
