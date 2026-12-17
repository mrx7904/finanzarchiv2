# #210 A model is downloaded in the app, suggested by the graphics memory

**Goal:** The page "Modell" names the models that fit the graphics memory of this machine, the best measured one first, and downloads the one the owner clicks, with its progress, without a terminal.
**Requirements**: FA-108 · **Depends on**: #67, #76, #202

The owner on 2026-12-17: "Erstelle aber bitte ein Issue zum Herunterladen von Modellen bitte, mit intelligenten Vorschlägen basierend auf dem Videospeicher des aktuellen Endgeräts".

## What stands today

- **The app chooses, it does not download.** "Modell" offers what `GET /api/tags` lists. Where the model is missing it shows `ollama pull <name>` to copy (`src/settings/model.ts`).
- **One line by the whole memory.** From 14 GB of memory in all the default is `LARGE_MODEL`, below it `SMALL_MODEL` (`readers/model/settings.rs`). A PC with much memory and a small graphics card gets a model that does not fit its card.
- **The measurements exist, but only as documents.** What each model reads and answers, its seconds and its memory stand in `knowledge/decision-model.md` and `measurements/`. The app knows none of it.

## Checked on 2026-12-17

| Claim | Source |
|---|---|
| `POST /api/pull` with `model` streams lines with `status`, `digest`, `total` and `completed` | `https://docs.ollama.com/api/pull` |
| `DELETE /api/delete` with `model` removes a model | `https://docs.ollama.com/api/delete` |
| The index of the API names no endpoint that lists the models of the library, and none for the graphics memory of the machine | `https://docs.ollama.com/llms.txt`, `https://docs.ollama.com/gpu` |
| On Windows `DXGI_ADAPTER_DESC1.DedicatedVideoMemory` is the memory of the card not shared with the processor | `https://learn.microsoft.com/en-us/windows/win32/api/dxgi/ns-dxgi-dxgi_adapter_desc1` |
| On a Mac with M2 and 8 GB Metal answers `recommendedMaxWorkingSetSize` with 5.7 GB, `hasUnifiedMemory` true | measured on the Mac |
| The newest stable Ollama is 0.40.22 | `https://github.com/ollama/ollama/releases` |

## Required

1. **The graphics memory is read by the core.** On Windows the dedicated memory of the largest card, on a Mac what Metal recommends as the working set, on Linux what the session finds at the primary source. A machine without a card of its own, and a memory that cannot be read, count by the memory in all, as today, and the page says which of the two it went by.
2. **The models suggested are a list in the code**, since Ollama offers none to ask. Each entry has its name, the size of its download, the memory it takes loaded at the context of the app, and what it got right at reading and in the chat with the seconds. Only a model measured with `npm run measure` is in it, and a test holds the list against the files in `measurements/`.
3. **The suggestion is a rule with numbers, not a model's opinion.** A model fits when its memory at the context of the app and a reserve the session names from a measurement lie within the graphics memory. Of those that fit, the one with the most right answers comes first. One for reading and one for the chat are named, and where one model is best or nearly best at both it is named for both, so nothing is loaded anew between them.
4. **Each suggestion says why in one line**: what it is good at, its download, and whether it fits ("passt", "knapp", "passt nicht"). A model that does not fit is shown only on request and is not the first choice of a button.
5. **The download runs in the app.** It begins only on the owner's click, after the size is shown. It shows the bytes done, can be stopped, goes on while another page is open, and ends with "Zum Lesen verwenden" and "Im Chat verwenden". It chooses no model by itself.
6. **Before it begins** the free space of the disk Ollama stores its models on is held against the size. Too little is said and nothing is loaded. Where that disk is not known, for an Ollama at another address, the page says so.
7. **Every failure has its German sentence**: Ollama out of reach, no connection, the name not known, the disk full, the download broken off. "Erneut versuchen" stands beside it.
8. **Another model by its name.** The owner can type a name of the library. It is downloaded by the same way, marked as not measured. A remote model is refused as in `choose_model`.
9. **The defaults follow the same rule.** `default_model` goes by the graphics memory and the same list, so the default and the first suggestion are never two models. An owner who chose a model keeps it.
10. **A model not needed can be removed**, after a question that names its size, never the one that reads or answers now.

## To be verified

- Whether a pull that was stopped goes on where it was, and how an error appears in the stream: the documentation says neither. Both are tried against Ollama with a small model and written down.
- What Metal and Linux name exactly, at the primary source (the page of Apple did not render on 2026-12-17).
- Whether the memory Ollama reports in `/api/ps` (`size`, `size_vram`) is what the rule must count on unified memory.
- Which crate reads DXGI and Metal with `unsafe_code = "forbid"` in the core. Without one, the session says what the way is and what it costs.

## Done when

- [ ] Tests of the rule with invented machines: 4, 6, 8, 12, 16 and 24 GB, no card, a memory that cannot be read, and unified memory. Each names its first suggestion for reading and for the chat.
- [ ] A test fails when a model of the list has no measurement or other numbers than its file.
- [ ] Tests of the download against a played Ollama: progress, stopped, broken off, unknown name, disk too small, remote model refused.
- [ ] A model is downloaded, chosen, asked and removed in the installed app, once on the Mac and once on Windows.
- [ ] The page "Modell" at the four reference sizes, `npm run check:views` with 0 findings.
- [ ] `knowledge/decision-model.md` holds the rule, the reserve and what "To be verified" settled, `knowledge/conventions.md` that a download goes from Ollama to its library and carries nothing of the archive, and `README.md` says it.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- Installing or updating Ollama itself. The page keeps its link and its steps.
- A download without a click, also of a newer version of an installed model.
- Asking the library for new models. A new one enters the list by a measurement, as in #202.
- A hosted model in any form.
