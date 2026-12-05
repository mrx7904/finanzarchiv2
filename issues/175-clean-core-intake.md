# #175 The core that takes documents in is clean

**Goal:** Every file of the modules of the archive file, the intake and what comes in by itself keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src-tauri/src/`: `archive`, `documents`, `intake`, `folders`, `downloads`, `mail`, `orders`, `log`, `background`, `tray`, `menu`, `lib`, `main`, `testing`, each with its tests.

Counted on 2026-12-05: 12 019 lines, 745 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

## Required

1. **Read first.** Every file of the section is read against every rule of `knowledge/decision-clean-code.md`. The findings are written into this issue under "Found" before a line is changed: the file, the rule, the place, in the words of the rule.
2. **Every finding is settled.** It is fixed, or it stays with its reason beside it in "Found". "Too much work" is no reason.
3. **Comments.** Every comment of the section is held against the kinds that stay. What a name can say moves into the name. A decision that stands only in a comment and in no `knowledge/decision-*.md` moves there before the comment goes. Code that is commented out goes.
4. **Nothing the app does changes.** No user-facing string, no query result, no stored value and no log line changes. A test changes only where a name it uses changed. No test is removed and no assertion is weakened.
5. **A fault is not fixed on the way.** Wrong behaviour found while reading becomes an issue of its own, cut by the `issue-writing` skill, and is named in "Found".
6. **A name that reaches out.** A rename that reaches into another section is made there too in the same change, and only the rename.

## How it is worked

- **One session of its own.** This issue is worked in a fresh session that holds nothing of another issue, on the model **Fable 5.2** (`claude-fable-5-2`). The judgement is the risk here: which comment carries a why that stands nowhere else, and whether a function cut in two still does the same. In these modules many decisions stand only in comments.
- **Reading by subagents.** Step 1 of "Required" is done by subagents that only read (type `general-purpose`, model `sonnet`, since `Explore` reads excerpts and a file is to be read whole), run beside each other, each with the files of one module or folder of the section and at most about 3 000 lines. The brief of each holds the path of `knowledge/decision-clean-code.md`, its files, and the form of the answer: per finding the file, the line, the rule in the words of the decision and one sentence of what breaks it, and per comment that seems of a kind that goes its file and line. It says that nothing is to be changed.
- **The tests run once.** The owner on 2026-12-05: "Pro Session nur max. 1 mal die Tests laufen". The session runs the whole suite (`node scripts/check.mjs`, and with it `cargo test` and `npm test`) at most once, at the end, when the work is finished and read through. Before that it uses only the steps that run no tests: `cargo fmt --check`, `cargo clippy`, `npm run typecheck`, `npm run lint` and the checks of links, traceability and privacy. Where that one run is red, the session fixes what it names and confirms with the failing tests by name, never with the whole suite again, and the commit message says what ran. No subagent runs tests. The self-test of the check (`--self-test`) runs the steps many times, so only an issue that changes a step of the check runs it, and there it is that one run. This narrows the standing approval of `knowledge/conventions.md`, "Commits", for the issues of this block.
- **One writer.** Only the session itself changes files. No subagent edits, and no two subagents are given the same file.
- **A report is no proof.** The session opens the place of every finding a subagent names before it writes the finding into this issue, and drops what it cannot see there.
- **A second pair of eyes before the commit.** One subagent with a fresh context on the model of the session (`fable`) reads the finished `git diff` with one question: does anything the app does change, a string, a query, a stored value, a log line or an assertion. It gets the diff and requirement 4, not the story of the work. What it finds is settled before the check runs.

The models are an estimate of 2026-12-05 from the kind of the work, not a measurement. Where a newer model of the same tier exists, it takes the place.

## Done when

- [ ] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [ ] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [ ] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [ ] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [ ] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## When it is done

The owner decided on 2026-12-05 that the issues #173 to #185 run as a chain ("Kette in Issues"): each starts the next, so starting #173 is enough.

1. **Only after the merge.** The next issue is started when every item of "Done when" is ticked or marked with what is open, the check passed and the pull request of this issue is merged into `main`. The status of this issue stands in `issues/README.md` by then.
2. **Start #176.** The session starts one fresh session that takes nothing of this conversation along, on the model **Fable 5.2** (`claude-fable-5-2`), in this repository on the current `main`. In the Claude desktop app that is `start_session` with a fresh context and that model. Its brief, word for word:

   > Work issue #176 of finanzarchiv2 (`issues/176-clean-core-checks-and-links.md`) from the current `main`. Read `CLAUDE.md` and `knowledge/conventions.md` first, then follow the `issue-analysis` skill and the `implementation-workflow` skill. The owner is away and gave a free hand: decide alone, mark what you decided on the owner's behalf, and merge once the check passes. Follow the sections "How it is worked" and "When it is done" of the issue.

3. **Then this session ends.** It does not wait for the next one and does not work on #176 itself.
4. **Where the chain stops.** The next issue is not started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #176 covers. Then the session writes into `issues/README.md` at this issue why the chain stands and that #176 is the next to start, and tells the owner. The same holds where the session has no way to start another session.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #176, #177, #178, #179, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
