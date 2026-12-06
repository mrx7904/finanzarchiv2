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

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Its one run on 2026-12-06 was green in every step but `cargo test`, where 579 passed and one failed: `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone` takes every right from a folder and expects a refusal, which the user root of the machine of this session never gets. Run by its name as a user who is not root it passes. The test stands as it was.

## Found

Read on 2026-12-06 at the commit `731ef26`. The findings were written into this issue and committed (the commit "wip(#175): the findings of the reading, before a line is changed" on the branch) before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Six subagents read the files whole, the session read every file of code itself and every comment of the tests, and opened the places the subagents named. What could not be seen at its place was dropped, among it the claim that `archive::open_before` has no caller (`search.rs` calls it).

**Counted before** with `node scripts/count-code.mjs` on the section: 29 files, 12 045 lines (4 886 in tests), 728 comment lines (557 of them doc comments), 469 functions, 87 tests (`#[test]`). Over a threshold: 14 functions by lines, 12 by arguments, 8 by depth, 6 files. The count of the issue's head (12 019 and 745) was taken before #158 and #174 were merged.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped where the place did not show it. Four reasons to keep return and are written once here. They were decided on the owner's behalf.

- **K-test**: requirement 4 of this issue. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two here, a helper several tests copy (T2) is not moved, and a function the tests call with its arguments keeps them. They stay findings for an issue that may change tests.
- **K-stored**: the text is the spelling the archive stores or a query of another section reads (a state, a stage, a signal, a reader, a verdict). A type for it has to arrive in every section at once.
- **K-does**: settling it would change what the app does or prints (requirement 4). Where it is a fault, the issue cut for it is named.
- **K-reach**: requirement 6 lets this issue reach into another section only for a rename. A tuple or a flag that the commands of #179 read would change how they are written, so it stays a finding for #179, which reads both sides.

A pair that is named where it is made (`let (id, kind) = row`) is no finding of N3 here. A tuple that travels through a signature or is read by `.0` is.

**The place of a line of the log.** A line of `log::problem` carries the file and the line of the code that wrote it. Where a function moves, that place moves with it, as in #174. The fixed text of every line, the names of the timings and their numbers stay.

### The whole section

- Comments, in every file: the number of an issue or of a requirement ("(#77)", "(FA-09)"), a date and the owner's word, history ("since", "before", "no longer", "0.4.0"), a doc comment that repeats the name, a what above the line that says it, and in tests the steps of a test and "invented". → fixed: each goes or is cut to the part that stays. The places per file stand below.
- S1 nothing twice: the same `match` on `Opened::Ready` after `archive::lock` stands at every place that needs the connection. → fixed inside `intake`, where it stood 15 times: `stages::Step::with_archive`, `Step::in_transaction` and `Intake::with_archive`. Kept elsewhere: `folders`, `mail::reader` and `lib` each have one or two places with their own answer to an archive that is not ready.
- T2: `fn ready`, `fn open` and `fn with` open an archive in the tests of `archive`, `documents`, `intake`, `folders`, `downloads`, `mail` and `background`, each with its own copy. → kept: K-test.
- D2 a closed set is a type: the text states (`"scan"`, `"text"`, `"table"`, `"mail"`, `"image"`), the signals (`"owner"`, `"image"`, `"paypal"`, `"umsatzanzeige"`), the stages and states in the queries, the readers (`'model:%'`, `'image:%'`) and the verdicts of a seen file and of a mail are text. → kept: K-stored. Where one text stood in several places of the section it got a name (see `downloads.rs`, `mail/round.rs`).
- E1: a lock of a `Mutex` that a panic poisoned is skipped with `if let Ok(..)` in `intake`, `folders` and `mail`. → fixed: one line says why at the type that holds the lock.

### `archive/mod.rs`

- M1: 685 lines, since the two test modules count as code of the file. → fixed: `archive/tests.rs` and `archive/end_tests.rs`, the modules keep their names
- A comment on the wrong item: "Opens the archive at `path`" stands on `lock` (78), `open` has none. → fixed
- F1 and F2: `open_with` (162) checks, sets pragmas, migrates, mends the search, seeds categories and takes snapshots, its steps marked by comments. → fixed: named steps
- S1: `close` (51) asks twice whether the archive is ready. → fixed
- S2: the busy timeout of two seconds (140). → fixed: `READER_BUSY_LIMIT`
- V1: `ArchiveError`, `lock` with `Held` and `open_reader` stand between `close` and `open`, `SLOW_LOCK` below its user. → fixed
- N3: a migration is `(u32, &str)` through `open_with`, `apply` and the tests. → kept: K-test, the tests of `archive` build their own migrations as such pairs
- S1: "the migrations before number N" is written in `open_before`, twice in the tests here and in `migrations::tests`. → kept: K-test for the tests, the one place in code is `open_before`
- D1: `is_whole` (229) answers `false` for a file that cannot be opened at all, which reads as damaged. → kept: K-does, named in #187
- E1: `checkpoint` (62) reads no busy flag of the row it gets. → kept: K-does, named in #187
- T1: the tests at 373, 415, 462, 499 and 590 prove several things. S2: the migrations 39 and 40 stand bare in them. → kept: K-test
- Comments: "(FA-04)" 1, "(#77)" 45, 49, 79, "Since #161" 82, 99, "(#60)" 131, "(#158)" 144, 197, "#25" 203, "#121" 205, "(#71)" 217, "(#77) .. as on the Mac on 2026-11-28" 260, "#62" 362, "#166" 497, "#167" 587, the steps of a test at 571 and 647, doc comments that repeat the name at 16 and 61. The incident of 2026-11-28 stands in `knowledge/decision-archive-file.md`. → fixed

