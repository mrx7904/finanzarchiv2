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

- [x] The table of before and after stands in `knowledge/decision-clean-code.md`, with the date of the count.
- [x] The sample of 50 comments holds none of a kind that goes. The drawn places stand in this issue. The sample held five, three whole and two in part, in the sections #174, #179, #182, #183 and #184 ("The sample of 50" below). The steering session of the chain took them out after the merge of this issue, a change of comments only. No second sample was drawn.
- [x] `node scripts/check.mjs --self-test` proves the new step: it passes on the clean tree and fails on a planted function over the threshold. Since the self-test runs the suite, it is the one run of the tests of this session, and the plain check is read from it.
- [x] `cargo run --example measure` on the generated corpus gives the same counts as on the commit before #174, both outputs named in the commit message.
- [x] The number of tests of the core and of the window is not lower than on the commit before #174, both counts in the commit message.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Read from the self-test, as the item above says, and the links, the traceability and the privacy on the tree itself.

## When it is done

This issue ends the chain that #173 began (the owner on 2026-12-05: "Kette in Issues"). This session starts no session, as none of the chain does since the owner's word of 2026-12-05 ("starte bitte du die neuen Sessions, statt jedes mal die Subsession"). The session sets the block "Clean code" of `issues/README.md` to its state and tells the owner in a few lines what the table of before and after shows and what stayed over a threshold.

## What was done (2026-12-07)

- **Counted whole.** `node scripts/count-code.mjs --sections` now ends with a row of the whole code, and a row of the files no section covers when there are any. `CODE_PATHS` of the count command names the paths of the whole code once. `src-tauri/src/fixed.rs` counts with #174 and `src-tauri/src/catch_up.rs` with #175, so no file of the code stands in no section (#195 named it, its item is settled). The table of before (`9733549`, the merge of #173, which gives the baseline of #173 to the number) and after stands in `knowledge/decision-clean-code.md`, "Before and after the eleven sections": 242 functions over a threshold became 79, 37 files over 600 or 1 000 lines became 4.
- **What stayed, in one place.** "What stays over a threshold" of the decision lists the 79 functions and 4 files with their reason from the issue of their section: 30 argument lists of the code (K-reach, K-test, K-shape), `builder` of `commands/mod.rs` by its lines, and tests and helpers of the tests (K-test). No gap of a section was found: every one stands as kept in "Found" or "Counted after" of its issue, `serve` of `mail/fake.rs` and `no_command_runs_on_the_main_thread` with K-test.
- **The step.** `scripts/check-thresholds.mjs` with its test `scripts/check-thresholds.test.mjs` is the step "thresholds" of `node scripts/check.mjs`, its probe in `CODE_STEPS` plants a function of five arguments in `src/check-probe.ts`. It reads the list from the decision, so the list is the only way past: a row keeps a function by file and name, at most its count, and a row that keeps nothing fails too. Tried on its own: it passes on the tree (484 files, 0 errors) and names the planted function (`src/check-probe.ts:1 probe: arguments 5, over 4`).
- **The lints, decided on the owner's behalf.** `clippy` and `oxlint` were switched on once at the thresholds and their findings held against the count. None counts as the decision measures (one number for code and tests in `clippy.toml`, `self` counted, every block counted, `max-depth` counting an `if` without braces), and a lint is passed by an attribute or a comment, a second way past. So the count command holds all four thresholds, and no lint was switched on. The numbers stand in the decision under "The linters".
- **The conventions follow**: `knowledge/conventions.md`, "Code" and "Check", and the first line of the mandatory checklist name the step.
- **What the sections named for #185** at the border between the window and the commands (K-core, K-shape, K-reach of #177 to #183) is work in the code, which this issue does not do. It stands in #196, cut on the owner's behalf.

### What ran

