# Decision: which local model reads

**Decided:** 2026-11-25, by measurement (#14), the default per memory on 2026-12-01 (#76) · applies to `readers::model::default_model`, `LARGE_MODEL`, `SMALL_MODEL`, the setting `model.name`

## Decision

- The model that reads the fields code left empty is `gemma4:12b-it-qat` on Ollama (Q4_0, 11.9 B parameters) on a computer with enough memory, `gemma4:e2b-it-qat` below it (#76, below). The owner can choose another with the setting `model.name`, since #67 on the page "Modell" of Einstellungen from the models Ollama has installed (`GET /api/tags`), remote models left out. The choice counts from the next question on (`ollama::Chosen`).
- Each measurement asks the model for every field of a document, not only the missing ones, so models compare on the same work. On the owner's documents there is no truth yet, so a field counts as found when code took the model's value (it stands in the line the model named and parses), and the model agrees with code where both found the field.

## The default per memory (#76)

**Decided:** 2026-12-01 on the Mac (M2, 8 GB in all, macOS 27.2, Ollama 0.40.16).

- The core reads the memory of the computer once (`sysinfo` 0.40.5, `total_memory`) and takes the measured model that fits: from 14 GB in all `gemma4:12b-it-qat` (a computer of 16 GB reports a little less than 16), below that `gemma4:e2b-it-qat`. A memory that cannot be read takes the smaller one. A model the owner chose (#67) always counts over the default.
- Measured on the Mac with the three models that fit into 8 GB and were installed there; none was downloaded for it. Text: `npm run measure -- --reader model --model <name>` on the 37 documents of the corpus with text (25 invoices, 12 payslips). Image: `--reader image --width 1280` on the 5 scans (10 fields each, the kind among them). "Memory" is what Ollama reports for the loaded model (`/api/ps`, `size_vram`), on the shared memory of the Mac.

| Model | Text: fields right | s per document | findings | Image: fields right | s per page | Memory |
|---|---|---|---|---|---|---|
| `gemma4:e2b-it-qat` | every field of 37 | 8.8 | 0 | 49 of 50 (sender 4 of 5) | 20.2 | 1.6 GB |
| `ministral-3:3b-instruct-2512-q4_K_M` | every field of 37 | 9.4 | 0 | 44 of 50 (IBAN 1 of 5, sender 3 of 5) | 25.2 | 0.7 GB |
| `qwen3.5:4b` | IBAN, number and rate 4 of 25; 7 of 12 payslips | 19.4 | 83 | 50 of 50 | 53.3 | 3.1 GB |

- `gemma4:e2b-it-qat` reads every field by text, the most by image after a model three times slower, and is the fastest; it is of the family of the larger default, so its answers follow the same prompt. The files are `measurements/synthetic-model-*.json` and `measurements/synthetic-image-*-1280.json` of the three.
- Not measured: models of ollama.com/library that were not installed on the Mac, since downloading one needs the owner's word, and the owner's documents on the Mac (#85).

## Measured on 2026-11-25

RTX 5080 with 16 GB, Ollama 0.40.16, `npm run measure -- --reader model --model <name>`, each run well under the 15 minutes of the owner's GPU budget, the model unloaded afterwards (`keep_alive` 0, checked with `/api/ps`).

| Model | Corpus, 37 documents | s per document | Owner, 18 invoices: gross found | date found | findings (19 documents) | GPU |
|---|---|---|---|---|---|---|
| `qwen3.5:9b` (Q4_K_M) | every field right | 2.8 | 8 | 11 | 11 | 7.7 GB |
| `qwen3.5:9b-q8_0` | every field right | 4.6 | 16 | 16 | 11 | 11.1 GB |
| `gemma4:12b-it-qat` | every field right | 4.2 | 16 | 17 | 6 | 8.1 GB |
| `mimo-v2.6:9b` (measured after the download the owner allowed) | every field right | 2.5 | 14 | 11 | 10 | 7.7 GB |

- Generated corpus: all four get every field of the 25 invoices with text and the 12 payslips right (`measurements/synthetic-model-*.json`). The corpus is too regular to tell them apart, the owner's documents do.
- Owner's documents (a copy of the database, counts only, `measurements/private/`): where the model and code both found the gross, the invoice date, the number, the VAT or the IBAN, they agreed every time for all four models. They agree on the sender only 3 to 6 times of 14 to 17: code takes the first line of the page, which on the owner's invoices is often not the sender. That is the field the model is there for. The net agrees 2 of 4.
- `gemma4:12b-it-qat` finds the most with the fewest findings (values the model named that did not stand in their line) and needs 3 GB less than the 8-bit Qwen. `qwen3.5:9b` is the fastest but misses the gross on half the invoices.
- Only `mimo-v2.6:9b` found due dates on the owner's invoices (4, one of them also found by code). They mostly print none.
- `mimo-v2.6:9b`, the newest suitable model at ollama.com/library on 2026-11-25 (Xiaomi, built on Qwen3.5-9B, text and image, 6.6 GB), is fast but finds less than gemma4 on the owner's invoices and gives no value of the one receipt.

## Reading by image (#15), measured on 2026-11-25

`npm run measure -- --reader image --model gemma4:12b-it-qat --width <px>` on the 5 scans of the generated corpus (invoices rendered and stored as JPEG without text), unloaded afterwards:

| Width | Kind right | Fields right | s per page | GPU |
|---|---|---|---|---|
| 640 | 5 of 5 | 37 of 45 (sender 1, number 2, IBAN 4 of 5) | 10.5 | 8.1 GB |
| 1280 | 5 of 5 | 45 of 45 | 9.2 | 8.1 GB |

- 1280 pixels is the width (`readers::image::WIDTH`). At 640 the small print of sender, number and IBAN is lost, and it is not faster. The page images of #06 are cached at 160, 640 and 1280, so 1280 needs no new size.
- The owner's archive has 1 scan, not measured on its own here. It is read when the new version reads the archive.

## The model stays loaded while there is work (#162, 2026-12-02)

**Decided:** 2026-12-02 · applies to `ollama.rs` (`KEEP_ALIVE`, `KEEP_AT_WORK`, `at_work`, `Chosen`, `Ollama::settle`), `mail/reader.rs`, `intake/mod.rs`

`KEEP_ALIVE` of "1m" unloaded the model between two rounds and, on a slow stretch, between two questions of one round, so it was loaded again and again.

- What Ollama says (`docs/api.md` of `ollama/ollama`, read on 2026-12-02): `keep_alive` "controls how long the model will stay loaded into memory following the request (default: `5m`)". It is a parameter of each request, so every request sets the time anew. A request to `/api/generate` with an empty prompt loads the model, and with `keep_alive` 0 unloads it.
- While a mail round runs, or the intake has a job in work, a question is sent with `KEEP_AT_WORK` ("5m"). Five minutes and not the 20 of a round, so a model that is asked once and then not again leaves the GPU long before the round ends.
- When the last such work ends (`AtWork` dropped: the end of a round, a queue with no job in work, the end of the app), `Chosen` sends one request without a prompt and with `keep_alive` "1m", so the minute decided in #14 holds from then. It is sent only when a question went out with the long time, and only to a model that `/api/ps` shows as loaded, since the request would load one that is not.
- The count of work lives in `Chosen`, the one model the workers, the mailboxes, the categories and the chat share. So a question of the chat or of the categories during a round keeps the model for five minutes too, and outside of work everything is as before. An `Ollama` used on its own, as the example `measure` does, always sends "1m".
- A round that is killed with the app does not send the last request: the model then leaves after at most five minutes instead of one.

**Not verified.** No model was loaded for this work. That a request without a prompt shortens the time of a loaded model follows from the sentence of the documentation and is not measured. The lines `model.*` of #161 show it on the owner's machine: `load_ms` stays small within a round, and `/api/ps` is empty a minute after it.

## A busy server waits, any other failure is the finding of one document (#147, #151)

Applies to `ollama.rs` (`Ollama::chat`, `ModelError::Busy`). Until #174 this stood only in a comment there.

- A server that answers 503 is busy. It gave no answer, so the question is asked again later (`ModelError::Busy`).
- Any other failure of the server is the finding of the answer (`ModelError::BadAnswer` with the state and the reason). So one document that Ollama always fails on never holds the queue: it gets its finding and the next document is read.

## A setting that cannot be read is no default (#186)

**Decided:** 2026-12-07, on the owner's behalf by the session of #186, from rule E1 of [`decision-clean-code.md`](decision-clean-code.md) and "While no model answers, a document waits" of [`decision-checks.md`](decision-checks.md) · applies to `readers::model::configured`, `readers::model::without_model`, `Settings::of` in `lib.rs`, `Step::reads_without_model` in `intake/stages.rs`

- `model.name` and `intake.without_model` that are not there give the default model and "off", as before. A query of them that fails is an error and never the default, else the documents would be read by another model than the owner chose, or the model would be asked although the owner switched it off.
- In the intake the error stops the job as any other error of the archive does (`Stopped::Database`), so it keeps its stage and the intake rests. The page "Modell" of Einstellungen answers with its failure.
- At the start a model that cannot be read starts no part of the core on the archive, as for an archive that is not open, and the log says "Das gewählte Modell ließ sich nicht lesen, der Eingang ruht". The jobs wait for the next start. Starting with the default model would read with a model the owner did not choose, starting without one would read every document as "Ohne Modell lesen", so both were refused. The owner may decide otherwise.

## A model is chosen only while Ollama can list it (#191)

**Decided:** 2026-12-07, on the owner's behalf by the session of #191, from "remote models left out" above and the rule of `conventions.md` that no content of the archive goes to a third-party service · applies to `held_to_this_machine` in `commands/settings.rs`

- `choose_model` keeps a name only when Ollama lists it among the models of this machine. While Ollama does not answer, or `OLLAMA_HOST` names no address, the choice is refused with the reason of Ollama and "Ohne Antwort lässt sich nicht prüfen, ob das Modell auf diesem Rechner liegt." Keeping any name then would keep a remote model too, which the documents would be sent to once Ollama answers.
- It costs the owner nothing the window offers: the page "Modell" lists the models from Ollama (`list_models`), so without an answer it offers none to choose. The owner may decide otherwise.

## The model of the chat (#202)

**Decided:** 2026-12-10, on the owner's behalf by the session of #202, by measurement · applies to the setting `chat.model` (`readers::model::chat_own`, `chat_configured`, `choose_chat`), `ollama::answering` and `ollama::own_model` (`src-tauri/src/ollama/chat_model.rs`), `ollama::talk::context_to_ask`, `choose_chat_model` in `commands/settings.rs`, `ask_chat` in `commands/chat.rs`, `chat_messages.model` and `chat_messages.in_place_of` (migration 0047), the row "Chat" of the page "Modell"

### Decision

- **The chat answers with `gemma4:12b-it-qat`**, the model that reads. It answered the most of the set on both archives, so the chat keeps the reader's model and nothing changes for an owner who never chooses.
- **A setting of its own.** `chat.model` names the model of the chat. Not set, the chat asks the model that reads (`model.name`, or its default). A query of it that fails is an error and never the reader's model (rule E1, as #186 has it for `model.name`): the question is answered with a fault of the app. The page "Modell" offers it as the row "Chat", "Wie beim Lesen" first and then the models Ollama lists here, under the rule of `choose_model`: a name Ollama does not list on this machine is refused, and so is any name while Ollama does not answer. The choice is read at each question, so it counts from the next one.
- **The default per memory.** The chat's default is the reader's model, so it follows #76: `gemma4:12b-it-qat` from 14 GB, `gemma4:e2b-it-qat` below. A machine too small for the chosen model keeps the reader's model, which is what the default already is. No constant of its own was needed.
- **The answer keeps its model.** `chat_messages.model` holds the model that wrote an answer, `chat_messages.in_place_of` the chat's own model where the reader's answered in its place. The line of steps above an answer ends with the model ("… · 1,4 s · gemma4:12b-it-qat"), and with "gemma4:12b-it-qat statt <Modell>, das Archiv las gerade" where it stood in. An answer without steps shows the model only where it stood in, so a refusal does not carry a line for nothing.

### Measured on 2026-12-10

The owner's Windows PC, RTX 5080 with 16 GB, Ollama 0.40.21 started by its app (context 65 536 for the readers), the set of #198 as it stands after #201: 53 questions on the corpus, 59 on a copy of the owner's archive. `npm run measure -- --reader chat --model <name>` and `--archive <copy>`, the chat's context 20 480, temperature 0. Each run loaded its model once, well under the 15 minutes of the GPU budget, and unloaded it. `/api/ps` was empty after each. The corpus is now read with the reader's default model giving the parties their categories, whatever model the chat asks, so every model answers the same archive and the same 53 questions (`examples/measure/chat/corpus.rs`). The corpus runs are `measurements/synthetic-chat-<model>.json`, those of the owner's copy `measurements/private/chat-<model>.json` with counts only. "Memory" is what `/api/ps` reports for the loaded model at the chat's context (`size_vram`).

| Model | Corpus, right | Owner's, right | s to the answer, corpus / owner | s to the first sign | Memory | Every needed lookup asked |
|---|---|---|---|---|---|---|
| `gemma4:12b-it-qat` | **53 of 53** | **57 of 59** | 1.99 / 1.81 | 0.93 / 0.84 | 8.0 GB | 53 / 58 |
| `mimo-v2.6:9b` | 49 of 53 | 56 of 59 | 1.76 / 1.57 | 0.85 / 0.75 | 6.3 GB | 51 / 58 |
| `qwen3.5:9b-q8_0` | 48 of 53 | 53 of 59 | 2.38 / 2.24 | 1.36 / 1.12 | 9.5 GB | 51 / 55 |
| `qwen3.5:4b` | 47 of 53 | 52 of 59 | 1.05 / 1.03 | 0.65 / 0.60 | 3.8 GB | 53 / 57 |
| `qwen3.5:9b` | 47 of 53 | 50 of 59 | 2.75 / 1.57 | 2.15 / 0.85 | 6.3 GB | 50 / 54 |

What each got wrong, by question of the set (no answer of the owner's archive is kept, only the question's code):

- `gemma4:12b-it-qat`: on the owner's `nachfrage.davon_kategorie` and `zwei_lesarten.kategorie_oder_partei`, as in #201. The last run of the block (#205, 2026-12-14) gave 53 of 53 and 58 of 59 with the same model and Ollama: `kategorie` now names the parties of the same words, which set right the second. That run is the bar of the gate in [`decision-chat.md`](decision-chat.md), "The gate".
- `mimo-v2.6:9b`: the comparisons, `vergleich.ausgaben_jahre`, `vergleich.ausgaben_monate` (a fixed sentence), `vergleich.kategorie_jahre`, `vergleich.prozent`, and on the owner's `zwei_lesarten.kategorie_oder_partei`. It answered `nachfrage.davon_kategorie` right, which gemma does not.
- `qwen3.5:9b-q8_0`: the courses (`verlauf.meiste_ausgaben`, `verlauf.wenigste_ausgaben`, `verlauf.kategorie_monat`) and comparisons.
- `qwen3.5:4b`: the courses, comparisons, `mehrere_abfragen.einnahmen_zwei_jahre`, and on the owner's `lose.kategorie_2` and `dokument.bezahlt_von`.
- `qwen3.5:9b`: the comparisons, `lang.frage_am_ende` (a fixed sentence), `verlauf.meiste_einnahmen`, and on the owner's `zahl.kategorie`, `lose.kategorie_1`, `nachfrage.kategorie_jahr_davor`.
- **No model asked back.** `rueckfrage` was called by none, on either archive: `zwei_lesarten.kategorie_oder_partei` is answered with one reading by all five.

With thinking on (`--think on`, `measurements/synthetic-chat-<model>-think.json` and `private/chat-<model>-think.json`). The first four of these runs had a build of the app and the check of the views beside them on the processor, so their seconds may be a little high.

| Model, thinking on | Corpus, right | Owner's, right | s to the answer, corpus / owner | s to the first sign |
|---|---|---|---|---|
| `gemma4:12b-it-qat` | 53 of 53 | 57 of 59 | 7.66 / 6.68 | 0.63 / 0.61 |
| `qwen3.5:9b-q8_0` | 53 of 53 | 57 of 59 | 6.42 / 6.02 | 0.39 / 0.32 |
| `qwen3.5:9b` | 51 of 53 | 56 of 59 | 5.56 / 4.74 | 0.43 / 0.38 |
| `qwen3.5:4b` | 48 of 53 | 54 of 59 | 2.57 / 2.56 | 0.33 / 0.28 |
| `mimo-v2.6:9b` | 46 of 53 | 42 of 48 asked, the budget of 14 minutes ended the run | 3.79 / 18.57 | 0.48 / 0.48 |

- Thinking lifts the Qwen models, `qwen3.5:9b-q8_0` to as many as gemma, but at three times the time and more, and over the bound of the rule below. Only `qwen3.5:4b` stays under it with thinking, and answers fewer than gemma without. Gemma answers the same with thinking at four times the time, as in #201. `mimo-v2.6:9b` with thinking ended five questions of the owner's copy in an error and took 18.6 seconds a question there. Thinking stays off (`chat::THINKING`). No model asked back with thinking either.

### The rule that chose

The model with the most right answers on both archives together, among those whose mean time to an answer stays under 3.5 seconds, twice the 1.73 seconds of the baseline of #198. Where two are within two answers of each other, the one that needs less memory. All five stay under the bound with thinking off. `gemma4:12b-it-qat` has 110 of 112, `mimo-v2.6:9b` 105, `qwen3.5:9b-q8_0` 101, `qwen3.5:4b` 99, `qwen3.5:9b` 97: gemma leads by five, so the memory does not decide. The set no longer tells the models apart at the top as well as it did: gemma answers every question of the corpus, and on the owner's copy mimo is one answer behind it. What still parts them are the comparisons and the courses, which every other model gets wrong somewhere, and the two questions gemma misses. Being the reader's model, gemma also needs no second model in memory, which the rule below would otherwise have to settle. The bound and the sum of both archives were chosen on the owner's behalf.

### Two models in one memory

What Ollama does (`https://docs.ollama.com/faq`, read on 2026-12-10): several models stay loaded while memory allows, by default up to three per GPU. A model that does not fit beside the loaded ones is queued, and "as prior models become idle, one or more will be unloaded". Which one is dropped is not said. Measured on the owner's PC with curl, the reader's model `gemma4:12b-it-qat` at the context of the app (65 536), a short prompt each:

| What | Seconds |
|---|---|
| `gemma4:12b-it-qat` loaded cold | 3.5 |
| the same model asked by the chat with 20 480 after the reader with 65 536 | 4.2 to load it anew, and 4.4 again for the next document |
| `mimo-v2.6:9b` (6.3 GB) asked while gemma (8.1 GB) is loaded and idle | 3.9, gemma is unloaded since both do not fit in 16 GB, then 4.5 to load gemma for the next document |
| `mimo-v2.6:9b` asked while gemma writes 400 tokens | 10.0: it waits until gemma is idle, then gemma is unloaded |
| `qwen3.5:4b` (3.8 GB) asked while gemma is loaded | 3.3 to load it, gemma stays since both fit, and answers the next document at once |

- **The rule.** Where the chat's own model is another than the reader's and a mail round or the intake holds the reader's model (`LocalModel::at_work`, the count of `AtWork`), the chat's model answers only where Ollama has it loaded already (`/api/ps`). Otherwise the reader's model answers in its place and the answer says so ("… statt <Modell>, das Archiv las gerade"). Outside of such work the chat's own model answers, loaded where it must be.
- **Why.** Answering with the reader's model costs no second. Unloading and loading costs about 4 seconds before the answer and 4.5 for the next document, for each question, and more where the intake asks between the turns of one question, since each turn of the chat and each document then load their model in turn. Waiting costs as long as the round runs, minutes on a mail round. A small model that fits beside the reader's would cost only its first load, but Ollama does not say how much memory the GPU has left, so the core cannot know in advance whether a model fits. Once such a model is loaded it is used, since the rule asks `/api/ps`.
- **The context.** The chat asked with 20 480 while the readers run with Ollama's 65 536, so a question during the intake loaded the one model anew twice, also with no model of its own. A talk now asks with the context the model is loaded with where that holds at least 20 480 (`talk::context_to_ask`), so Ollama keeps it. At 65 536 gemma takes 8.08 GB, at 20 480 7.99 GB, so the larger context costs the chat nothing measurable. `decision-chat.md`, "The room of a talk", points here.
- `ollama::chat_model::tests` prove the rule with played models: no own model asks the reader, an own model answers while no work holds the reader, the reader answers in place of an own model not loaded while work holds it and the own model once loaded, and an own model that is the reader's is the reader.

### A larger model

None is downloaded. Worth a download, on the owner's word, would be `gemma4:26b-a4b-it-qat` (16 GB on ollama.com, read on 2026-12-10, by its name a mixture of experts with about 4 B active of 26 B): of the family of the chosen one, so the instructions and the tools hold as they are, and quantized the same way. The installed models fail where judgement is asked, never asking back on a word with two readings and naming another figure on a follow-up, not where a lookup is missing, and a larger model of the same family is the one most likely to do better there. It does not fit beside the reader in 16 GB and not wholly on the GPU even alone, so a part would run on the processor and it would answer slower, and under the rule above it would never answer while the archive reads. `qwen3.5:27b` (17 to 20 GB) is larger still, and the Qwen models here answered worse than gemma. Whether `gemma4:26b-a4b-it-qat` answers better, and how slow it is, is for a measurement after the download.

### Not settled here

- Which model answers the chat on the Mac: the owner chooses between the two below.

## The chat on a machine with little memory (#209)

**Measured:** 2026-12-17 on the Mac (M2, 8 GB, Ollama 0.40.16) · **Proposed, the owner decides**

- **`gemma4:e2b-it-qat` reads and does not chat.** On 73 of the owner's documents it gave the value `gemma4:12b-it-qat` had read on 155 of 175 fields at 3.1 seconds a document. `ministral-3:3b` gave 104 at 9.0, mostly by finding no net and no number. In the chat `gemma4:e2b-it-qat` called a lookup on one of thirty questions in an owner's words.
- **So the chat needs a model of its own there**, by the setting `chat.model`, which exists since #202. On the thirty questions `qwen3.5:4b` was right on 12 and in part on 5, `ministral-3:3b` on 9 and 7 (`issues/209-chat-on-a-small-model.md`). `qwen3.5:4b` is the proposal. The owner leaned to `ministral-3:3b` before `qwen3.5:4b` was asked these.
- **Neither is good.** More than half of the answers are wrong or in part, most of them for a period the lookups do not know (#212).
- **The default in the code stays** until #210 sets it by the graphics memory. A machine below 14 GB that chose nothing still chats with the reader's model, badly.
- **Newer small models of Mistral:** none. `ministral-3` of December 2025 is the newest that chats and fits (ollama.com and docs.mistral.ai, read on 2026-12-17).