### `archive/migrations.rs`

- S3: `pending` (102) has no caller. → fixed: gone
- D1: `map_or(0, ..)` (116) makes 0 the number of "no migration" in a `MigrationError`. → kept: K-does, the number is in the message of the error
- F1: the closure in the closure of `apply` (122). → fixed: `apply_one`
- `the_kinds_of_accounts_keep_every_account_and_booking` (203): 109 lines, a closure of seven arguments, a row of seven positions. → kept: K-test
- Comments: the doc comment of `before` (182) repeats the name. → fixed

### `archive/snapshots.rs`

- S2: `.get(..16)` (57) is the length of a stamp, `from_hours(24)` (103) a day. → fixed: `STAMP_LETTERS`, `DAILY`
- E1: `filter_map(Result::ok)` (54) drops an entry that cannot be read without its why. → fixed
- N2: `since` is an `Instant` in `take` and a text in `after_import`. → fixed
- F5: `take` also empties the write-ahead log, `after_import` also prunes. → kept: their doc comments now say it, a contract. Both are what the app does.
- V1: `AFTER_IMPORT_THRESHOLD` stands between the functions. → fixed
- Comments: "(#77)" 93, "(#19). The owner's first 132 documents .." 106 (stands in `knowledge/decision-archive-file.md`), doc comments that repeat the name at 99, 110, 135. → fixed

### `documents.rs`

- M1: 995 lines. Beside the types of a file and the storing it holds the list of documents with the arrival of a mail (362 to 452), the deleting with the Papierkorb (454 to 648) and the tests. → fixed: `documents/listing.rs`, `documents/trash.rs`, `documents/tests.rs`. The names stay reachable as `documents::..`.
- F3: `store` (226) takes seven arguments, five of them say what comes in. → fixed: `Incoming`
- S3 and F3: `import_bytes` (166), `import_checked` (181) and `import_paths` (326) are called by tests only, with seven and six arguments. → fixed in part: `import_checked` is gone, the two others are compiled for tests only and say that they are a seam. Kept: their arguments, K-test, the tests of `documents`, `folders`, `downloads` and `readers` call them so.
- N2: `Listed` is a document here, a job in `intake/jobs.rs` and an order in `orders.rs`. → fixed: `ListedDocument`, `ListedJob`, `ListedOrder`, the commands follow
- S1: `stored_of` (663) lists the six types of a file to find one by its code, beside `FileType::code`. → fixed: `FileType::ALL` and `FileType::from_code`
- F1: `Gone::to_trash` (552) removes the page images, makes a safe name, finds a free one and moves the file. → fixed
- S2: `1024` (32), `12`, `4` and `8` of a WebP (45), `16` letters of a hash in a query and in `windows(16)` (426, 445), `12` letters of a hash (577), the characters no file name may hold (569). → fixed: names. The 16 is `mail::reader::FOLDER_LETTERS`, which `dates.rs` of #174 now reads too.
- E1: `map_err(|_| Refusal::NotStored)` five times in `store`, the folder that cannot be read in `collect` (305, 310), `let _ =` on the roll back (469, 475) and on a page image (559), `unwrap_or_else(|_| "[]".into())` (739), `unwrap_or(i64::MAX)` (704). → fixed: the why beside each
- N3: `stored_of` answers `(PathBuf, FileType)`, `trash_contents` `(u32, u64)`. → kept: K-reach, `checks`, `export`, `readers` and four commands read them. `Asked.stored` in the intake holds the same pair and stays with it.
- V1: `MAIL_MARK`, `Prepared`, `TRASH_FOLDER`, `TRASH_NAME_MOST` and `hex` stand between the functions that use them. → fixed with the split
- S1: `std::fs::` and `fs::` in one file. → fixed
- D1: `stored_of` answers `None` for a document that is not there and for a type it does not know. → kept: K-does, named in #187
- `delete_rows` (535) takes the moment itself where its neighbours are given it. → kept: K-reach, six callers in four sections
- T1: the tests at 854, 892, 937 and 967 prove several things. → kept: K-test
- V1 and S3: `FileResult` is the answer of `import_paths` alone. → fixed: compiled for tests with it
- Comments: "(FA-07, FA-08, ..)" 1, "(#21)" 20, "(#31)" 22, 26, 82, "(#27)" 80, 128, 532, "(#143)" 308, "(#28)" 376, "(#31) .. 111 ms on the owner's archive (#60)" 421, "(#17)" 456, "(#129)" 459, 550, "(#151)" 467, "(#67)" 603, 621, "(#155)" 725, "(#145)" 740, 978, "(#10)" 749, doc comments that repeat the name at 107, 145, 325, 362, 598, 638, 650, 678, 720, 731. The measured 111 ms stand in no decision yet. → fixed, the measurement moves to `knowledge/decision-archive-file.md` first

