# #184 The scripts, the examples and the build files are clean

**Goal:** Every file of the scripts of the check and the release, the corpus and the measure command keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`scripts/`, `src-tauri/examples/`, `src-tauri/build.rs`, and the comments of `src-tauri/Cargo.toml`, `src-tauri/clippy.toml`, `vite.config.ts` and `index.html`.

Counted on 2026-12-05: 5 219 lines, 337 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

## Required

1. **Read first.** Every file of the section is read against every rule of `knowledge/decision-clean-code.md`. The findings are written into this issue under "Found" before a line is changed: the file, the rule, the place, in the words of the rule.
2. **Every finding is settled.** It is fixed, or it stays with its reason beside it in "Found". "Too much work" is no reason.
3. **Comments.** Every comment of the section is held against the kinds that stay. What a name can say moves into the name. A decision that stands only in a comment and in no `knowledge/decision-*.md` moves there before the comment goes. Code that is commented out goes.
4. **Nothing the app does changes.** No user-facing string, no query result, no stored value and no log line changes. A test changes only where a name it uses changed. No test is removed and no assertion is weakened.
5. **A fault is not fixed on the way.** Wrong behaviour found while reading becomes an issue of its own, cut by the `issue-writing` skill, and is named in "Found".
6. **A name that reaches out.** A rename that reaches into another section is made there too in the same change, and only the rename.

## How it is worked

- **One session of its own.** This issue is worked in a fresh session that holds nothing of another issue, on the model **Opus 5.5** (`claude-opus-5-5`). The rules are fixed by then and the files stand apart from the app, so the strongest model is not needed.
- **Reading by subagents.** Step 1 of "Required" is done by subagents that only read (type `general-purpose`, model `sonnet`, since `Explore` reads excerpts and a file is to be read whole), run beside each other, each with the files of one module or folder of the section and at most about 3 000 lines. The brief of each holds the path of `knowledge/decision-clean-code.md`, its files, and the form of the answer: per finding the file, the line, the rule in the words of the decision and one sentence of what breaks it, and per comment that seems of a kind that goes its file and line. It says that nothing is to be changed.
- **The tests run once.** The owner on 2026-12-05: "Pro Session nur max. 1 mal die Tests laufen". The session runs the whole suite (`node scripts/check.mjs`, and with it `cargo test` and `npm test`) at most once, at the end, when the work is finished and read through. Before that it uses only the steps that run no tests: `cargo fmt --check`, `cargo clippy`, `npm run typecheck`, `npm run lint` and the checks of links, traceability and privacy. Where that one run is red, the session fixes what it names and confirms with the failing tests by name, never with the whole suite again, and the commit message says what ran. No subagent runs tests. The self-test of the check (`--self-test`) runs the steps many times, so only an issue that changes a step of the check runs it, and there it is that one run. This narrows the standing approval of `knowledge/conventions.md`, "Commits", for the issues of this block.
- **One writer.** Only the session itself changes files. No subagent edits, and no two subagents are given the same file.
- **A report is no proof.** The session opens the place of every finding a subagent names before it writes the finding into this issue, and drops what it cannot see there.
- **A second pair of eyes before the commit.** One subagent with a fresh context on the model of the session (`opus`) reads the finished `git diff` with one question: does anything the app does change, a string, a query, a stored value, a log line or an assertion. It gets the diff and requirement 4, not the story of the work. What it finds is settled before the check runs.

The models are an estimate of 2026-12-05 from the kind of the work, not a measurement. Where a newer model of the same tier exists, it takes the place.

## Found

Read on 2026-12-07 at the commit `26f61ea`, before a line was changed. Four subagents (Sonnet) read the files whole, each one folder or file group: the scripts of the check and the release, the count command with its two modules, its test and the build files, `examples/corpus.rs`, `examples/measure.rs`. The session read every file itself and opened each place they named. Dropped as not seen at its place, or no finding: "depth 4" of `checkPrivacy` (the count command gives 3), `tips` of `check-views.mjs` over 60 lines (it has 60), `afterQuoted` over 4 arguments (it has 4), `--payslip-faults` deleting the corpus (its use in `knowledge/decision-corpus.md` gives it a folder of its own with `--out`), "a doc that repeats its name" on comments that state a contract.

