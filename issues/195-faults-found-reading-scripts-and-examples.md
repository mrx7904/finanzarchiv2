# #195 The faults found while the scripts and the examples were read are settled

**Goal:** The check, the check of the views, the count command, the release and the two examples say what fails instead of passing over it, and do what their use says.
**Requirements**: FA-02, FA-13 · **Depends on**: #184

Found by #184 on 2026-12-07 while the scripts, the examples and the build files were read against `knowledge/decision-clean-code.md`. #184 changes nothing these files do, so each fault stayed as it was and is named here. The places are given by function, since #184 moved the code into files of their own.

## Required

1. **The check ends with its report, never with a stack trace.** `checkLinks` in `scripts/check.mjs` calls `decodeURIComponent` on a link, which throws on a broken `%`; a fetch of PDFium that fails throws as well. Each is one error line of its step.
2. **`check-errors.mjs` sees a call whose `const` or helper stands further than 80 characters before it.** Today such a call is named as one that drops its failure (a false finding, never a missed one).
3. **`check-readme.mjs` reads a view in any order of its keys**, and finds the version and a view as a whole word, so "Version 1.2.3" is no proof of "Version 1.2.30".
4. **The check of the views.**
   - A token `--row-most` or `--table-row-most` that is missing in `tokens.css` fails the check; today the two rules of the row width pass in silence (`NaN`).
   - `evaluate` reads an error of the page and fails the probe, where today it gives `undefined` and a probe can pass without having run.
   - `--still` does what its use says (only the probes of the page images) or its use says what it does (every probe, no views).
   - The browser starts where the user is root (`--no-sandbox` when the process runs as root), as in a container.
5. **The release.** A copy or a probe that fails detaches the dmg and removes its folder; a dmg without an app is refused with a sentence; the installer is found by its version as a whole (`0.1.0` is no part of `10.1.0`).
6. **The count command.**
   - Settled by #185 on 2026-12-07: `src-tauri/src/fixed.rs` counts with #174 and `src-tauri/src/catch_up.rs` with #175, and `--sections` prints a row of the files no section covers.
   - The depth of a function does not count the branches of a closure inside it, as `knowledge/decision-clean-code.md` says; the test that holds the old count (`View` at depth 1) changes with it.
   - A method of TypeScript with a return type and an arrow with a bracketed return type are found; a word such as `for` in the text of an element is no branch; a blank line does not split a block comment.
   - A path that does not exist is named, not counted as 0.
7. **The corpus.** Invoices are drawn in every month, December too; the period of a statement in the unknown layout is the same in the PDF and in its truth file; an invoice whose Factur-X could not be attached says `e_invoice: false`. A change of the corpus is one commit with the corpus written anew and the measurements of `knowledge/decision-corpus.md` taken again.
8. **The measure command.**
   - An error of the chat does not count as a right answer where nothing is expected.
   - A render or a list that failed is not timed as if it succeeded; a failed time or count is no `-1` in the result.
   - An unknown `--reader` is refused with the list of readers, and `--archive` or `--files` with a reader that has no such measurement is refused.
   - PDFium is opened only by the readers that read a PDF.
   - `CORPUS_PRIVATE` is read by every reader of the corpus or the use says which.
   - `.PDF` and `.pdf` are taken alike by every reader.
   - The import of `--reader commands` says when it stopped at its 1 200 s.

## Done when

- [x] Each fault of "Required" has a test that fails on the commit before its fix, where the file has tests (`scripts/*.test.mjs`, the tests of the examples); where it has none, the commit message says how it was proved.
  - Each of the eight groups is one `test(#195)` commit and one `fix(#195)` commit. Where a file had no test it got one, so every point has a test but those that need a browser, a Mac or an archive of the owner: `scripts/check.test.mjs`, `check-errors.test.mjs`, `check-readme.test.mjs`, `release.test.mjs`, `check-views/browser.test.mjs` and `tables.test.mjs` are new, `count-code.test.mjs` grew by five, the corpus by four tests and the measure command by its first eight (`test = true` in `Cargo.toml`, so `cargo test` runs them). A test that fails by not compiling, because what it tests did not exist, says so in its commit.
  - Proved without a test, each in its commit: the self-test of the check of the views (29 ok, among them the new "sideways inside its own scroll"), the release on Linux (one sentence, exit 1), the refusals of the measure command and PDFium left unopened, by hand.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - The one run was `node scripts/check.mjs --self-test` on `5a607a6`, as uid 65534 on a copy of the tree: **27 self-tests, 0 failed**. Every step passes on the clean tree and fails on its probe, the new one "PDFium is there for the steps that need it" passed. The copy was clean afterwards. Counted by listing, which runs none: the core 704 tests (5 ignored), 15 of them in the examples; the window and the scripts 333 tests in 57 files.
  - `npm run check:views` as root in the container on `4d1ab51`, which no later commit changes for the views: **0 findings** in 765 s, its self-test 29 ok, 0 FAIL.