### `intake/mod.rs`

- M1: 991 lines of two things, the steps of one job through its stages (24 to 595) and the queue of the running app with its workers (597 to 988). → fixed: `intake/stages.rs`
- F3: `process` (58) takes six arguments, `read_by_model` (428) five. → fixed inside: `stages::Step` holds the archive, PDFium, the model and the job, so every step takes one or two. Kept: the six of `process`, K-test, the tests of the intake call it so.
- F1: `read_text` (151) 84 lines, `classify` (241) 67, `read_by_model` (428) 113. → fixed: named steps
- S1: transaction, stage, `kill(BeforeCommit)`, commit stands six times, `.map_err(|_| Stopped::Database)` about forty times, the `match` over the stages twice in `process`, the page of a table and of a mail twice. → fixed: `Step::in_transaction`, `Text::of_lines`. Kept: the two `match`es over the stages, one names the timing line (`timing_of`) and one runs the step, and a table of both would hide which step may end the loop.
- F2: raw queries stand between calls of other modules in `read_values` (329), `asked` (386), `count_timeout` (869), `waits_for_a_missing_model` (898), `job_exists` (915), `fail_broken` (924). → fixed: `jobs::reason_of`, `jobs::exists`, `jobs::fail` and `documents::kind_of`. Kept: the one row `asked` reads of its document, which is its own.
- N3: `(read, state, attachment)` and `(id, path, file_type)` in `read_text`, `Timed(&'static str, Instant)`, `wake: (Mutex<()>, Condvar)` read as `.0` and `.1`. → fixed
- N4: `let asked = asked(..)`, `read` three times in `read_text`, the binding `claimed` beside `self.claimed`. → fixed
- N1: `without`, `wait` (a closure that answers a text and is asked `.is_some()`), `spoiled`. → fixed
- F4: `count_timeout(job, waits: bool)` (862). → fixed: `note_end_of`, which is given how the job ended
- `work` (775): depth 4 and 60 lines of claiming, running, counting and resting. → fixed
- S2: `from_millis(20)` (685), `from_secs(2)` (985). → fixed
- A comment on the wrong item: "How long the jobs in the stage `model` rest .." stands on `BROKEN` (597). → fixed
- E1: `let _ =` on `fail_broken` (924), `self.model.set` (702) and `wait_timeout` (985), `.ok()` on the open jobs (959), `fs::read(..).ok()` and `unwrap_or_default()` on a file that cannot be read (177, 188, 199, 493). → fixed: the why beside each
- S3: `set_rest` and `attempts` are called by tests only. → fixed: both say that they are seams and are compiled for tests only. The two panics for the tests in `process` already are.
- D1: `Finding.field` is `""` for no field (461), the page of a table has width and height 0. → kept: K-test and K-stored, as #174 kept the first
- A job whose step panicked is logged as "konnte nicht schreiben" and rests the worker (804 to 828), `without_model` reads an archive that is not ready as "off" (452). → kept: K-does, named in #187
- Comments: "(FA-09, ..)" 2, "(#161)" 47, 87, "#70" and "#77" in two panic messages of the tests 68, 73, "(#21)" 187, 257, "(#31)" 198, 280, "(#32)" 266, "#14 and #15" 313, "(#145)" 381, "(#109)" 396, "(#16)" 402, 545, "(#15)" 425, "(#76)" 446, 614, 705, 888, "(#70)" 598, 792, "(#162)" 601, 621, 623, 688, 786, 841, "(#77)" 617, 673, "(#143)" 759, "(#146)" 817, "(#19)" 931, doc comments that repeat the name at 586, 627, 668, 695, 714, 852, 952. The why of each stays where the code cannot say it, without its number. → fixed

### `intake/jobs.rs`

- F4: `listed(conn, open: bool, limit)` (216) chooses between two filters and two orders. → fixed: `listed_open` and `listed_failed`, the command and the two tests follow
- S1: the stages that end a job stand as text in four queries (129, 173, 218, 242), the list of all stages in `code` and again in `from_code`, the query of a setting's row. → fixed: `ENDED_STAGES_IN_SQL`, `Stage::ALL`. The text of every query is what it was.
- S2: `(1..=16)` in `workers` (305) beside `MOST_WORKERS` = 4. → fixed: `MAX_STORED_WORKERS`. That the two differ is named in #187.
- D1 and E1: a source or a stage the code does not know is read as `Dialog` and `Queued` (137, 140, 233), a failed query of the workers as the default (302). → kept: K-does. The why stands beside the first now (the `CHECK` of the table lets no other code in), the second is named in #187.
- N2: `hold_for_model` in the intake and `wait_for_model` here are one thing. → fixed
- V1: the constants of the workers stand between the functions. → fixed
- Comments: "(FA-09)" 1, "(#14)" 12, "(#143)" 101, "(#146): after a large refused import .." 222, "measured on 2026-11-25" 263, "(#67)" 266, 269, 285, doc comments that repeat the name at 64, 156, 179, 188, 248, 294. → fixed