**Counted before** with `node scripts/count-code.mjs scripts src-tauri/examples src-tauri/build.rs src-tauri/Cargo.toml src-tauri/clippy.toml vite.config.ts index.html`: 17 files, 6 172 lines (217 in tests), 383 comment lines (272 of them doc comments), 214 comments, 204 functions, 16 of them in tests. Over a threshold: 15 functions by lines, 6 by arguments, 3 by depth, 3 files (`check-views.mjs`, `corpus.rs`, `measure.rs`). Tests: 11 in `scripts/count-code.test.mjs` (`it`), 3 in `examples/corpus.rs` (`#[test]`).

**How a finding is settled.** Each line ends with what was done with it. K-test, K-stored and K-does mean what #174 says. Two more, decided on the owner's behalf for this section:

- **K-run**: the script runs only where this container cannot run it (`release.mjs` builds, signs and uploads on Windows and macOS), so a change to its order of steps could not be proved by a run. Its comments are cleaned, its code stays.
- **K-place**: `-1` or `0` for "no place" in the scanners of the count command follows `indexOf`, which every caller there compares the same way. A type for it would change every line of the two scanners and prove nothing more.

**Decided on the owner's behalf for this section.** The examples and the scripts are code like any other (`knowledge/decision-clean-code.md`, the head). A long function of `measure.rs` is cut into named steps that print and write in the order they did. `measure.rs` becomes the folder `examples/measure/` with `main.rs`, Cargo finds it by the same name, so `npm run measure` stays. `check-views.mjs` stays the command and its parts move to `scripts/check-views/`. What the corpus writes stays byte for byte, which a run of the example before and after proves (in this container two scans, `rechnung-17.pdf` and `rechnung-23.pdf`, differ from those in `fixtures/synthetic/` before any change, as the JPEG of a rendered page depends on the machine; before and after are compared on the same machine). The faults found go to #195.

### The whole section

- Comments, in every file: the number of an issue or of a requirement (`check.mjs` 3, 9 to 11, 128, 154, 180, 211, 216; `check-errors.mjs` 2; `check-readme.mjs` 2; `release.mjs` 4, 69; `check-views.mjs` about 60 places; `count-code.mjs` 3, 8; `code-functions.mjs` 2; `code-kinds.mjs` 2; `Cargo.toml` 44, 47, 61, 65; `corpus.rs` 1, 10, 437; `measure.rs` 1, 20, 25 and about 30 doc comments), history ("since #84", "as before #96", "that #48 added", "until #15 reads it as an image", "read on 2026-11-25", "checked at crates.io on 2026-12-01"), a what or a doc that repeats its name (`check.mjs` 8 to 12, 211, 216; `check-errors.mjs` 38; `check-readme.mjs` 13; `corpus.rs` 238, 683, 822; `measure.rs` 68, 189, 445, 620, 634, 755), markers of a step (`check.mjs` 23, 54, 70, 128, 180, 258; `corpus.rs` 483, 509, 523, 543, 565), a comment on the wrong item (`check-views.mjs` 334 describes `FLICKER`, 789 stands alone in an empty branch; `vite.config.ts` 5 belongs to `server`), where test data come from (`check.mjs` 145, `measure.rs` 1770). → fixed: each goes or is cut to the part that stays. Decisions that stood only in a comment moved first, see "Decisions that stood in comments"
- Lint: `#![allow(clippy::print_stdout, clippy::print_stderr)]` with its reason in a comment above (`corpus.rs` 11, `measure.rs` 26). → fixed: `#![expect(.., reason = "..")]`, in `corpus.rs` for `print_stdout` only, since it prints nothing to stderr and an unmet expectation fails the check
- V1, the scripts: the call of the entry stands last and the helpers above it (`check.mjs`, `check-errors.mjs`, `check-readme.mjs`, `check-views.mjs`, `count-code.mjs`, `code-functions.mjs`, `code-kinds.mjs`, `fetch-pdfium.mjs`). → kept: a module of Node runs from top to bottom, the constants a function reads stand above the line that calls it, and the call of `main` at the end is that line. In Rust (`corpus.rs`, `measure.rs`) → fixed: `main` and the steps it calls stand above what they call
- S1: `const ROOT = path.resolve(..)` in six scripts, the guard "run as a command" in three. → fixed: `scripts/root.mjs` with `ROOT` and `isCommand`

### `scripts/check.mjs`

