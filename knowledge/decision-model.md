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