### `intake/tests.rs`

- 1 189 lines, a test file over 1 000. `without_ollama_a_job_waits_with_its_reason_and_goes_on_when_it_answers` (781) has 107 lines. T1 at 133, 184, 303, 421, 463, 529, 711, 781, 1003, 1054. T2 and S1: the polling loop four times beside `until`, queries and counts written several times. → kept: K-test
- An assertion whose message is only a number: `"#146"` (1133). → fixed: words
- Comments: "(#77)" 38, 459, "#19" 446, "#70" 457, "(#113)" 793, "(#76)" 961, 1000, 1051, "#162" 1136, the steps of a test at 313, 483, 489, 514, 1181. → fixed

### `folders.rs` and `folders/tests.rs`

- M1: 738 lines. Beside the folders in the archive and the judging of a file it holds the watcher of the running app (423 to 721). → fixed: `folders/watcher.rs`
- F1 and depth: `refresh` (521) 75 lines and depth 4, `tick` (599) 101 lines and depth 4. → fixed: named steps
- F3 and F4: `made` (474) takes five arguments, the fifth a flag. → fixed: `new` and `without_reports` build on `unheard`
- E1: `let _ = mark_seen(..)` and the `UPDATE` after it inside a transaction that is committed (664, 666), `set_problem` (590), `create_dir_all` (277), a folder that cannot be read in `files_in` (340), `list(..).unwrap_or_default()` (516), `seen_of(..).unwrap_or_default()` (534), `.ok()` in `new_files_contains` (733). → kept as they run: K-does, each has its why beside it now, and the two in the transaction are named in #187
- F2: a raw `UPDATE seen_files` between calls in `tick` (666), the same statement with its values written in it in `downloads::switch_on`. → fixed: `note_verdict` with `Noted`. The downloads now hand `'lag schon da'` and 0 over as parameters, the row is the same.
- N3: `Pending = (Option<(u64, String)>, Instant)`, `stamp` answers `(u64, String)`, `seen_of` a map to `(i64, String)`, `roots: Vec<(PathBuf, PathBuf)>`, the verdicts of a round as pairs. → fixed: `Stamp`, `Waiting`, `Looked`. Kept: `roots` and `own_spelling`, K-test, a test builds the pairs. Kept: `count` answers `(usize, usize)` and `left_out` pairs of texts, K-reach.
- S1: `i64::try_from(size).unwrap_or(i64::MAX)` three times, the `Folder` literal with eight fields in `count` and in `downloads::switch_on`. → fixed: `Stamp` holds the size as the archive does, `Folder::unlisted`
- N1: `new_files_contains` (723) answers whether a file is new or changed. N4: the local `readable` hides the function (158), `path` three times in `ensure_inbox` and `move_inbox`. → fixed
- S2: `1024` (118), the endings of a download still running (312), `from_millis(2)` (701), `from_millis(700)` (716). → fixed
- V1: `on_disk`, `stamp`, `set_problem` and `folder_of` stand above their callers. → fixed with the split
- D1: `map_or(0, ..)` for a time of change that cannot be read (334), `coalesce(verdict, '')` (105). → kept: K-stored and K-reach
- `move_inbox` (298) takes the moment itself. → kept: K-reach, the command calls it so
- `folders/tests.rs`: T1 at 31, 70, 114, 201, 449, T2 the watcher and its sleep written out eleven times, the assertion message `"#143"` (500). → kept: K-test. Fixed: the message gets words.
- Comments: "(FA-32, #27)" 1, "(the owner, 2026-11-26)" 17 (stands in `knowledge/decision-folders.md`), "(#78)" 21, 23, 26, 39, 102, 111, 145, 182, 370, 523, 627, 647, 712, "(#28)" 37, 627, "(#82)" 85, "(#79)" 162, "(#143)" 293, 342, 680, "(#83)" 435, 442, 464, 494, doc comments that repeat the name at 168, 324, 361, 383, 405, 414, 598, the what at 662, in the tests "#78" 199, 246, 264, "#83" 321, 353, "#82" 374, "#143" 461, "(#146)" 514 and the steps at 133, 237, 340, 394, 403. → fixed

### `downloads.rs` and `downloads/tests.rs`

- S3: `SETTING` (132) is read nowhere. → fixed: gone
- S1 and S2: `'lag schon da'` stands in four queries, `'Aus den Downloads übernommen'` in two queries and three verdicts, `.take(80)` bare. → fixed: `LAY_THERE`, `TAKEN`, `MAX_LINES_FOR_THE_MODEL`, the queries are written with them and their text is the same
- F1: `select` (73) judges the type and, inside one arm, reads a PDF, asks code and then the model. → fixed
- N1: `money(kind)` answers yes or no. → fixed: `is_of_money`, also in `mail`
- N4: `pdfium` hides the argument (90). V1: `kind_word`, `money` and `SYSTEM` stand above their callers. → fixed
- N3: `counts` answers `(u32, u32, u32)`. → kept: K-reach
- `switch_off` deletes in two statements without a transaction, `switch_on` answers 0 for two cases. → kept: K-does, named in #187
- T1: the tests at 13 and 62. → kept: K-test
- Comments: "(FA-33, #28)" 1, "(#143)" 153, doc comments that repeat the name at 47, 134, 188, 214. → fixed