## What was found and settled (2026-12-07)

1. **The check.** A link whose `%` starts no escape is a broken link of the step "links". A PDFium that cannot be fetched leaves out `cargo test` and is one error of the new step "pdfium"; `fetch-pdfium.mjs` ends with one line instead of a stack trace.
2. **check-errors.** The const or the helper of a call is searched back to the end of the statement before it. Found beside: a const on a line above its call began its block at the call, which ended at the next line of a smaller indent before the reading; the block now begins at the const.
3. **check-readme.** Found beside: the step read the views from `src/App.tsx`, where they stood until #180 moved them to `src/views.ts`, so since #180 only "Einstellungen" was held to the README. It reads `src/views.ts` now, an entry in any order of its keys, and the version and each view as a word of their own. The probe of the self-test of the check went with it.
4. **The check of the views.** A missing token of the row width ends the check before it starts; an error of the page fails the probe that ran it and is a FAIL in the self-test; `--still` says what it does (every probe, without the views at every size); the browser starts with `--no-sandbox` as root. Handed over and settled: the Chromium of Playwright is found in `chrome-linux64` and under `PLAYWRIGHT_BROWSERS_PATH`, and an element in a part that scrolls sideways and ends inside the window no longer runs out of it, in the page and in the drag alike.
5. **The release.** A step that fails throws, the dmg is detached and the folder of the probe removed in `finally`, a dmg without an app is refused with a sentence, and the installer is found by its version as a whole.
6. **The count.** The depth leaves out every function inside a function and a closure of Rust. Found beside: `headOf` lost the first letter of a head without `=>`, so `Ok(match x {` was no branch. A branch of the window is the first word of its statement, a typed method and an arrow with a return type in brackets are found, an empty line keeps a block comment one, a missing path is named. Over the whole code 265 functions count shallower and 10 deeper (none over), over a threshold 79 → 78: the row of `no_command_runs_on_the_main_thread` went with its count of 3.
7. **The corpus.** Invoices in every month, the period of the unknown layout as its PDF prints it, `e_invoice` only when Factur-X was attached. Written anew: 58 of 96 files. Of the measurements without a model only `text-layer` moved (`statement.booking` 32 of 32 → 77 of 77, its file was older than the corpus).
8. **The measure command.** No error of the chat counts as right, a failed time or count is null, an unknown reader and a copy a reader cannot measure are refused, PDFium only for the readers of a PDF, the use names the readers of `CORPUS_PRIVATE`, `.PDF` taken as `.pdf`, and the import says whether it ended within its 1 200 s.

## Decided on the owner's behalf

- `--still` keeps every probe and its use says so, rather than dropping probes from it.
- The truth of a statement in the unknown layout follows its PDF (`period_from` the first of the month), no PDF changed for it.
- `CORPUS_PRIVATE` stays with `text-layer`, `kind`, `code` and `e-invoice`, and the use says so; `statements` and `model` take the owner's archive by `--archive`.
- A failed time or count of the measure command is `null` in its JSON.
- An element inside a part that scrolls sideways and ends inside the window does not run out of the window; a part that runs out itself is still found.

## UNVERIFIED

- The steps of the dmg and of the Windows installer of the release, which run only on the Mac and on Windows.
- The measure command on a copy of the owner's archive (chat, page timing, list, import), and the measurements of the model and of the page images after the new corpus, which need Ollama.

## Found outside the issue, not fixed

- A scan of the corpus is drawn by PDFium on the machine that writes it: `rechnung-29.pdf`, whose dates stayed, differs from the one committed on the Mac by 179 bytes. "The same seed gives the same bytes" holds on one machine only.
- `--archive` with a path that does not exist makes an empty archive there and measures it as nothing (`hints`, `commands`), instead of naming the path.

## Out of scope

- The rules of clean code and what #184 settled: #173, #184.
