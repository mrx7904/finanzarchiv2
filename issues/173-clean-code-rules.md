# #173 The rules of clean code and of a needed comment, written down and countable

**Goal:** `knowledge/decision-clean-code.md` says for Rust and for TypeScript which rules of "Clean Code" hold in this code, with a number wherever a number can decide, and which kinds of comments stay, and one command counts both for any path.
**Requirements**: FA-99, FA-100 · **Depends on**: none

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." The sections are #174 to #184. They can only be read against rules that are written down, so the rules come first.

## What stands today (counted on 2026-12-05)

- `knowledge/conventions.md`, "Code", has one line on comments ("Comments explain why, never what") and none on names, the size of a function or duplication.
- The template every project of the vault starts from names the book: "**Clean Code** (Robert C. Martin): descriptive names, small functions, no dead code, no commented-out code, no scaffolding left behind" (`templates/project/knowledge/conventions.md` of the vault, section "Code"). The conventions of this project were written without that line, so the project names Clean Code nowhere.
- The `implementation-workflow` skill leans on it all the same: its phase 4 says "Follow the project's coding & UI conventions (Clean Code, comment/commit language, secrets handling)", and its self-review has the item "No dead code, leftover scaffolding, or unnecessary comments". It says of a project's mandatory checklists that "they extend the self-review". With no rule in the project, each session judged "unnecessary" by itself.
- No skill of the vault reads code against Clean Code, and neither `essentials.md` nor `knowledge/` of the vault says more than the line of the template. `/simplify`, which the self-review runs where it is available, looks for reuse and simplification in a change, not for the rules of the book in the code that stands.
- `clippy` runs with its default lints and four denied ones (`src-tauri/Cargo.toml`, `[lints.clippy]`). `oxlint` runs with its defaults. Neither limits the length of a function, the number of its arguments or the depth of its nesting.
- The core has 68 816 lines in `src-tauri/src/`, 21 394 of them in files of tests. The window has 21 622 lines without the generated `src/bindings.ts`. The examples have 3 693 lines, the scripts 1 483.
- Comment lines (lines that begin with `//`, `/*` or `*`): 4 511 in the core and the examples, 3 377 of them doc comments (`///` and `//!`), and 1 574 in the window.
- The longest files outside tests: `links.rs` 1 876, `readers/invoice.rs` 1 726, `checks.rs` 1 363, `categorize.rs` 1 221, `commands/money.rs` 1 155, `chat.rs` 1 138 and `src/documents/Documents.tsx` 1 101 lines.

## Required

1. **The rules.** `knowledge/decision-clean-code.md` states each rule that holds, for Rust and for TypeScript with React, from these chapters of Robert C. Martin, "Clean Code" (2008): names (2), functions (3), comments (4), formatting (5), objects and data structures (6), error handling (7), unit tests (9), classes (10) and the list of smells and heuristics (17). Each rule in one sentence of its own words, never a quotation of the book, with one example taken from this code of the rule broken and one of it kept.
2. **What does not hold and why.** The book is written for Java. The decision names each rule that does not carry over (a module and a component are no class, formatting belongs to `cargo fmt` and the formatter, errors are typed by `knowledge/conventions.md` already) and what stands in its place.
3. **Numbers where a number decides.** The lengths of all functions, the numbers of their arguments, the depths of nesting and the lengths of all files are measured as they are today, and the decision sets a threshold for each from that measurement, for code and for tests apart. A threshold is a number a section is counted against, not a rule that splits a function that reads well: what stays over it is listed with its reason in the issue of its section.
4. **The kinds of comments that stay and that go.** A list of kinds with an example of each from this code. The decision answers at least these questions, each with the owner's word or decided on the owner's behalf and marked so:
   - Does a doc comment on a public item stay when it says only what the name and the types say?
   - Does a doc comment on a command stay because `tauri-specta` carries it into `src/bindings.ts`?
   - Does the number of an issue in a comment stay (as in "since #70"), or is that history which belongs to git?
   - Which comments does a tool need (the reason beside an `allow`, a `SAFETY` note, a directive of the type checker or the linter)?
   - Do the same kinds hold in tests, in CSS and in the comments of configuration files?