### `orders.rs`

- S1: `Regex::new(..).unwrap_or_else(|_| unreachable!(..))` twice beside `fixed::pattern`, the subquery of `match_invoices` twice, `jiff::Timestamp` and `rusqlite::params!` written out beside their imports. → fixed. Kept: the subquery, since SQLite has no name for it inside one `UPDATE` and the text of the query stays.
- S2: `.take(6)` (51), the labels of a total (67), `..10` the letters of a day (214). → fixed
- N4: `ordered` is a text and then a day (201, 213). N1: `ids` holds ids and names. → fixed
- F4: `set_needs_invoice(.., needs: bool)`. N3: `invoice: Option<(i64, String)>`. → kept: K-reach
- T1: both tests prove two things. → kept: K-test
- Comments: "(#32, FA-36)" 1, "decided 2026-11-26" 3 (stands in `knowledge/decision-payments.md`), "(#46)" 132, 158, doc comments that repeat the name at 37, 122, 189. → fixed

### `mail/mod.rs`

- F3: `add` (214) takes six arguments, `test` (248) five. → kept: K-test, `mail/tests.rs` calls them so
- S1: the address of a mailbox by its id is asked in `test` and in `remove`. → fixed
- N4: `let address = address(..)` (222). N1: `test` does not say what it tests. → fixed the first. Kept the second: the command `test_mailbox` and the tests call it, and beside `check_login` and `login_gmail` no shorter word says "log in again and note the outcome". Its doc comment says it.
- V1: `classify`, `tls_config` and `with_archive` stand above their callers. → fixed
- E1: `map_err(|_| ..)` drops the cause in `connect_gmail`, `tls_config` and `with_archive`. → fixed: the head of `MailError` says why no cause travels
- Comments: "(FA-34, #29, ..)" 1, "(#79)" 188, doc comments that repeat the name at 138, 148. → fixed

### `mail/guard.rs`

- Depth: `take` (96) depth 4. → fixed: `take_literal` and `take_line`
- S3: `self.state = State::Command` (125) in a branch that is entered only in that state. → fixed
- V1: `refused`, `fetch_reads` and `literal_at_end` above `take`. → fixed
- A literal has no limit of length, and the line after a literal is not judged. → kept: K-does, named in #187
- Comments: "(#29, ..)" 1, the doc comment of `ReadOnly` repeats the name. → fixed

### `mail/secrets.rs`

- E1: `map_err(|_| SecretError)` drops the error of the keychain. → fixed: one line at `SecretError` says why
- Comments: "(#29)" 2, "A keychain in memory, for tests." 49. → fixed

### `mail/text.rs`

- F1 and depth: `html_to_text` (230) depth 5: it finds tags, follows what is dropped and breaks lines. → fixed: `Dropping` and named steps
- N3: `dropping: Option<(String, usize)>`. F4: `break_line(out, ends)` is called with 1 or 2. → fixed
- S2: `*end <= 10` (146), the characters of a line of decoration (197). → fixed
- N2: `is_address` is a web address beside `mail::address`. → fixed: `is_web_address`
- V1: every helper stands above `html_to_text`, `DROPPED` between the functions. → fixed
- A bare `<` in a text swallows what follows up to the next `>`. → kept: K-does, named in #187
- Comments: "(#31, the owner's word of 2026-11-26)" 1 (stands in `knowledge/decision-mail.md`), doc comments that repeat the name at 81, 137, the what at 233. → fixed

### `mail/fake.rs` and `mail/tests.rs`

- `serve` (82): 126 lines and depth 5, the passwords of the fake stand in it and in the tests. T1 in `mail/tests.rs` at 38, 73, 195, 218. → kept: K-test
- Comments: "the first one only the word of the old test" `tests.rs:15`, a step at 112, a what at `fake.rs:175`. → fixed

### `mail/reader.rs` and `mail/reader/tests.rs`