- N1: `number` at 95 is a match, `index` at 109 the text of `issues/README.md`. N4: `check` at 147 hides the function `check`. → fixed: `digits`, `indexText`, `checkDigits`
- F4: `runStep(root, step, quiet)` (226), `expect(name, errors, shouldFail)` (285). → fixed: `runStep` takes the `stdio` it hands on; `passes` and `fails` in the self-test
- F5: `presentSteps` (235) also fetches PDFium. → fixed: `fetchPdfiumFor(root, steps)`, called where the steps were asked before, so the fetch prints at the same moment. `check` (260) counts and prints. → kept: it is the run of the command, its print is what it does
- D1: `probeIban` gives "" when no check digit fits (151). → kept: every BBAN has a check digit from 2 to 98, so the "" is never reached and the self-test proves the IBAN is found
- S2: `55` (137), the value of "A" in an IBAN less 10. → fixed: `LETTER_OFFSET`. `2` and `99` (147) → kept: the range of check digits of ISO 13616, the loop names it
- Faults: a link with a broken `%` ends the check with a stack trace (63), a failed fetch of PDFium too (238). → #195

### `scripts/check-errors.mjs`

- Depth 4 in `uncheckedCalls` (39). F1, the steps "handed to a helper", "marked", "the names of the answers" can be named. → fixed: `handedToHelper`, `marked`, `answersOf`; the helpers stand below the function that calls them
- N1: `reads(name)` gives a pattern. → fixed: `readingOf`. S2: `80`, `400`, `10`, `2` (43, 50, 55, 46). → fixed: named
- Fault: the 80 characters before a call can miss its `const` or helper, a false finding, never a missed one (43). → #195

### `scripts/check-readme.mjs`

- D1: `stand` gives "" for a missing section (16). → fixed: `null`
- Faults: the pattern of a view needs the keys in one order (24), the version and a view are found as part of a longer word (34, 36). → #195

### `scripts/release.mjs`

- F1: 70 lines of steps in the body of the module. F4: `run(.., { capture, mayFail })`. F5: `run` prints, runs and ends the process. N4: `folder` of `pdfsIn` hides `folder`. D1: `?? ""` for an app not found (85). S1: PDFium is fetched again after the check fetched it (56). S2: `1024`. → kept: K-run
- Faults: a failing copy or probe leaves the dmg mounted and the folder behind (84 to 91), a dmg without an app copies its root (85), `includes(version)` takes "10.1.0" for "0.1.0" (62). → #195

### `scripts/fetch-pdfium.mjs`

- Only the date of a comment (21), which stands in `knowledge/decision-pdf.md`. → fixed

### `scripts/check-views.mjs`

- M1: 860 lines of five reasons: the rules run in the page, the plants of the self-test, the client of DevTools and the search for a browser, the probes, the run over views, sizes and themes. → fixed: `scripts/check-views/rules.mjs`, `plants.mjs`, `browser.mjs`, `probes.mjs`; `check-views.mjs` keeps the run
- F1, lines and depth: `main` (435), 400 lines, depth 6. → fixed: `pageTarget`, `sessionOf`, `plantsFound`, `checkAll`, `checkViews`, `tablesAt`, `checkFits`, `checkFilters`, `checkZusammenhang`, `checkStates`; the empty branch of `--still` becomes the condition it stood for. The probes take the session (`open`, `evaluate`, `send`) the closures of `main` reached
- F1: `rulesFor` (139) is one text of fifteen rules. → fixed: each rule a part with its name, joined in the same order to the same text. The comments inside the script of the page that only said what a part checks went with it; the script runs as before
- F5: `fluid` pushes into `findings` and gives back its own (563). → fixed: it gives back both, the one it pushed first
- F4: the probes take `plant` and the self-test passes the fault (479 and more). → kept: the plant is the fault the same probe must find, two functions would be two probes that can drift apart
- N1: `click`, `CHOSEN`, `SIDEWAYS` hold the text of a script. → fixed: `clickScript`, `CHOSEN_SCRIPT`, `SIDEWAYS_SCRIPT`. `still`, `scrolling`, `long` (479, 506, 618) → fixed: `pageAskedOnce`, `pagesAskedWhileScrolling`, `categoryListKeepsItsPlace`; the words they print stay
- N3: `SIZES`, `PLANT_SIZE`, `DRAG.views`, `TIPS.places` by position. → kept: each is destructured into names where it is read, a table of the decision of the views
- S1: the selector of the list of Dokumente nine times. → fixed: `DOCUMENT_ROWS`. The print "ok / FAIL" six times in the self-test → fixed: `report`. `"5000"` beside `FLUID.rows` → fixed. The ports twice → fixed: `VITE_PORT`, `DEVTOOLS_PORT`
- S2: the numbers of the rules in the page (165, 171, 188, 199, 281) and of the waits (451, 470). → kept: each is a limit of `knowledge/decision-views.md` that the finding it prints states with its unit; the waits are named where they stand by the loop around them
- Faults: a missing token makes the rules of the row width pass in silence (42), `evaluate` drops an error of the page (476), `--still` runs every probe and skips only the views, as its use does not say (18, 788), the browser is started without `--no-sandbox` and so fails as root. → #195

