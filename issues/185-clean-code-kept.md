# #185 Clean code is counted whole and kept by the check

**Goal:** After the eleven sections the whole code is counted once more against `knowledge/decision-clean-code.md`, and the check refuses a change that breaks a threshold, so the state does not wear off.
**Requirements**: FA-99, FA-100 · **Depends on**: #173, #174, #175, #176, #177, #178, #179, #180, #181, #182, #183, #184

At the owner's word on 2026-12-05 (the quotation stands in #173). The sections #174 to #184 each end with their own counts. This issue reads them together and makes the result hold.

## Required

1. **Counted whole.** The count command of #173 runs on the whole repository. The decision gets a table of before (the baseline of #173) and after per section: lines, comment lines, functions over each threshold.
2. **What stayed is in one place.** Every function, file or argument list that stays over a threshold stands in one list of the decision with its reason, taken from the issues of the sections.
3. **A sample across the sections.** 50 comments that stayed are drawn at random over the whole code and held against the kinds of comments. A comment of a kind that goes sends its section back to work.
4. **The check keeps it.** The thresholds become a step of `node scripts/check.mjs`: by the lints of `clippy` and `oxlint` where #173 found them, by the count command where it did not. The list of 2 is the only way past the step. The step gets its probe in `CODE_STEPS`, as `knowledge/conventions.md`, "Check", asks.
5. **Nothing changed for the owner.** The app is built and the numbers of the measure command on the generated corpus are the same as before #174.

## How it is worked

- **One session of its own.** This issue is worked in a fresh session that holds nothing of another issue, on the model **Opus 5.5** (`claude-opus-5-5`). The work is counting and one step of the check, the judgements were made in #173 and in the sections.
- **Reading by subagents.** The sample of requirement 3 is judged by one subagent on the model `fable` with a fresh context, since telling a needed comment is the judgement of #173: it gets the 50 places and the kinds of comments of the decision and answers per comment with its kind and stay or go. No other subagent is needed.
- **The tests run once.** The owner on 2026-12-05: "Pro Session nur max. 1 mal die Tests laufen". The session runs the whole suite (`node scripts/check.mjs`, and with it `cargo test` and `npm test`) at most once, at the end, when the work is finished and read through. Before that it uses only the steps that run no tests: `cargo fmt --check`, `cargo clippy`, `npm run typecheck`, `npm run lint` and the checks of links, traceability and privacy. Where that one run is red, the session fixes what it names and confirms with the failing tests by name, never with the whole suite again, and the commit message says what ran. No subagent runs tests. The self-test of the check (`--self-test`) runs the steps many times, so only an issue that changes a step of the check runs it, and there it is that one run. This narrows the standing approval of `knowledge/conventions.md`, "Commits", for the issues of this block.
- **One writer.** Only the session itself changes files. No subagent edits, and no two subagents are given the same file.
- **A report is no proof.** The session opens the place of every finding a subagent names before it writes the finding into this issue, and drops what it cannot see there.

The models are an estimate of 2026-12-05 from the kind of the work, not a measurement. Where a newer model of the same tier exists, it takes the place.

## Done when

- [ ] The table of before and after stands in `knowledge/decision-clean-code.md`, with the date of the count.
- [ ] The sample of 50 comments holds none of a kind that goes. The drawn places stand in this issue.
- [ ] `node scripts/check.mjs --self-test` proves the new step: it passes on the clean tree and fails on a planted function over the threshold. Since the self-test runs the suite, it is the one run of the tests of this session, and the plain check is read from it.
- [ ] `cargo run --example measure` on the generated corpus gives the same counts as on the commit before #174, both outputs named in the commit message.
- [ ] The number of tests of the core and of the window is not lower than on the commit before #174, both counts in the commit message.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## When it is done

This issue ends the chain that #173 began (the owner on 2026-12-05: "Kette in Issues"). This session starts no session, as none of the chain does since the owner's word of 2026-12-05 ("starte bitte du die neuen Sessions, statt jedes mal die Subsession"). The session sets the block "Clean code" of `issues/README.md` to its state and tells the owner in a few lines what the table of before and after shows and what stayed over a threshold.

## Out of scope

- The rules and the kinds of comments: #173.
- The work in the code: #174 to #184.
- A check that judges a comment by its meaning. A machine counts comments and cannot tell a needed one, so the kinds of comments are held by the sample of 3 and by review.