- F3 and depth: `keep` (55) takes five arguments and writes files at depth 4. → fixed: the depth, `stage_files` and `free_path` write. Kept: the five arguments, K-test, `round/tests.rs` and `reader/tests.rs` call it so.
- N3: `waited: [AtomicU64; 3]` read by 0, 1, 2. F4: `log_waits(write: bool)`. → fixed: `Waits`, `Waits::forget` and `Waits::log`
- N1: `with` (268). → fixed: `with_archive`
- S2 and S1: the 16 letters of a hash that name a folder stand at 64, 421, 427 and 488, `from_secs(30)` (363). → fixed: `FOLDER_LETTERS`, `CONNECT_LIMIT`
- S1: the verdict "Übernommen als Text der Mail" is written in `round.rs` and asked for here (433). → fixed: `round::TAKEN_AS_TEXT`
- E1 and D1: `with` makes `None` of every error of the archive, and the ledger reads it as "known", "not paid before" and "read" (158, 164, 170), `let _ =` at 116, 119, 201, 208, 319, 331, 395, 507, 509, a file that cannot be staged (65, 73). → kept as they run: K-does, the why stands beside each, and what loses a mail or a file is named in #187
- N3: `totals` answers `(u32, u32)`. → kept: K-reach
- `replace_mail_pdfs` (479) runs without a transaction. → kept: K-does, named in #187
- V1: `hint_for` and the two repairs of a start stand below the reader. → fixed: `mail/hints.rs`, the names stay reachable as `mail::reader::..`
- `reader/tests.rs`: T1 at 85, 138, 223, 312, T2 the mailbox and the intake written out again. → kept: K-test
- Comments: "(#31)" 1, 413, "(#32)" 93, 124, 136, "(#142)" 193, 309, 367, 405, "(#152)" 224, 381, "(#161)" 243, 290, "(#162)" 247, 317, 383, "0.4.0 .. (the owner's word of 2026-11-26)" 475 (stands in `knowledge/decision-mail.md`), doc comments that repeat the name at 22, 54, 148, 219, 441, in the tests "(#152)" in a message 165, "(#142)" 348, history at 190, 205, a step at 243. → fixed

### `mail/round.rs` and `mail/round/tests.rs`

- M1: 894 lines of four things: what a round is and counts, the head of a mail and what it names, the judging of a whole mail with the question to the model, and the walk through the mailbox. → fixed: `mail/round/head.rs`, `mail/round/judge.rs`, `mail/round/sum.rs`, the walk stays
- F1, F2 and depth: `read` (617) 263 lines and depth 4, from the login to the last count. → fixed: `Walk` with a step per thing
- F3: `read` takes seven arguments. → kept: K-test, `round/tests.rs` and `reader/tests.rs` call it so
- F1 and F3: `judge` (459) 143 lines, five arguments, among them a counter it raises. → fixed: named steps, the mail as one `Whole`, and the model with its count as one `Asking`, which counts where it asks
- S1: a whole mail is fetched at 737 and 815, the chain of `uid_fetch` four times, "Kein Zeichen einer Rechnung, nicht übernommen." and "Die Mail ließ sich nicht lesen." twice each, the words of an invoice without the broad ones in `names_invoice_itself` and `text_names_invoice`. → fixed
- N4: `since` is the day the round reaches back to and six times a moment, `whole` a yes, again a yes and a list, `verdict` three things. → fixed
- N1: `number` (132), `Sum` (138), `whole_fetched` (150), `Head.attached` (196). → fixed: `as_number`, `whole_was_fetched`. Kept: `Sum`, the word of its line in the log, and `Head.attached`, K-test, the tests read the field.
- N3: `files: Vec<(String, Vec<u8>)>` in `Looked`. → kept: K-test, the tests build and read it so
- D1: `Place.last_uid` is 0 for none, a size the server did not tell is 0 (714). → kept: K-stored for the first, K-does for the second, named in #187
- S2: `-(at as f64) - 1.0` (451), `..10` (180). → fixed: `ISO_DAY_LETTERS`, and the doc comment of `lines_of` says what the places of a line of a mail are
- E1: `let _ = session.logout().await` (882). → fixed
- A mail over the limit that names nothing gets "Zu groß zum Lesen", and a round that stops for the model does not keep the place of its last batch. → kept: K-does, named in #187
- `round/tests.rs`: two tests over 100 lines (187, 581), T1 at 125, 163, 186, 298, 357, 507, 580, the call of `read` written out seven times. → kept: K-test
- Comments: "(#31, FA-35)" 1, "(#162)" 51, 97, 103, 120, 261, 278, 315, 686, 781, 850, "(#32)" 77, 79, 124, 499, 521, 734, "(#31, #32)" 83, "(#152)" 95, "(#161)" 126, 128, 136, doc comments that repeat the name at 26, 30, 85 to 93, 112, 122, 188, 221, 255, 331, 352, 442, 458, whats at 724, 790, 844, in the tests "(#162)" 78, 269 in a message, 356, 438, "#32" 662, "(#152)" 688, steps at 255, 281, 380, 389, 405, "invented" at 12. → fixed

### `log.rs`

- S1: the two arms of `write` (49) repeat the line and differ by the kind. → fixed
- N1 and S2: `most` (29) is a size in bytes. → fixed: `max_bytes`, and `MOST_BYTES` is `MAX_BYTES`, also in the test of `measured.rs`
- E1: `let _ =` at 85, 86, 103, 104 stand above the one why at 88. → fixed: the why stands where the first is dropped
- N4: `FILE` and `file()`, `timing` and `timing_of`. → kept: K-reach, every section calls them
- Comments: "(#70)" 1, "Since #161" 6, "(#161)" 16, 64, 128, doc comments that repeat the name at 107, 112, "invented" in a test at 159. → fixed

