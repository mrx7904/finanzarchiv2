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

- [ ] The table of requirement 1 stands in `knowledge/decision-model.md`, section "The model of the chat", with the date, the machine and the version of Ollama. The files of the corpus runs lie in `measurements/`, those of the owner's archive in `measurements/private/`.
- [ ] The decision names the chosen model, the rule that chose it and the model it is on a machine with less memory.
- [ ] Tests: `chat.model` not set is the reader's model, a failed query of it is an error and never the default (rule E1, as #186 has it for `model.name`), a remote model is refused, the answer keeps the model that wrote it.
- [ ] The rule of requirement 4 has its test with played models, and its seconds stand in the decision.
- [ ] The page "Modell" shows the second choice at the four reference sizes, `npm run check:views` passes.
- [ ] `README.md` says that the chat can have a model of its own.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- Changing the model that reads the documents. Its measurement and its default stay (`knowledge/decision-model.md`).
- A hosted model, in any form. No content of the archive leaves the machine (`knowledge/conventions.md`).
- Training or fine-tuning a model.
- Downloading a model: named here, done on the owner's word.