5. **Where a decision goes that lives only in a comment.** The decision says how a section finds such a comment and where its content moves before the comment is removed.
6. **One command that counts.** A script of `scripts/` prints for a path: the lines, the comment lines, the functions over each threshold with file and line, and a random sample of comments of a given size. Its counts for the eleven sections stand in the decision as the baseline.
7. **The conventions follow.** `knowledge/conventions.md`, "Code", gets the line of the vault's template on Clean Code, points to the decision, and its line on comments says the same as the decision. `CLAUDE.md` gets the row that routes to it.
8. **Every later change is held to it.** The decision ends with a short checklist, named in `knowledge/conventions.md` as a mandatory checklist of this project, so the self-review of the `implementation-workflow` skill takes it up for every change: the thresholds, the kinds of comments, and no history in a comment. It is short enough to be read at every change, the reasons stay in the decision.

## To be verified

Whether the linters can hold the thresholds is not confirmed (written on 2026-12-05 from memory, no source read): `clippy` is believed to have `too_many_lines`, `too_many_arguments`, `cognitive_complexity` and `excessive_nesting`, `oxlint` is believed to have `max-lines-per-function`, `max-params` and `max-depth`. The names, their groups and how a threshold is set are read at the primary sources (`https://rust-lang.github.io/rust-clippy/` and `https://oxc.rs/docs/guide/usage/linter/rules`) for the versions this repository pins, and the result stands in the decision with its date. #185 builds on it.

## How it is worked

- **One session of its own.** This issue is worked in a fresh session that holds nothing of another issue, on the model **Fable 5.2** (`claude-fable-5-2`). The decisions made here are the measure for about 96 000 lines, so a mistake here is made eleven times.
- **Reading by subagents.** The examples of requirement 1 and the comments of requirement 4 are gathered by subagents that only read (type `general-purpose`, model `sonnet`, since `Explore` reads excerpts and a file is to be read whole), one per section of #174 to #184, run beside each other. Each is asked for 20 comments of its section drawn across the files, each with file and line and sorted by what it says (a why, a what, history, a warning, a note for a tool), and for the 10 longest functions with file, line and length. It says that nothing is to be changed. The lints of "To be verified" are read at their primary sources by one subagent of type `web-fetch`, which answers with the name of each lint, its group, how its threshold is set and the address it read.
- **The tests run once.** The owner on 2026-12-05: "Pro Session nur max. 1 mal die Tests laufen". The session runs the whole suite (`node scripts/check.mjs`, and with it `cargo test` and `npm test`) at most once, at the end, when the work is finished and read through. Before that it uses only the steps that run no tests: `cargo fmt --check`, `cargo clippy`, `npm run typecheck`, `npm run lint` and the checks of links, traceability and privacy. Where that one run is red, the session fixes what it names and confirms with the failing tests by name, never with the whole suite again, and the commit message says what ran. No subagent runs tests. The self-test of the check (`--self-test`) runs the steps many times, so only an issue that changes a step of the check runs it, and there it is that one run. This narrows the standing approval of `knowledge/conventions.md`, "Commits", for the issues of this block.
- **One writer.** Only the session itself changes files. No subagent edits, and no two subagents are given the same file.
- **A report is no proof.** The session opens the place of every finding a subagent names before it writes the finding into this issue, and drops what it cannot see there.
- **The decisions stay with the session.** No subagent chooses a rule, a threshold or a kind of comment. Where the owner's word is needed and the owner is away, the session decides on the owner's behalf and marks it so.

The models are an estimate of 2026-12-05 from the kind of the work, not a measurement. Where a newer model of the same tier exists, it takes the place.

## Done when