### `background.rs`, `tray.rs`, `menu.rs`, `main.rs`, `testing.rs`

- `menu.rs`: `build` (84) 87 lines, five menus one after the other. → fixed: a function per menu, in the module `mac`. It is compiled on the Mac only. This machine compiled it once with the condition taken away and put back, so its types hold, and did not run it.
- `tray.rs`: F5 `build` (49) also keeps the item of the pause. V1 `PauseItem` below its user. E1 `let _ =` on what the tray answers (29, 38, 73, 103). → fixed: the why once at the top, `PauseItem` above
- `tray.rs` D2: `OPEN`, `PAUSE`, `QUIT` are text ids. → kept: three ids of one menu, matched in one place below them
- `tray.rs`: an icon taken away and put back keeps the first item of the pause. → kept: K-does, named in #187
- `background.rs`: E1 `.ok().flatten()` reads a failed query as "off" (24). S2 `"1"` twice. F4 `set_keep_running(conn, on)`. N3 `|(_, count)|`. → fixed: the name `ON`. Kept: the first K-does, named in #187, the flag K-reach (it is the switch of the owner the command hands on), the pair is `review::groups` of #176.
- `testing.rs`: a marker of a section with a number above `use` lines in the middle of the file (188), V1. → fixed
- `testing.rs` and `intake/tests.rs`: bare numbers of a page and of waits. → kept: K-test
- T1: both tests of `background.rs`. → kept: K-test
- `main.rs`: nothing.
- Comments: `background.rs` "(#71, ..)" 1, doc comments that repeat the name at 14, 41, 46, 65. `tray.rs` "(#71)" 1, "(Tauri 2.12.7, `tray/mod.rs`)" 3, "(#141)" 61, 99. `menu.rs` "(#75)" 1, 76, "(Tauri 2.12.7, ..)" 2, "muda 0.20" 58, doc comments that repeat the name at 10, 82. `testing.rs` "invented" 154. The versions read stand in `knowledge/decision-app-shell.md` and `decision-background.md`. → fixed

### `lib.rs`

- F1 and F2: `run` (110) 305 lines: the second start, the log, PDFium, the archive, some thirty repairs of a start, the intake, the watcher, the mailboxes, the tray, the events of the window and of the app. → fixed: named steps. The repairs stand in `src-tauri/src/catch_up.rs`, a module of its own that no section of #173 lists yet, as `fixed.rs` of #174. The two arms of `app.run` for the Mac stay where and as they were, since this machine does not compile them.
- S1: `if x.is_err() { log::problem(..) }` stands some thirty times. → kept: each call of `log::problem` writes its own place into the log, one function for all would write one place for every line (K-does)
- A lint switched off with a bare `#[allow(clippy::print_stderr)]` (443). → fixed: `#[expect(.., reason = ..)]`
- A comment on the wrong item: "The library ships as a resource of the app .." stands on `end_in_order` (486). → fixed
- S2: 30 seconds, 120 rounds and 5 seconds (467, 474, 492). → fixed
- N4: `model` is a text and an `Arc`, `ready` a binding and a yes, `chosen` hides itself (156 to 344). → fixed with the split
- E1: `let _ =` on what a window and an event answer, fourteen times. → fixed: the why once per function
- D1: `background::waiting(..).unwrap_or(0)` (479). The log text "Doppelte Partner ließen sich nicht zusammenführen" stands for two steps (233, 248). → kept: K-does, named in #187
- V1: `probe_pdf` above `run`. → fixed
- Comments: "(#82)" 67, 162, "(#70) .. (#146)" 135, "(#60)" 148, 343, "#108" 184, "#169" 198, "#31" 208, 327, "#43" 223, 337, "#117 .. (#148)" 229, "#111" 235, 254, "(#105)" 250, "#116" 258, "#32" 264, "#156" 274, "(#67)" 295, "(#27)" 310, "(#71)" 352, 379, 418, 452, 457, "(#72)" 386, "(#75)" 406, 421, "(#77, .. read at docs.rs/tauri on 2026-11-29)" 488, "read 2026-11-29" 116. The two orders of the repairs (senders before payees, payees before categories) keep their why beside their step. → fixed

### Faults, not fixed here

