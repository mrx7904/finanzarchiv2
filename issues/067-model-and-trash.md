# #67 The model, its setup and the Papierkorb in Einstellungen

**Goal:** The owner chooses the model, is led through a missing Ollama, and empties the Papierkorb, all in Einstellungen.
**Requirements**: FA-67 · **Depends on**: #49

As of 0.7.0 the page "Modell" only shows a name, an address and a state. `model.name` and `intake.workers` are settings of the core without a command. Without Ollama the page says "nicht erreichbar" and nothing more, while documents wait for the model (FA-19). The dialogs of deleting say the file stays in the Papierkorb "bis du ihn leerst", and nothing empties it.

## Done when

- [x] The page "Modell" lists the models installed in Ollama and lets the owner choose one. The measured default is marked (`knowledge/decision-model.md`). A change counts for the documents read from then on and is told in one line.
- [x] Ollama out of reach, or the chosen model not installed, shows what to do in at most three steps with the command to copy, and "Erneut prüfen". The app installs nothing by itself. To verify: the endpoints of Ollama that list and describe models, at the documentation of Ollama on the day of the work.
- [x] The page says how many documents wait for the model, and they go on by themselves once it answers.
- [x] The number of workers of the intake can be set from 1 to 4, with the measured default named (`knowledge/decision-intake.md`), and counts after a restart or at once, which is decided and recorded here.
- [x] The page "Archiv" shows the Papierkorb with the count and the size of its files, "Im Ordner zeigen" and "Papierkorb leeren …". The dialog names the count and that it cannot be undone. A document deleted by mistake can be taken in again from the folder until then.
- [x] No new connection to the outside: the client still talks to `OLLAMA_HOST` only (`knowledge/conventions.md`, "Outside connections").
- [x] Tests: the list of models against a fake server, a model that is missing, the setting kept over a restart, the Papierkorb emptied and counted.

## Evidence

Built on 2026-11-30. The endpoints, read at docs.ollama.com/api/tags on that day: `GET /api/tags` lists the installed models as `{"models": [...]}`, each with `name` and `size` in bytes; an entry may be a remote model (`remote_model`, `remote_host`) that Ollama runs on another host. Such a model is left out of the list, since the text of a document must not leave the machine. No new connection: the client still asks `OLLAMA_HOST` only.

- The choice: `readers::model::choose` keeps it in the archive (the default removes the setting), and the workers, the mailboxes and the categories hold `ollama::Chosen`, which `choose_model` switches, so a choice counts from the next question on. Told in one line, "Ab dem nächsten Dokument liest …".
- The workers: `intake::jobs::set_workers`, 1 to 4, the default 2 named. **Decided:** a change counts at the next start, since the workers are threads started once; told in one line.
- Waiting for the model: the count of jobs in the stage `model` (`count_waiting_for_model`). They go on by themselves after the rest of 30 s once Ollama answers (`intake::tests::without_ollama_a_job_waits_with_its_reason_and_goes_on_when_it_answers`, from before).
- Ollama out of reach shows three steps (install from ollama.com, start, `ollama pull <model>` with "Kopieren"), a missing model one step, "Erneut prüfen" in the top bar.
- The Papierkorb on "Archiv": count and size, "Im Ordner zeigen", "Papierkorb leeren …" with a dialog that names the count and "nicht rückgängig zu machen". A file in it can be taken in again by the dialog or a drop until then (only folders and mail hold a deleted hash back, `documents::store`).
- Tests: `commands::settings::tests` (the models of a fake server by name with their sizes, a remote model left out, a model not listed is not installed, the switch of the chosen model, the choice and 3 workers held over a reopening of the archive, 0 and 5 workers refused, the Papierkorb counted and emptied with its folder kept, the size in GB and MB), `src/settings/model.test.ts` (the steps, the label with "Standard", the waiting line).
- Seen on 2026-11-30 in the browser with the stand-in at 1440 × 900: the page "Modell" with the list, "Warten auf das Modell", "Arbeiter" 1 to 4 with "Standard 2"; the page "Archiv" with the Papierkorb and its dialog. `npm run check:views` found the buttons of the Papierkorb running out at 960 px, moved to the head of the section: 0 findings.

UNVERIFIED with a real Ollama and in the Tauri window: the list against the installed models of the machine, a switch while documents are read, "Im Ordner zeigen".

## Out of scope

- Restoring a snapshot, moving the archive, updates: stage 6.
- Downloading a model from inside the app.