- [x] `knowledge/decision-clean-code.md` exists with the rules of 1, the exceptions of 2, the thresholds of 3 with the measurement they come from, the kinds of comments of 4 with every question answered, and the way of 5.
- [x] The count command runs on each of the eleven sections of #174 to #184 and its numbers stand as a table in the decision. Run twice on the same tree it prints the same counts.
- [x] A test of the count command with invented files: a function over the threshold is reported with its file and line, a function under it is not, a comment line is counted and a `//` inside a string is not.
- [x] The step of the linters is settled: the lints named with their source and date, or the finding that they do not exist.
- [x] `knowledge/conventions.md` names Clean Code as the template does, names the checklist of the decision as mandatory, and with `CLAUDE.md` points to the decision. The check of the links passes.
- [x] No file of `src/` or `src-tauri/src/` is changed by this issue.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## What was done (2026-12-05)

- **The decision** is `knowledge/decision-clean-code.md`: 21 rules with a broken and a kept example each, what of the book does not hold, the thresholds, the kinds of comments, the way of a decision that lives in a comment, the baseline, the linters and the checklist.
- **The count command** is `scripts/count-code.mjs` with `scripts/code-kinds.mjs` (comment, string or code) and `scripts/code-functions.mjs` (the functions), its test `scripts/count-code.test.mjs`. It was first one file of 749 lines, over the threshold it sets, and was split.
- **Decided on the owner's behalf**, each marked so in the decision: the four thresholds for code and for tests, the five questions on comments (a doc comment that repeats its name goes, on a command too, the number of an issue goes, the notes a tool needs stay with their reason where the tool reads it, the same kinds hold in tests, CSS and configuration, with the head of a group of tokens kept), and that the markup of a component counts into its length.
- **How it was read.** Eleven subagents read one section each and one read the pages of the linters. Every example in the decision was opened by the session itself before it was written down. Two reports were corrected by that: the text for the closed set of an export stands in `commands/export.rs:29`, not in `export.rs`, and the copies of `ready` are 30, not 9.
- **Open, named in the decision under "The linters":** the groups of `too_many_lines` and `too_many_arguments` and whether `too_many_lines` leaves out comments were not confirmed at the source, and the options of three rules of oxlint were not read. #185 reads them when it decides how the thresholds are held.
- **The chain:** #174 was not started by this session. The app refuses a start that no word of the owner asked for in that session, so #174 waits as a proposed session with the brief of "When it is done", and `issues/README.md` says so.
- **A finding beside the issue:** `npm ci` refuses the lock file with npm 12.2.2 ("Missing: @emnapi/core@2.0.0-beta.2 from lock file"). `npm install --no-package-lock` installed what the check needs, the lock file is unchanged. Not fixed here.

## When it is done

The owner decided on 2026-12-05 that the issues #173 to #185 run as a chain ("Kette in Issues"): each starts the next, so starting #173 is enough.

1. **Only after the merge.** The next issue is started when every item of "Done when" is ticked or marked with what is open, the check passed and the pull request of this issue is merged into `main`. The status of this issue stands in `issues/README.md` by then.
2. **Start #174.** The session starts one fresh session that takes nothing of this conversation along, on the model **Fable 5.2** (`claude-fable-5-2`), in this repository on the current `main`. In the Claude desktop app that is `start_session` with a fresh context and that model. Its brief, word for word:

   > Work issue #174 of finanzarchiv2 (`issues/174-clean-core-reading.md`) from the current `main`. Read `CLAUDE.md` and `knowledge/conventions.md` first, then follow the `issue-analysis` skill and the `implementation-workflow` skill. The owner is away and gave a free hand: decide alone, mark what you decided on the owner's behalf, and merge once the check passes. Follow the sections "How it is worked" and "When it is done" of the issue.

3. **Then this session ends.** It does not wait for the next one and does not work on #174 itself.
4. **Where the chain stops.** The next issue is not started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #174 covers. Then the session writes into `issues/README.md` at this issue why the chain stands and that #174 is the next to start, and tells the owner. The same holds where the session has no way to start another session.

## Out of scope

- Reading and changing the code: #174 to #184, one section each.
- Enforcing the thresholds in the check for good: #185.
- The vault: its template, its skills and a rule for every project. What this decision holds that is of use beyond this project is offered to the vault by the `knowledge-promotion` skill once #185 is done, and nothing of the vault is changed by these issues.
- Rules on architecture beyond what the chapters above carry. The split between core and window stays as `knowledge/decision-stack.md` has it.