Wrong or doubtful behaviour found while reading is no part of this issue (requirement 5). It is written down as [#187](187-faults-found-reading-the-intake.md), with the place of each.

### Counted after

`node scripts/count-code.mjs` on the section on 2026-12-06: 40 files, 12 575 lines (4 847 in tests), 779 comment lines (666 of them doc comments), 569 functions, 87 tests (`#[test]`) and 10 more under `#[tokio::test]`, as before. `src-tauri/src/catch_up.rs` (121 lines, 8 comment lines, 6 functions) is counted with no section yet, as `fixed.rs` of #174. Over a threshold are twelve functions and one file, each kept above with K-test: `import_bytes`, `import_paths`, `process`, `mail::add`, `mail::test`, `reader::keep` and `round::read` by their arguments, the tests of `migrations.rs`, `intake/tests.rs` and `mail/round/tests.rs` and `fake::serve` by their lines, and `intake/tests.rs` by its 1 182 lines. No function and no file of the code is over a threshold that a change without a change of a test could bring under it.

**Why the comment lines grew from 728 to 779.** Counted by where a comment stands, before and after, `catch_up.rs` with its 8 lines counted in, so the right column sums to 787:

| Where | Before | After |
|---|---|---|
| Above a constant | 48 | 62 |
| Above a function, a type or a field | 379 | 485 |
| The head of a file | 64 | 81 |
| Inside a function | 114 | 81 |
| In tests | 123 | 78 |

- The comments of the kinds that go are gone: inside functions and in tests 78 lines fewer, and every number of an issue, date, word of the owner and piece of history above an item.
- F1 and M1 cut long functions and files: 469 functions became 575, 29 files 41. A new step whose name cannot say its contract (what `None` means, what an error that is dropped leaves behind) carries it, a new type says what its fields hold, and each new file has its head. That is the 106 lines more above items and the 17 more in heads.
- E1 asked for the why of every error that is dropped. Where it could stand once it stands at the type that holds the lock or at the top of the function, and it is a line each time.
- S2 gave 38 numbers and texts a name (77 constants before, 115 after). Read on 2026-12-06, every comment on a constant: eleven said only what a better name says and went, among them `STAMP_LETTERS`, `TRASH_NAME_HASH_LETTERS`, `REFUSED_IN_A_FILE_NAME`, `END_LOOKS_EVERY`, `MAX_STORED_WORKERS`, `ENDED_STAGES_IN_SQL`, `UNFINISHED_DOWNLOAD_ENDINGS`, `MAX_LINES_FOR_THE_MODEL`, `MAX_CHARS_FOR_THE_MODEL`, `ISO_DAY_LETTERS` twice and `HEADS_PER_FETCH`. Five doc comments on new functions repeated the name and went too.

So the number rose for the reasons #174 gives: the rules add items that need a line, by more than the kinds that go took away.

A sample of 30 comments that stayed (`--sample 30 --seed 2`) was read on 2026-12-06 and holds none of a kind that goes: 19 contracts of a function, a type, a field or a constant, 7 lines of a why or of a rule from outside, 3 heads of a file, 1 in tests that says what a helper builds.

Tests: 97 test functions before and 97 after, the same 97 names (compared as sorted lists), and 585 in the whole core before and after. No test was removed and no assertion changed. Eight tests changed in their code: three by the rename `MOST_BYTES` to `MAX_BYTES`, two by `jobs::listed(conn, false, n)` to `jobs::listed_failed(conn, n)`, and five messages of assertions lost the number of an issue, two of which were nothing but the number and got words. The tests of `archive` and `documents` moved into files of their own, `folders/tests.rs` gained the imports it took from its parent before.

`src/bindings.ts` after `npm run bindings` differs in two comments it carries over from `menu.rs`, and in no type.

### The second pair of eyes

One subagent on `fable` read the whole diff of `src-tauri` and `src` against requirement 4 on 2026-12-06, the old and the new function side by side. It found no changed string, text of a query, stored value or text of the log, no test missing and no assertion weakened. Settled:

1. `mail/reader.rs` `read_one`: after a round cut by its time limit the archive was asked once where it was asked twice, so the line `mail.lock` of the log would have counted one question less. → fixed: both are asked again.
2. `intake/stages.rs`: `kill(Point::AfterCommit)` is asked after the lock of the archive is let go in `store`, `read_text` and `read_by_model`, where it was held. → kept: the app passes a `kill` that never stops, the three other stages did so before, and what is written is the same.
3. `intake/mod.rs` `note_end_of`: the reason a job keeps is read once where it was read twice. → kept: the finding S1 above, the decisions are the same.
4. `folders.rs`: a stamp holds the size as the archive stores it. → kept: it differs only for a file larger than an `i64` counts.
5. `downloads::switch_on` and `background::set_keep_running` hand a value over as a parameter that stood in the text of the statement. → kept: the row is the same.
6. Two panic messages for the tests in `process` lost the number of an issue. → kept: compiled for tests only, no assertion reads them.

### What ran

- Before the one run: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run typecheck`, `npm run lint` and the checks of links, traceability and privacy, each green. `npm run bindings`, which runs the one test that writes `src/bindings.ts`.
- By mistake on 2026-12-06: `node scripts/check.mjs --help` started the check, which knows no such flag. It was cut off as the test binary of the core was started, no result was read, and nothing of it is counted.
- The one run of `node scripts/check.mjs`: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme and the 371 tests of the window green, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is the test of a refused folder named under "Done when", confirmed by its name as a user who is not root (1 passed).
- `menu.rs` `mac` and the two arms of `app.run` for the Mac in `lib.rs` are compiled on the Mac only: UNVERIFIED on this machine beyond the one compile of the menu named above.

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #176 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #176 in a fresh session on the model that issue names.
4. **Where the chain stops.** #176 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #176 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #176, #177, #178, #179, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