### The count command (`count-code.mjs`, `code-functions.mjs`, `code-kinds.mjs`, `count-code.test.mjs`)

- N1: `number` (281) gives a text. → fixed: `spaced`. `after` (`code-kinds.mjs` 23). → fixed: `afterNext`. N2: `open` is a place, a stack, a count and a comment; `code` and `tests` in `report` beside the text of the code. → fixed in `report` (`limits`) and in `balanced` and `afterNestedComment` (`openers`, `depth`); kept where `open` is the place of an opening bracket, which is one meaning
- F4: `walk(folder, deep)` (193). → fixed: `walk` and `filesIn`. `afterQuoted(.., oneLine)` → fixed: `afterQuoted` and `afterQuotedOnLine`
- F5: `isTestModule` keeps what it found in `declaredAsTests`. → kept: the map only keeps an answer, a second call answers the same
- D1: `-1` and `0` for "no place" in the scanners. → kept: K-place. D2: the language as text. → kept: the five texts are the keys of `LANGUAGES` and `PLAIN`, a table the reader sees whole
- S1: the step "bracket, body, end" three times in `code-functions.mjs` (115, 134, 149). → fixed for the two that are the same: `bodyOf`; the third, of a method, finds its body after a space and is another step. The pattern of `#[cfg(test)] mod` twice (100, 122). → fixed. S2: `160`, `2000`, `200`, `400`, `12`, `40`. → fixed: named
- T1, T2: the tests that prove several things, the one folder all tests write into. → kept: K-test. The issue number in the name of the `describe` → fixed, a rename
- E1: a path that does not exist is passed over (206). → kept: K-does, the count of a missing folder is 0 and `--sections` counts paths that may be gone. Named in #195
- Faults: `src-tauri/src/fixed.rs` and `catch_up.rs` stand in no section; the depth of a function counts the branches of its closures too, which its test holds (`count-code.test.mjs` 70); JSX text and TypeScript methods with a return type and arrows with a bracketed return type are read wrong; a blank line splits a block comment. → #195

### `src-tauri/build.rs`, `Cargo.toml`, `clippy.toml`, `vite.config.ts`, `index.html`

- The comment of `build.rs` stands above `main`, its why is the block for Windows. → fixed: it stands above the block, without the version of `tauri-build`, which `Cargo.toml` pins. `/WX` has no why → kept: no record of the repository gives its reason, and a reason guessed here could mislead
- `Cargo.toml`: numbers of issues and "checked at crates.io on 2026-12-01", which stands in `knowledge/decision-stack.md` and `decision-background.md`. → fixed
- `clippy.toml`, `index.html`: nothing. `vite.config.ts`: the comment on the wrong item → fixed

### `src-tauri/examples/corpus.rs`

