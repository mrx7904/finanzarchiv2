# #202 The chat has a model of its own, chosen by measurement

**Goal:** The model that answers the chat is chosen by how it answers the set of #198, apart from the model that reads the documents, the owner can choose it in Einstellungen, and both share the memory of the machine by a rule that is written down.
**Requirements**: FA-105 · **Depends on**: #198, #199, #200, #201

## What stands today

- **One setting, one model.** `model.name` is the model of the readers, the categories and the chat (`ollama::Chosen`). `gemma4:12b-it-qat` was chosen on 2026-11-25 by how many fields of an invoice it finds (`knowledge/decision-model.md`), and `gemma4:e2b-it-qat` below 14 GB of memory (#76). No measurement asked either a question.
- **Installed on the owner's Windows PC** (RTX 5080, 16 GB, Ollama 0.40.16, read on 2026-12-08 with `GET /api/tags` and `POST /api/show`): `gemma4:12b-it-qat`, `qwen3.5:9b`, `qwen3.5:9b-q8_0`, `qwen3.5:4b` and `mimo-v2.6:9b`. Each names the capabilities `tools` and `thinking`.
- **Larger models exist and do not fit whole.** `gemma4:26b` is listed with 16 to 19 GB and `qwen3.5:27b` above that (`https://ollama.com/library/gemma4`, `https://ollama.com/library/qwen3.5`, read on 2026-12-08). On 16 GB of VRAM a part of them would run on the processor.
- **The chat shares the GPU with the intake.** A question during a mail round or an import goes to the same loaded model. Two models of 8 GB each do not lie in 16 GB together.

## Required

1. **Measured, not believed.** The set of #198, as it stands after #201, is run for each installed model, with thinking off and with it on at the level #199 chose, on the corpus and on the copy of the owner's archive. Per run: right of asked per kind of question, the tools chosen right, the seconds until the first sign and until the answer, the memory Ollama reports for the loaded model, and the answers that broke a rule of the chat (an amount corrected, a fixed sentence in place of an answer).
2. **The choice is a rule with numbers:** the model with the most right answers among those whose mean time to an answer stays under a bound the session names from the baseline. Where two are within two answers of each other, the one that needs less memory.
3. **A setting of its own.** `chat.model` names the model of the chat. Not set, it is the model that reads, so nothing changes for an owner who never chooses. The page "Modell" of Einstellungen offers it as a second choice from the models of this machine, with the same rule as `choose_model`: only a model Ollama lists here, never a remote one (`knowledge/decision-model.md`, "A model is chosen only while Ollama can list it").
4. **Two models in one memory.** Where the chat's model is another than the reader's, the decision says what a question does while the intake or a mail round holds the reader's model: wait, answer with the reader's model and say so in the answer's line, or unload and load. It is decided from a measurement of what each costs in seconds on the Windows PC, and the answer names the model that wrote it.
5. **The default per memory.** As #76 set the reader's default by the memory of the machine, the chat's default is the measured model that fits. A machine too small for the chosen one keeps the reader's model.
6. **The model that answered is kept with its answer** and shown where the answer shows its steps.
7. **A larger model only on the owner's word.** A model that is not installed is downloaded only when the owner says so (`knowledge/decision-model.md`, 2026-11-25). The issue names which one would be worth the download and why, from what the installed ones could not answer. It downloads none.

## To be verified

- How `gemma4:e2b-it-qat` calls tools and answers on the Mac (M2, 8 GB) is not known. It is measured on the Mac, by a session there or by the owner, and stays open in `issues/README.md` until then.
- Whether Ollama keeps two models loaded when both fit, and which it drops when they do not, is read at `https://docs.ollama.com` before requirement 4 is decided.

## How it is worked

- **On the owner's Windows PC with Ollama.** Requirement 3 and its tests can be built anywhere. The measurement cannot.
- **The GPU budget holds:** each model loaded for at most 15 minutes, unloaded afterwards and checked with `/api/ps`. Where the set does not fit into 15 minutes for a model, it is run in parts and the issue says so.
- The tests run once, at the end.

## Done when

- [x] The table of requirement 1 stands in `knowledge/decision-model.md`, section "The model of the chat", with the date, the machine and the version of Ollama. The files of the corpus runs lie in `measurements/`, those of the owner's archive in `measurements/private/`. (Five models, thinking off and on, both archives, 2026-12-10, RTX 5080, Ollama 0.40.21.)
- [x] The decision names the chosen model, the rule that chose it and the model it is on a machine with less memory. (`gemma4:12b-it-qat`, the most right under 3.5 s a question, and the reader's `gemma4:e2b-it-qat` below 14 GB.)
- [x] Tests: `chat.model` not set is the reader's model, a failed query of it is an error and never the default (rule E1, as #186 has it for `model.name`), a remote model is refused, the answer keeps the model that wrote it. (`readers::model::tests`, `commands::settings::tests::the_chat_keeps_only_a_model_of_this_machine_and_an_empty_choice_follows_the_reader`, `chat::tests::answers::an_answer_keeps_the_model_that_wrote_it_and_the_one_it_stood_in_for`, `src/chat/talk.test.tsx`.)
- [x] The rule of requirement 4 has its test with played models, and its seconds stand in the decision. (`ollama::chat_model::tests`, four tests.)
- [x] The page "Modell" shows the second choice at the four reference sizes, `npm run check:views` passes. (0 findings in 688 s, 2026-12-10.)
- [x] `README.md` says that the chat can have a model of its own.
- [x] The check passes: `node scripts/check.mjs`. (13 steps, 0 errors, 914 Rust tests and 414 of the window, self-test 27 of 27, 2026-12-10.)

## Out of scope

- Changing the model that reads the documents. Its measurement and its default stay (`knowledge/decision-model.md`).
- A hosted model, in any form. No content of the archive leaves the machine (`knowledge/conventions.md`).
- Training or fine-tuning a model.
- Downloading a model: named here, done on the owner's word.

## Outcome (2026-12-10)

**Measured:** the tables and the rule stand in `knowledge/decision-model.md`, "The model of the chat (#202)". With thinking off `gemma4:12b-it-qat` answered 53 of 53 on the corpus and 57 of 59 on the owner's copy, `mimo-v2.6:9b` 49 and 56, `qwen3.5:9b-q8_0` 48 and 53, `qwen3.5:4b` 47 and 52, `qwen3.5:9b` 47 and 50. No model called `rueckfrage`. With thinking on `qwen3.5:9b-q8_0` answered as many as gemma (53 and 57) at 6.0 to 6.4 seconds a question, every model but `qwen3.5:4b` took more than the bound of 3.5 seconds, and the run of `mimo-v2.6:9b` on the owner's copy was ended by the budget after 48 of 59 questions. Thinking stays off.

**Built:** the setting `chat.model` with the row "Chat" on the page "Modell", the rule of two models in one memory (`ollama::answering`), the model kept with each answer and shown in its line of steps (migration 0047), and a talk that asks with the context the model is loaded with, so a question during the intake no longer loads the reader's model anew twice.

**To be verified, settled:** Ollama keeps two models loaded while both fit and queues a model that does not until a loaded one is idle, then unloads one, which one it does not say (`https://docs.ollama.com/faq`, read on 2026-12-10). Measured on the owner's PC: `qwen3.5:4b` stays beside `gemma4:12b-it-qat`, `mimo-v2.6:9b` does not.

**Decided on the owner's behalf:**
- The bound of the rule: 3.5 seconds a question on average, twice the 1.73 of the baseline of #198, and the right answers counted on both archives together.
- The rule of two models: the reader's model answers in place of a chat model Ollama has not loaded while work holds the reader's, and the answer says so.
- The model shows in the line of steps, and on an answer without steps only where the reader's stood in.
- The corpus of the measurement is read with the reader's default model giving the categories, so every model of the chat answers the same archive.

**Open:**
- The Mac (M2, 8 GB): how `gemma4:e2b-it-qat` calls tools and answers there is not measured. It stays open in `issues/README.md`.
- A larger model: `gemma4:26b-a4b-it-qat` is named as worth a download, on the owner's word. None was downloaded.
- No model asks back on a word with two readings, and gemma names another figure on `nachfrage.davon_kategorie` of the owner's copy. Neither is a matter of the model alone among those installed.