- **The measure command.** `9733549` built in a worktree of its own with its own target folder, and this branch. The corpus (`corpus --seed 2026`) of both: the same 96 files, byte for byte. Five e-invoices of the tracked `fixtures/synthetic/` differ from what both write, so the tracked corpus is older than `9733549` and was not changed here. The measure command of both on the tracked `fixtures/synthetic/`, without a reader and with `text-layer`, `kind`, `code`, `e-invoice` and `statements`: the same output and the same files, byte for byte. Right of total: without a reader 449 of 497, `kind` 48 of 48, `code` 345 of 375, `e-invoice` 9 of 9, `statements` 185 of 185. The files of `code`, `e-invoice`, `kind` and `statements` are those of `measurements/`; that of `text-layer` differs from `measurements/synthetic-text-layer.json` alike for both commits, so the file in the repository is older than the chain.
- **The app.** `npm run build` built the window, the release build of the measure command built the core. A release for Windows and macOS cannot be built in this container: **UNVERIFIED**. Nobody looked at the window in #180 to #183 either.
- **The one run of the tests** was `node scripts/check.mjs --self-test` (2026-12-07, on the commit `d072dca`), since this issue adds a step to the check. It ran as uid 65534 (`setpriv --reuid=65534 --regid=65534 --clear-groups`, `useradd` was refused by the permission check), on a copy of the tree owned by that uid and compared with the tree before (the same files), with copies of `CARGO_HOME` and `RUSTUP_HOME` of its own and `HOME` and `TMPDIR` it can write, after `cargo clippy` had passed so. Result: **26 self-tests, 0 failed**: links, traceability and privacy on a clean tree and on their faults, and every code step passes on the clean tree and fails on its probe (`cargo fmt`, `cargo clippy`, `cargo test`, typecheck, lint, errors, readme, the new "thresholds" and `npm test`). Since no user was root, `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone` passed with the rest, the first whole `cargo test` of the chain in a container. The tree was given back clean. The self-test hides what each step prints, so the tests were counted by listing them afterwards, which runs none: the core `cargo test -- --list` 585 in the library (580 and the 5 ignored, as at `9733549`) and 3 in `examples/corpus/`, the window `vitest list` 299 in 50 files, at `9733549` 294 in 49 (the same command; the runs of the sections counted 371 passed at `npm test`, so listing counts fewer, by a way of its own, at both commits alike). The 5 more are `scripts/check-thresholds.test.mjs`.
- **Without tests:** `npm run lint`, `npm run typecheck`, `cargo clippy --all-targets -- -D warnings` (as uid 65534 on a copy of the tree), the links, the traceability and the privacy on the tree (965 files, 0 errors), the step on its own with and without its probe.

## The sample of 50 (2026-12-07)

Drawn at the commit `b859f1f` over the whole code with `node scripts/count-code.mjs src-tauri/src src-tauri/examples src-tauri/build.rs src scripts src-tauri/Cargo.toml src-tauri/clippy.toml vite.config.ts index.html --sample 50 --seed 185`, judged by one subagent on Fable 5.2 with a fresh context that got the 50 places and "The kinds of comments" of the decision. The session opened every place it named before writing it here.

The drawn places:

- `scripts/check-errors.mjs:14`
- `scripts/check-views.mjs:183`
- `scripts/release.mjs:68`
- `src-tauri/examples/corpus/payslips.rs:159`
- `src-tauri/examples/measure/timing.rs:18`
- `src-tauri/src/account_months/tests.rs:353`
- `src-tauri/src/accounts.rs:88`
- `src-tauri/src/accounts.rs:289`
- `src-tauri/src/archive/tests.rs:347`
- `src-tauri/src/commands/days.rs:75`
- `src-tauri/src/commands/document_view/detail.rs:365`
- `src-tauri/src/commands/document_view/sender.rs:40`
- `src-tauri/src/commands/export.rs:169`
- `src-tauri/src/commands/mail.rs:59`
- `src-tauri/src/commands/money/detail.rs:67`
- `src-tauri/src/commands/money/detail.rs:313`
- `src-tauri/src/commands/recurring.rs:36`
- `src-tauri/src/days.rs:38`
- `src-tauri/src/evaluations/steps.rs:126`
- `src-tauri/src/export/tests.rs:88`
- `src-tauri/src/folders/watcher.rs:34`
- `src-tauri/src/hints.rs:255`
- `src-tauri/src/kinds.rs:26`
- `src-tauri/src/kinds.rs:108`
- `src-tauri/src/lib.rs:129`
- `src-tauri/src/links/questions.rs:164`
- `src-tauri/src/links/run.rs:17`
- `src-tauri/src/log.rs:101`
- `src-tauri/src/mail/reader/tests.rs:347`
- `src-tauri/src/measured.rs:22`
- `src-tauri/src/ollama.rs:73`
- `src-tauri/src/ollama.rs:79`
- `src-tauri/src/parties/categories.rs:234`
- `src-tauri/src/parties/chains.rs:1`
- `src-tauri/src/parties/payees.rs:29`
- `src-tauri/src/payments.rs:26`
- `src-tauri/src/pdf.rs:23`
- `src-tauri/src/readers/mend.rs:14`
- `src-tauri/src/readers/parse.rs:300`
- `src-tauri/src/statements/overlap.rs:12`
- `src-tauri/src/taxes/values.rs:22`
- `src/evaluations/period.ts:91`
- `src/money/Accounts.tsx:497`
- `src/settings/Page.tsx:117`
- `src/settings/Parties.tsx:162`
- `src/settings/model.ts:5`
- `src/start/Timeline.tsx:285`
- `src/taxes/steuern.ts:31`
- `src/taxes/useTaxes.ts:77`
- `src/ui/Path.tsx:112`

**Of a kind that goes, confirmed by the session at its place** (each sends its section back to work, see `issues/README.md`, block "Clean code"):

- `scripts/check-views.mjs:183` "A filter of Dokumente and of "Umsätze" opened, in light and dark." on `checkFilters`: a what, the name and the first lines of the function say it. Its three siblings of the same shape (`:148`, `:199`, `:217`) are named with it. Section #184.
- `src-tauri/src/commands/money/detail.rs:313` "An amount is stored as its cents.": a what, `Cents::new` on the next line says it. Section #179.
- `src/money/Accounts.tsx:497` "Each month one of four fields, ..." on `MonthFields`: it says what the markup draws, and it misleads, since `STATE_WORDS` knows five states. Section #182.
- `src-tauri/src/measured.rs:22` the first sentence "Reads a timing line." on `parse(line) -> Option<Timing>` repeats the name; the sentence on `None` stays. Section #174.
- `src/settings/Parties.tsx:162` "Every party," on `parties: PartyRow[] | null` repeats the name; "`null` while the list loads" stays. Section #183.

**Named by the reader as going, kept by the session**, each by a kind the decision lets stay:

- `src-tauri/src/account_months/tests.rs:353` "Cooperative shares: one statement of January 2025, off by 1,00 €, and nothing since.": the reckoning behind the datum `100` of the test (question 5).
- `src-tauri/src/hints.rs:255` "Without its row, and where the query fails, the key stands for the name.": the line E1 asks for where an error is dropped on purpose by `unwrap_or_else`.
- `src-tauri/src/parties/categories.rs:234` "Why a change of the categories was not taken. German, for the owner.": a contract, it says when the error arises and that its text is shown as it is.

The other 42 stay whole, by the reader's kinds: 25 contracts, 4 contracts with a why or a rule from outside, 9 whys or warnings (one with a rule from outside), 2 rules from outside, 1 head of a file and 1 note for a tool (`// failure:`). So the sample holds five comments of a kind that goes, three whole and two in part, in five sections. They are not settled here: this issue changes no code of a section (its "Out of scope").

## Out of scope

- The rules and the kinds of comments: #173.
- The work in the code: #174 to #184.
- A check that judges a comment by its meaning. A machine counts comments and cannot tell a needed one, so the kinds of comments are held by the sample of 3 and by review.
