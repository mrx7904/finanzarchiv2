# Decision: the chat looks up through fixed lookups on a read-only connection, code checks its numbers

**Decided:** 2026-11-27 (#42, FA-45), taken over from 1.0 (`decision-chat.md` there) · applies to `src-tauri/src/chat.rs`, `src-tauri/src/commands/chat.rs`, the tables `chats` and `chat_messages` (migration 0026)

## Decision

- **Ten fixed lookups** that reuse the core's own reads, never SQL from the model: `einnahmen_ausgaben` (#33), `kategorie` and `partei` (#33, #43), `buchungen`, `dokumente` (name and the text of the pages), `gehalt` (#35), `regelmaessig` (#34), `steuern` (#41), `kontostand` (#36), `offene_rechnungen` (#63, the invoices open and overdue as `invoices::payments` decides). An unknown category returns the known ones, so the model can ask again.
- **A read-only connection.** The lookups run on the archive file opened with `SQLITE_OPEN_READ_ONLY` (`chat::read_only`): SQLite refuses every write, whatever a lookup does. The archive is locked only to read the history and to keep the question and the answer, never while the model works.
- **The model picks, code decides.** Each round the model answers in a JSON schema: a lookup with its tool, year, month and words, or the answer. At most four lookups, then the schema allows only the answer. This uses the one `LocalModel::ask` of the readers, so the chat goes through the same client and its limits.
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
