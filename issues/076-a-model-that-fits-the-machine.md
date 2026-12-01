# #76 A model that fits the machine, and reading without one

**Goal:** On a computer that cannot run the measured model, documents are still read and reach the owner, and the window says what waits for the model and why.
**Requirements**: FA-76 · **Depends on**: #67

Seen on the Mac on 2026-11-28, on the real archive (counts only) and on the generated corpus in an archive of its own. The default `gemma4:12b-it-qat` was measured on a graphics card with 16 GB and takes 8.1 GB (`knowledge/decision-model.md`). The Mac is an M2 with 8 GB of memory in all and has three smaller models in Ollama. Of 136 real files the 114 statements were filed, and all 20 invoices and receipts stand in the stage `model` with "Das Modell gemma4:12b-it-qat ist in Ollama nicht installiert." Of the 48 documents of the corpus 42 stand there, the 12 payslips included, whose values code reads alone. They are asked again every 30 seconds without an end (`intake::MODEL_REST`). The line of the intake says "20 werden gelesen" with a turning sign and never shows the reason (`IntakeLine.tsx` shows `error` only for refused files). No party has a category, since the categories come from the model too (#43). 1.0 chose a model that fits the computer (`docs/analyse-finanzarchiv-1.0.md`, "Rahmen").

## Done when

- [x] Measured first on the Mac with `npm run measure -- --reader model --model <name>` and `--reader image`: at least three models that fit into 8 GB, chosen at ollama.com/library on the day of the work, the installed `gemma4:e2b-it-qat` among them. Fields right on the corpus, seconds per document and memory taken stand as a table of the Mac in `knowledge/decision-model.md`, the files in `measurements/`.
- [x] To decide from that and record in `knowledge/decision-model.md`: the default per size of memory. The core reads the memory of the computer and takes the measured model that fits. A model the owner chose (#67) always counts.
- [x] To decide and record in `knowledge/decision-checks.md`: what a document does when no model answers for good. Proposed: after the owner switches on "Ohne Modell lesen" in Einstellungen › Modell, a document goes on to the checks with the values code read, and a decisive value without its second reader becomes a question in "Prüfen". Off at the start, so nothing is filed with less proof than today.
- [x] A job that waits for the model shows as "wartet auf das Modell" with its reason, without a turning sign. The line at the foot counts them apart from what is read ("20 warten auf das Modell") and leads to Einstellungen › Modell.
- [x] A model that is not installed is asked for once per start and after "Erneut prüfen" (#67), not every 30 seconds. An Ollama that is out of reach is still tried again.
- [x] "Start" names the missing model as a step while documents wait for it. The chat and the categories say that they need the model where they stay empty because of it.
- [x] Tests in the core with the fake model: a missing model holds the jobs and asks once, the switch lets them go on, a payslip read by code alone is filed or waits by the rule decided above, and the counts of the intake tell waiting from reading.
- [ ] Seen by the owner on the Mac: the 20 documents leave the stage `model`.

## Evidence

In part, 2026-11-30, on Windows:

- "Ohne Modell lesen" decided as proposed and recorded in `decision-checks.md`, "Without the model"; the switch stands in Einstellungen › Modell, off at the start.
- A model that is not installed: its jobs rest until "Erneut prüfen" (`recheck_model`), a new choice or the next start (`Intake::model_missing`, told by the reason the job keeps); an Ollama out of reach is still asked after 30 s.
- The intake counts `waitingForModel` apart: the foot line says "20 warten auf das Modell" without a turning sign, the panel shows the reason with "Modell ansehen". Start names "20 Dokumente warten auf das Modell" with the reason. The chat and "Partner" say they need the model while it is missing.
- Tests: `intake::tests::a_missing_model_is_asked_once_until_the_owner_checks_again` (a missing model asked once, again only after the recheck; an Ollama out of reach asked again), `without_the_model_a_document_goes_on_and_waits_for_the_owner` (the model not asked, nothing left in `model`, the invoice a question in Prüfen), `src/intake/describe.test.ts`, `src/start/steps.test.ts`. `npm run check:views`: 0 findings.

On the Mac, 2026-12-01 (M2, 8 GB in all, Ollama 0.40.16):

- Measured the three models that fit into 8 GB and were installed: `gemma4:e2b-it-qat`, `ministral-3:3b-instruct-2512-q4_K_M` and `qwen3.5:4b`, by text on the 37 documents with text and by image on the 5 scans. None was taken from ollama.com/library on the day, since downloading one needs the owner's word. The table stands in `knowledge/decision-model.md`, "The default per memory", the files in `measurements/`. By text `gemma4:e2b-it-qat` and `ministral-3` read every field right (8.8 and 9.4 s per document), `qwen3.5:4b` misses 83 fields; by image `gemma4:e2b-it-qat` reads 49 of 50 in 20.2 s per page.
- The default per memory: from 14 GB in all `gemma4:12b-it-qat`, below that `gemma4:e2b-it-qat`; a memory that cannot be read takes the smaller one; the owner's choice always counts (`readers::model::default_for`, `default_model`, the memory read once by `sysinfo` 0.40.5). Test: `readers::model::tests::the_default_model_is_the_measured_one_that_fits_the_memory`.

Open: "Seen by the owner" on the Mac. A payslip read by code alone follows the rule above (its Brutto and Netto lack their second reader and wait as questions); not tested apart from the invoice.

## Out of scope

- The list of installed models and the steps for a missing Ollama: #67.
- Downloading a model from inside the app.
- An embedded model without Ollama (`docs/analyse-finanzarchiv-1.0.md`, 3.12): later.
