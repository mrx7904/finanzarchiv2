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

- [ ] Each fault of "Required" has a test that fails on the commit before its fix, where the file has tests (`scripts/*.test.mjs`, the tests of the examples); where it has none, the commit message says how it was proved.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The rules of clean code and what #184 settled: #173, #184.