- M1: 1 016 lines of four reasons: the PDF, the invoices, the payslips, the statements. → fixed: the folder `examples/corpus/` with `main.rs` (the seed, the folders, the writer), `pdf.rs`, `invoices.rs`, `payslips.rs` and `statements.rs`
- S1: `text_pdf` and `pages_pdf` are the same PDF for one page and for several (129, 823). → fixed: one `pages_pdf`, a page is one entry, written with the same objects in the same order. The regular payslips build their deductions and truth as the faulty ones do (`deductions_of`, `payslip_truth`); the keys of a truth file are sorted when written, so the files stay byte for byte. The five layouts of the faulty payslips write their rows with the same loop (512 to 581), the amounts and the head twice (391 to 412, 443 to 474). → fixed: `deductions`, `payslip_head`, `rows_at`
- F1, lines: `invoices` (272, 69), `payslip_faults` (441, 150), `statements` (609, 63), `layout_a_pages` (709, 71). → fixed: one function per layout, `draw_invoice`, `invoice_texts`, `draw_bookings`
- F3: `factur_x` 7, `layout_a_pages` 7, `unknown_layout` 7, `layout_a_head` 5. N3: a booking as `(Date, &str, i64, &str)`, read as `.0` and `.2`. → fixed: `Invoice`, `Statement`, `Booking`
- N1, N2, N4: `day` gives a text, `printed_on` a date beside `printed` a text, `finish` adds pages, catalog and trailer, the argument `text_pdf` hides the function, `out` is a writer, bytes and pages. → fixed: `printed_day`, `finish` gone with `text_pdf` (`page_of` and `close` in its place), `page_pdf`, `writer`, `words`; the functions that write are named by a verb (`write_invoices`, `write_payslips`, `write_payslip_faults`, `write_statements`); `bytes` in a test stays (K-test)
- S2: 595 and 842, 1240, 80, 14 days, "131400". → fixed: `A4_WIDTH`, `A4_HEIGHT`, `SCAN_WIDTH`, `JPEG_QUALITY`, `PAYMENT_DAYS`, `DE_AS_DIGITS`, `INVOICES`, `STATEMENTS`, `BOOKINGS_PER_PAGE`, `SAVING`. The places on a page, the invented rates and ranges of the amounts → kept: a place of a drawn line, or an invented number that only the corpus knows, named by the field beside it
- D1: `""` for no rate in a table (488), `unwrap_or` on conversions that cannot fail. → kept: the empty rate is the empty cell the page prints; the conversions are of numbers below 100. D2: kinds and layouts as text → kept: K-stored, the truth files of `fixtures/synthetic/` hold them
- E1: `let _ = fs::remove_dir_all` (874, 904). → fixed: a line says a folder not there yet is nothing to empty. `unwrap_or_else(|_| panic!(..))` → kept: an example ends with its sentence, the cause is not needed to fix a folder that cannot be written
- T1: the tests prove several things. → kept: K-test
- Faults: no invoice is drawn in December (`1 + below(11)`, 277); the unknown layout prints the period from the first of the month, its truth from the day before (657, 805); a Factur-X invoice whose catalog is not found keeps `e_invoice: true` (249). → #195

### `src-tauri/examples/measure.rs`

- M1: 2 682 lines of nine reasons. → fixed: `examples/measure/` with `main.rs` (the choice of the reader), `tally.rs` (`Tally`, `count`, `count_fields`, `report`, `write`, the documents of the corpus and their lines), `open.rs` (the copy, the database read only, the model, the budget), `text.rs` (text layer, kind, code, e-invoice), `model.rs` (model and image), `checks.rs`, `statements.rs` (with the CSV files), `timing.rs` (commands, pages, list, log, waiting), `archive.rs` (chat, hints, balances, salary, recurring, accounts), `mail.rs` (downloads, mail, `MeasureBook`), `categories.rs` (with the invented parties)
- F1, lines: `main` (2475, 208), `measure_commands` (2176, 248), `measure_accounts` (1447, 147), `measure_chat` (1133, 128), `measure_checks` (758, 114), `measure_statements` (876, 113), `measure_mail` (1663, 105), `measure_image` (668, 86), `measure_categories` (2028, 79), `archive_code` (261, 77). → fixed: each cut into named steps that run, print and write in the same order
- F3: `run_model` 5, `measure_image` 5. F4: `archive: Option<&str>` chooses between two measurements (635, 876). → fixed: `Source::Corpus` and `Source::Archive`, and `Vision` with the model and the width
- Depth 4 in `measure_statements` (876). → fixed by the cut
- S1: the copy of the archive opened and refused 8 times, read only 6 times, the model 3 times, "today" 6 times, `readers::Input` 3 times, the line of a page 2 times, the count of a tally at about 30 places, the loop over the fields of a truth 4 times, the invoice fields 2 times, "Zeitbudget erreicht" 5 times, the usage of `--archive` 11 times and of `--model` 6 times. → fixed: `open_copy`, `open_read_only`, `model_or_exit`, `unload`, `utc_today`, `input_of`, `line_of`, `document_ids`, `count`, `count_fields`, `INVOICE_FIELDS`, `OUT_OF_TIME`, `Args::required`, `Args::archive`, `Args::model_name`, `Args::number`, `print_counts`, `FILED_TO_LINK`
- N1, N2, N4: `measure` (97) is the text layer, `kind` holds a tally (709), `documents`, `readers` and `pages` hide modules (268, 279, 679), `count` is a closure twice in one function. → fixed: `measure_text_layer`, the tally of the kind counted by `count`, `found` for the hints, `kind_readers`, `page_count`, `count_sql`, `payment` for a recurring payment
- N3: `InventedParty` as a tuple of six (1773), the reasons of a check as a tuple of four (840). → fixed: structs with fields; the comment that named the positions goes. `(PathBuf, Value)` from `documents` → kept: named where it is taken apart (`for (pdf, truth)`)
- F5: `ModelRun::ask` asks and notes; `report` and `ModelRun::result` build and print. → kept: K-does, the order of the lines printed is the output of the command; their doc comments say what they print
- D1: `-1.0` for a failed time (2213), `-1` for a failed count (2327, 2353), `"?"` (2084). → kept: K-does, the numbers are what the files of `measurements/` hold. Named in #195. `party: 0` (2052) → kept: the invented party has no id in an archive, and the core reads the field only to store a choice, which the measurement never does. `i64::MIN` for a missing truth (930) → fixed: the two values compared as `Option`, which gives the same answer for every truth the corpus has. `""` for no rhythm in the invented parties → fixed: `Option`
- D2: the reader as text, the verdicts of the core read by their German words (1634, 2130). → kept: K-does, the reader is the word typed on the command line; the verdicts are the sentences the core gives
- E1: `let _ =` on the steps that ready a copy (776 to 780, 1272, 1409, 1455, 2309), on `enqueue` (2394), on unloading the model. → fixed: one line says why for each group: a step that fails leaves the copy as it was and the count shows it; the counts stand whatever becomes of the model after (`unload_quietly`). `unwrap_or_default` on a failed query → kept: K-does, named in #195
- S2: `1280`, `2560`, `45` and `66`, `200`, `0..3`, `0..5`, `1200`, `% 20`, `25`, `date(2100, 1, 1)`, `date(9999, 12, 31)`, `spending[2]`. → fixed: named
- S3: `None => false` (1236) after `retain` removed every `None`; `kind` selected and not read (269). → fixed: the questions keep only those with an answer as `Expected`; the query asks for `id`
- V1: `report`, `write` stand far below their callers, `Expected` and `MeasureBook` away from theirs. → fixed with the files
- Faults: an error of the chat counts as right where nothing is expected (1234); a failed render or list is timed as if it succeeded (1096, 1121); an unknown reader measures the text layer, `--archive` with another reader counts kinds (2652, 2665); PDFium is needed by readers that do not use it (2502); `CORPUS_PRIVATE` is read for four readers only (2674); `.PDF` is taken by one reader and not by another (2369, 396); the import waits 1 200 s without saying it was cut. → #195

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says (`owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date, `#\d+`), every hit read and held against the decision `CLAUDE.md` routes its topic to:

- The public senders of PayPal and Amazon may stand in the repository (`check.mjs` 154, the owner's word of 2026-11-26): stood in no decision. → moved to `knowledge/decision-public-repository.md`, "Enforcement"
- The commands of Start and of "Auswertungen" answer within 100 ms on the owner's archive (`measure.rs` 2253, 2268): stood in no decision. → moved to `knowledge/decision-corpus.md`
- The GPU budget of 15 minutes and the 14 minutes of `MODEL_BUDGET` (`measure.rs` 442): `knowledge/decision-model.md` names the 15. The minute between them is the margin to unload the model. → the why stays at the constant, without the owner's word
- The README keeps up, a lesson of 1.0 (`check-readme.mjs` 3): `knowledge/conventions.md`, "Documentation"
- A release is a draft the owner publishes, no GitHub Actions (`release.mjs` 11, 13; `check.mjs` 13): `knowledge/decision-local-builds.md`
- The probe of the built app with every PDF of the corpus (`release.mjs` 69): `knowledge/decision-pdf.md`, "Proved before every release"
- The digests of PDFium read on 2026-11-25 (`fetch-pdfium.mjs` 21): `knowledge/decision-pdf.md`
- The rules 2, 4 and 11 of the views (`check-views.mjs`): `knowledge/decision-views.md`, named with their file where a comment keeps them
- One instance, starting with the computer, versions checked on 2026-12-01 (`Cargo.toml` 44, 47): `knowledge/decision-background.md` and `decision-stack.md`
- A problem goes to the log, an example prints (`Cargo.toml` 61, `corpus.rs` 10, `measure.rs` 25): `knowledge/conventions.md`, "Rust"
- Layout A, the table of the owner's bank (`corpus.rs` 606): `knowledge/decision-statements.md`
- The payslips with faults written apart (`corpus.rs` 437): `knowledge/decision-corpus.md`
- A result of the measure command holds counts, never a value (`measure.rs` 5): `knowledge/decision-corpus.md` and `decision-public-repository.md`

### Faults named, not fixed

The faults of every file above are cut into #195, one list per file.

### Counted after

**The count** (`node scripts/count-code.mjs` on the same paths): 37 files, 6 594 lines (217 in tests), 481 comment lines (385 of them doc comments), 312 comments, 295 functions, 16 of them in tests. Over a threshold: none, no function and no file. `--sections` gives the same numbers as before for #174 to #183, only the row of #184 changed. The comment lines by place, before → after: `scripts/` 226 → 248 (148 → 179 doc comments: the check, the count command and the check of the views lost their history and markers, the five new files of the views and `root.mjs` brought their heads and the docs of the named limits), `src-tauri/examples/` 145 → 221 (124 → 206 doc comments: `measure.rs` and `corpus.rs` became 16 files, each with the head that says what it holds, and the parts, structs and limits that were cut out carry the contract a name cannot), the build files 12 → 12 (the same lines, without their numbers of issues and their date). The number has no target (`knowledge/decision-clean-code.md`, "The baseline"): what went is every number of an issue, every date and every "since", the markers of steps and the docs that repeated a name; what came is the head of a new file and the unit or the "none" of a new piece. **A sample of 30 comments** that stayed, drawn with `--sample 30 --seed 184`, holds the heads of `check-errors.mjs` and `check-views.mjs`, contracts (`uncheckedCalls`, `sidebarViews`, the plants, the probes, `Text`, `close`, `scanned`, `Booking`, `Statement`, the salary, `Offered`, `context_of`, `as_truth`), whys ("End leads to the last of all rows", "the closed list of a filter, which is a listbox too", "The originals lie beside the real archive", "Only the time of the list counts here", "The answers are counted, whatever becomes of the model after"), the reasons of two settings of `Cargo.toml`, and none of a kind that goes.

**The tests.** 11 in `scripts/count-code.test.mjs` and 3 in `examples/corpus/main.rs` before and after, the same names; one `describe` lost "(#173)", a rename. 24 calls of `expect` and 7 lines of `assert` before and after. The test module of the corpus is the same text, moved with its file.

**The strings.** Every text between quotation marks of the section outside its tests was compared before and after by a script. No text the app, a script or an example prints changed. What differs: the paths of imports and of `tokens.css`; a format string that now names its value (`"{}.{field}"` for `"{kind}.{field}"` and the like), and the messages of a missing option, now one `"--reader {reader} braucht {flag} {what}"`, which print the same words; the selector of the rows of Dokumente and `5000` now drawn from `DOCUMENT_ROWS` and `FLUID.rows`; the ports from `VITE_PORT` and `DEVTOOLS_PORT`; texts that stood twice and now stand once (the names of the deductions, the fields of an invoice, "Zeitbudget erreicht", "Die Kopie des Archivs ließ sich nicht öffnen"); and the comments inside the script of the rules of the page. `src/bindings.ts` is unchanged.

**What ran to prove it, none of it a test:**

- The corpus (`cargo run --example corpus -- --seed 2026`, and with `--payslip-faults`) before and after: the same 96 and 18 files, byte for byte.
- The measure command, old binary from `26f61ea` and new: `text-layer`, `kind`, `code`, `e-invoice` and `statements` on `fixtures/synthetic/` give the same output and the same files; every reader that needs an option, called without it, gives the same message and exit code; every reader of a copy (`accounts`, `documents-list`, `page-timing`, `hints`, `balances`, `salary`, `recurring`, `commands`, `waiting`, `statements`, `kind` and `code` with `--archive`, `csv`, the e-invoices of `--files`, `mail`, `chat`, `categories`, `model` on the corpus and on a copy, `checks`, `image`, `downloads`, an unknown reader, `timing` without a log), each on a fresh empty archive with the model at a closed port, gives the same output, files and exit code once the times are masked.
- `scripts/check-errors.mjs` on every file of `src/`, and on a copy of each with every `// failure:` and `.error` removed: the same calls named before and after. Its run as a command: ok, as before.
- `node scripts/count-code.mjs src-tauri/src src --sample 40 --seed 3 --distribution`: the same output before and after, byte for byte.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run typecheck`, `npm run lint`, `node scripts/check-readme.mjs`: ok.

**The second reader** (one subagent on Opus 5.5 with a fresh context, the diff, the old files from git and requirement 4) compared every old function with its new place: the order of the draws and of the PDF objects of the corpus, the order of the readers, messages, queries and files of the measure command, the output and the self-test of the check, the findings of `check-errors.mjs`, the joined script of the rules and the probes of the check of the views, and the numbers of the count command. It found nothing that changes what a script or an example prints, writes, asks or exits with, and named four places that differ where no use reaches them, each settled as kept: `stand` gives `null` where it gave `""` for a README without "Stand", which its one caller reads alike (D1 above); the `describe` of `count-code.test.mjs` lost "(#173)", which question 3 of `knowledge/decision-clean-code.md` asks for and #180 to #183 count as a rename; `archive_code` asks `SELECT id` where it asked `SELECT id, kind` and dropped the kind, the same ids in the same order; and the balances and amounts of a statement are compared as `Option`, which differs only for an amount of `i64::MIN` against a truth without one.
**The check of the views** (`npm run check:views`, which runs no test, here with the Chromium of the container behind a small wrapper that adds `--no-sandbox`, since the container runs as root): on `main` (`26f61ea`, a clean worktree) 4 findings, on the branch the same 4 and no more: Konten and the page "Gehalt" of Auswertungen run out sideways at 960 × 600 by 34 and 20 px, in light and dark (#193). Its self-test (`-- --self-test`) gives the same 28 lines "ok" on both, each plant found with the same first finding. **The look itself is UNVERIFIED**: no picture of the window was looked at, and the window is no part of this section.

**The one run of the tests** was `node scripts/check.mjs --self-test` (2026-12-07, as root in a container, on the commit `4a248f5` with the code and the issues as they stand), since this issue changed the code of `scripts/check.mjs` and of `scripts/check-errors.mjs`, which the step "errors" runs; the self-test runs every step on the clean tree and on its probe, the tests among them, so it is that one run and `node scripts/check.mjs` was not run besides. A user who is not root could not be made here, the permission check refused `useradd`. Result: 24 self-tests, 1 failed. Passed: links, traceability and privacy on a clean tree and on their faults, and every code step on its probe and on the clean tree (`cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, `npm test`), except "cargo test passes on the clean tree". That one traces to `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, a test of #175's section that expects the system to refuse a folder, which root never is: run by its name from the test binary of that run it failed as root and passed as uid 65534 (`setpriv --reuid=65534 --regid=65534 --clear-groups`, `TMPDIR` a folder it can write; 1 passed, 585 filtered out). `main` fails the same test in such a container (#183: 579 passed, 1 failed, 5 ignored). The self-test hides what each step prints, so the counts of `cargo test` and `npm test` are not in this run, and that the other tests of `cargo test`, the three of `examples/corpus/` among them, passed is **UNVERIFIED** beyond the step: no code of the core changed, and what the corpus writes was compared byte for byte above. `npm test` passed on the clean tree, the 11 tests of the count command among them.

Since the self-test holds links, traceability and privacy to a planted tree only, the three ran on the tree itself as well, with a copy of `scripts/check.mjs` whose code steps were left out (no test runs there): links, traceability and privacy ok, 962 files checked, 0 errors.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` is unchanged.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Here its self-test was the one run, since a step of the check changed: it passed but for the one test root cannot pass, which passed by its name as another user ("Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #185 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #185 in a fresh session on the model that issue names.
4. **Where the chain stops.** #185 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #185 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #177, #178, #179, #180, #181, #182, #183.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
