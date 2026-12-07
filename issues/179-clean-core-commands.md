# #179 The commands are clean

**Goal:** Every file of the commands the window calls keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173, #174, #175, #176, #177, #178

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src-tauri/src/commands/`, every file and folder in it.

Counted on 2026-12-05: 10 667 lines, 658 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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

## Found

Read on 2026-12-07 at the commit `489519b`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Four subagents read the files whole, each the files of one group of at most 3 000 lines, the session read every file of code itself and every comment of the tests, and opened the places the subagents named. What could not be seen at its place was dropped, among it that `commands::bindings` is called by tests alone (`examples/` and `npm run bindings` reach it through the test `write_bindings`, a seam that says so in its `#[ignore]`), that `source_of` of `document_view.rs` is unused outside its file (`document_view/tests.rs` and `detail` read it) and that `konten.rs` holds four commands (it holds three, its head says "four steps" of the view, not four commands).

**Counted before** with `node scripts/count-code.mjs` on the section: 32 files, 10 679 lines (2 061 in tests), 655 comment lines (595 of them doc comments), 335 functions, 47 of them in tests. Over a threshold: 15 functions by lines, 6 by arguments, 1 by depth, 4 files.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped. The reasons to keep of #175 to #178 return and mean here what they meant there, and one is new. They were decided on the owner's behalf.

- **K-test**: requirement 4 of this issue. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two here and a helper several tests copy (T2) is not moved.
- **K-stored**: the text is the spelling the archive stores or a query reads (a direction, a state, a kind, the rule of a link).
- **K-does**: settling it would change what the app does, shows or logs (requirement 4). Where it is a fault, the issue cut for it is named.
- **K-reach**: requirement 6 lets this issue reach into another section only for a rename. A tuple, a flag or a list of arguments of the core that a command reads stays as the core hands it, and a query does not move into a module of another section.
- **K-shape**: the shape of what the window calls and takes must not change ("Done when": `src/bindings.ts` differs at most in the comments and names it carries over). The fields of a type of the window, their types and the arguments of a command are that shape. So a closed set that crosses as text (D2), a number that means "none" (D1), a flag of a command (F4) and a command of more than four arguments (F3) stay where the window sends or reads them. Each is a finding for the issue that reads the window and the commands together, #185.

### The whole section

- S1 nothing twice: `fn with_ready` is written 13 times (`money`, `hand`, `review`, `names`, `taxes`, `chat`, `export`, `document_view`, `parties`, `paid_by`, `recurring`, `hints`, `background`), three of them over the archive where the others take its connection, and its body stands inline another 22 times (`documents` 6, `settings` 6, `folders` 6, `mail`, `review`, `document_view`..). → fixed: `commands::with_ready` for the connection, `commands::with_archive` for the archive
- S1: `fn id32` is written 11 times, `cents` or `cents32` 7 times, `database` or `internal` 7 times, and `u32::try_from(..).map_err(|_| CommandError::internal())` stands inline beside them. → kept between files: K-does. `CommandError::internal` logs the place that called it, so each copy names the file of its commands in `finanzarchiv.log`. One shared function would log one place for every command, and handed on as a function (`.map(id32)`) a place of the standard library, tried with `#[track_caller]`. Fixed inside a file: where a file has the helper, it is used.
- F6 a command is thin: raw queries stand in `money.rs` (34), `money/months.rs` (8), `document_view.rs` (5), `document_view/sender.rs` (6), `document_view/table.rs` (2), `documents.rs` (6), `breakdown.rs` (3), `settings.rs` (3), `recurring.rs` (2) and `names.rs` (1), and rules of the app stand between them (which field of a payslip is its amount, the side an "Aufstellung" counts on, the groups of a tax year). → fixed inside the section: each command takes the archive, calls one function and maps the error, and what it called inline stands in a function with a name, in a file of its own where the file was over its threshold. Kept: the move of these functions into the core, K-reach. They are named for #185.
- D2, D1, F4 and F3 at the border to the window: a kind, a state, a direction, a status or a source as `String` in 30 types, `DocumentCard.link` 0 for "not linked", `BookingFilter.party` 0 for "without a party", `for_party`, `party`, `needs`, `always` and `into_non_empty` as flags, `create_hand_account`, `list_booking_months`, `not_recurring` (5) and `ask_chat` (6) by arguments. → kept: K-shape. The two `State` of Tauri count among the arguments, the reason `knowledge/decision-clean-code.md` names.
- N3: tuples of the core read here by position: `depot.value`, `account.bank_balance`, `order.invoice`, `bridge.spending`, the days of `evaluations::steps::days`, `balances::all`, `review::groups`, `folders::count`, `folders::left_out`, `downloads::counts`, `checks::Shown.outcomes`, `payments::pairs`, `Payment::payer`, `salary::FIELDS`, `naming::PLACEHOLDERS`, `mail::reader::totals`, `chat::Proof.sources`. → kept: K-reach, each is named where it is read
- N2 one word means one thing: the day of today is `super::recurring::today()` in six files and `crate::days::local_today()` in two. → fixed: `days::local_today`, the one "today" of the core
- E1: an error of the database becomes `CommandError::internal()` without its cause in every file. → dropped: `internal` logs the kind and the place, and a message of a library could quote a document (`knowledge/conventions.md`, "Rust")
- E1 and D1: a query that fails is read as "none" (`.ok()`, `unwrap_or(0)`, `filter_map(Result::ok)`), a value too large for its type is 0 or the largest, a lock that is poisoned is passed over. → the places per file stand below. A value that cannot be is told in one line. A failed query read as the default is kept, K-does, and named in #191.
- V1: in most files the helpers stand above the commands that call them, types between the functions, and in `money.rs`, `document_view.rs` and `documents.rs` code follows `mod tests`. → fixed: types, then commands, then what they call, the tests last
- Comments, in every file: the number of an issue or of a requirement ("(#26)", "(FA-46)", "Since #112"), a date and the owner's word (`money.rs` 617), a doc comment that repeats the name, on a command too, a what above the line that says it, the legend of a tuple, and in tests the steps of a test. → fixed: each goes or is cut to the part that stays, and `npm run bindings` writes `src/bindings.ts` anew. The places per file stand below.
- T1 and T2 in the tests of the section: a test that proves several things, the archive opened by hand in every test, a generator of numbers written three times. → kept: K-test

### `mod.rs`

- F1: `builder` (186) 161 lines. → kept: it is one list of 137 commands handed to one macro of `tauri-specta`, with no step that could carry a name
- E1: a poisoned lock of the reading connection falls through to the archive (47), `let _ = remove_dir_all` (357), a snapshot without a file name is an empty name (146). → fixed: one line each
- N4: `at` is a folder and an index in the test at 383 and 391, depth 5 there. → kept: K-test
- The sentence of `archive_not_ready` says "deshalb wurde nichts importiert" for every command, that of `not_found` "Das Dokument oder die Seite gibt es nicht." also for an export and a tax assignment. → kept: K-does, named in #191
- Comments: "(FA-06)" 1, "(#60)" 37, 376 with "read at .. on 2026-11-29", 408, 466, "(#17)" 76, "(#70)" 88, "(#55)" 344, doc comments that repeat the name at 59, 72, 74, 122, 171, 185, 349, 527, the steps of a test at 452, 480, 508. → fixed. Why a command runs off the main thread stands in `knowledge/decision-stack.md`, the comment of the test names it now.

### `money.rs`, `money/months.rs` and `money/tests.rs`

- M1: `money.rs` 1 157 lines of six things: the accounts and their kinds (34 to 141, 1038 to 1123), the filter and the page of "Umsätze" (143 to 515), the orders (517 to 558), the detail of a booking (560 to 894, 1125 to 1157), the categories (896 to 995) and "Rückgängig". → fixed: `money/accounts.rs`, `money/filter.rs`, `money/page.rs`, `money/detail.rs`, `money/categories.rs`. The names other modules use stay reachable as `money::..`.
- F1, F2 and F6: `bookings_page` (376) 140 lines inside a block without a head: the totals, where a jump starts, the rows, the documents and the move of each. `detail_of` (708) 155 lines: the head, the documents, the candidates, the party over the year, the move and its other half, what the owner marked. `booking_months` (`months.rs` 82) 164 lines: the months, their neighbours, the head, the shares and the rows of each, the days. The closure of `list_accounts` (91) 49 lines. → fixed: named steps
- N3: `RawBooking` (237) of twelve positions with its legend, `Head` (709) of thirteen, the row of `brief` (691), the pair of `detail_of` (793) read as `Some((_, _, other, _))`, the rows of `months.rs` (130, 150, 230). → fixed: named fields
- S1: "half of a move" stands in `FILTER_CONDITION` three times, in `bookings_page` twice (389), as `MOVED` (689) and as `NO_MOVE` (`months.rs` 74), the category that counts seven times, the move of a booking with its other half in two queries (478, 795), the income and spending of the bookings found in three (389, `months.rs` 133, 222). → fixed where Rust puts the query together: one `MOVED`, one `CATEGORY`, one `OTHER_HALF`, one `BRIEF` for a booking in short. Kept: the text inside `FILTER_CONDITION`, the text of a query stays (#178).
- F4: `next("min", ..)` and `next("max", ..)` choose the comparison by the name of the function of SQL (`months.rs` 114). → fixed: `next_newer` and `next_older`
- F6: `set_needs_no_document` (1128) runs its own `UPDATE`, the example of the decision, `set_account_kind` (1104) and `rename_account` (1041) judge the answer of the core, `card` (649) knows which field of a payslip is its amount. → fixed inside the section, see "The whole section"
- S2: 500 rows of a page (397, `months.rs` 176, 181, `export.rs` 192, `breakdown.rs` 121), six bookings of a party (773), ten letters of a day (684), the last day the archive could hold (88, 96), twelve months of a call (`months.rs` 107). → fixed: `MAX_PAGE_ROWS`, `LATEST_OF_A_PARTY`, `ISO_DAY_LETTERS`, `AFTER_EVERY_BOOKING`, `MAX_MONTHS`. `AROUND_BEFORE` says neither what nor a unit and is `ROWS_ABOVE_A_JUMP`, renamed in `money/tests.rs`.
- S3: `kind_options` (1072) is public and called by its command alone. → kept: K-test is not at stake, but a command without the archive stays a function a test can call, and `account_kind_options` only wraps it for Tauri
- N1 and N4: `card`, `brief` and `to_brief` say no noun of what they give, `why` (253) beside the argument `why_text`, `with` (`months.rs` 76), locals hide `opening` (93), `booking` (1135), `count` and `anchor` (`months.rs` 89, 130). → fixed: `document_card`, `brief_row`, `why_of`, `with_more`
- D1 and E1: a failed query of the move of a booking is "no move" (485, 801, 809), any failure of the head of a booking is "not found" (734), a year that cannot be read is 0 (762), a list of candidates that cannot be read is empty (757). → kept: K-does, named in #191. Fixed: one line where a value cannot be (352, 356, `months.rs` 175, 187).
- `tests.rs`: one test of 163 lines (619), one of 130 (256), one of 105 (508), T1 at 50, 166, 256, 508, 619, the archive opened by hand seven times, locals hide `filter` and `document`. → kept: K-test
- Comments: "(#26)" 1, "(#160)" 34, 70, "(#59)" 62, "(#68)" 64, 72, 643, "(#159)" 66, 1064, 1094, 1101, "(#127)" 74, "(#58)" 155, 225, 267, 292, "(#64)" 157, 342, "(#65)" 162, 165, "(#63)" 167, 640, 1125, "(#86)" 170, "(#158)" 182, "(#64, #87)" 308, "(#32)" 517, "(#46)" 529, "(#102)" 613, "(#26, the owner's word of 2026-11-26)" 617, "(#48)" 1038, the legend 235, doc comments that repeat the name at 48, 143, 175, 187, 193, 216, 230, 252, 333, 375, 560, 581, 592, 606, 707, 876, 997, 1008, 1054, in `months.rs` "(#87)" and "#64" 1, the marker 160, doc comments at 25, 43, 73, in `tests.rs` "#64:" 252, "#63:" 389, "#65:" 449, the steps at 175, 202, 206, 302, 366, 496, 572, 586, 668, 768. What a booking shows when it is opened stood in no decision, see "Decisions that stood in comments". The reckoning stays (`tests.rs` 517, 542). → fixed

### `hand.rs`, `konten.rs` and `balances.rs`

- S1: `refused` (`hand.rs` 20) and `depot_refused` (43) are one mapping over two errors, as `money.rs` 923 and 1047, `folders.rs` 78 and `mail.rs` 56. → kept: each names another type of error of the core, and one function over all of them would need a trait in the core, K-reach
- F6: `set_opening_balance` (83) refuses an opening the statements give, `move_to_hand_account` (243) orders four calls of the core, `remove_hand_account` (201) looks for the links again. → kept: K-reach, the order is told by the two comments that stay (207, 256)
- D2 and E1: a kind of an account by hand that is neither "cash" nor "depot" is `Other` (61). → kept: K-does, named in #191
- N1 and N4: `day` (27) parses a text, locals hide `booking`, `account` and `kind` (61, 90, 250). → fixed: `day_of`
- F6 and S2: the word of a rhythm from its months (`konten.rs` 75), 120 months (61), seven letters of a month (86). → fixed: `rhythm_word`, `MAX_MONTHS`, `MONTH_LETTERS`. Kept: the word stays in the commands, K-reach.
- F6, S1 and N3: `balances_row` (58) picks the ends of the months of the total itself and writes the point of the total beside `point` (86). → fixed: named steps. Kept: the pairs of `balances::all`, K-reach.
- E1: `unwrap_or(u32::MAX)` (`hand.rs` 176). → fixed: one line
- Comments: in `hand.rs` "(#68)" and "Since #160" 1, "(#160)" 50, 239, 268, 290, "(#123)" 184, 198, doc comments that repeat the name at 166, 213, in `konten.rs` "(#91)" 1, 99, 130, 175, 179, "(#159)" 41, the five states 23 and doc comments at 112, 164, in `balances.rs` "(#36)" 1 and doc comments at 15, 100. → fixed

### `document_view.rs`, `document_view/table.rs` and `document_view/sender.rs`

- M1: `document_view.rs` 716 lines of four things: the values of a document and what paid it (18 to 342), deleting and showing a file (344 to 477), the orders (479 to 547) and the corrections (605 to 716). → fixed: `document_view/detail.rs`, `document_view/files.rs`, `document_view/orders.rs`, `document_view/corrections.rs`
- F1, F2 and F6: `detail` (208) 121 lines: the values with their place, the bookings that paid, who paid it, the account outside, the kind of the file. `sender::of_document` (117) 84 lines: a statement, the party, its documents. `delete_all` (365) deletes, looks again and judges the twins. → fixed: named steps
- S1: the day of a stored moment is `local_day` (195) and written again in `detail` (285), the program that opens a path stands in `open_document` (449) and in `folders.rs` (238), a mark as fractions of the page in `place_of` (104) and `review.rs` (151). → fixed: `local_day`, `files::open_in_system`, `commands::mark_on_page`. Kept: `place_of` marks no place on a page without a size and `review.rs` asks nothing of the size, K-does, so each keeps its own guard around the one reckoning.
- N3: `FIELDS` (19) of three positions with a `bool`, `Place` (68) of seven, the rows of `detail` (258), of `sender::of_document` (118, 159) and of `sender::page_text` (219, 226), `[u32; 5]` beside `KINDS` (`sender.rs` 45). → fixed: named fields
- S2: ten letters of a day (226, `sender.rs` 183, 184). → fixed
- D1 and E1: a moment that is none is an empty day (205), a document that is gone has an empty kind of file (322), `let _`-like `.ok()` at 99. → kept: K-does for the first two, the window shows them so. Fixed: one line at the page that fits no `u32`.
- F5: `as i64` on the place of a line (`table.rs` 96, 103). → kept: K-does, the line of a CSV is stored as a negative index and one line says so
- `tests.rs` and `sender/tests.rs`: T1 at 33, 173, 407 and `sender/tests.rs` 25, 99. → kept: K-test
- Comments: "(#46)" 1, "(#88)" 48, 552, 562, 575, "(FA-15)" 51, "(#158)" 132, "(#166)" 136, 249, "(#167)" 138, 250, "(#140)" 194, "(#72)" 355, 432, "(#129)" 369, "(#70)" 420, "(#102)" 589, "(#61)" 605, 620, doc comments that repeat the name at 38, 56, 116, 332, 533, the legend 67, in `table.rs` "(#102)" 1, "(#21, #97)" 56, the doc comment 39, in `sender.rs` "(#88)" 1, doc comments at 73, in the tests "(#88)" `tests.rs` 93, "#72:" 234, "invented" and "(#102)" 262, "(#97)" 378, "(#129)" 435, the steps at 213, 225, 420 and `sender/tests.rs` 69, 172. → fixed

### `documents.rs`, `review.rs` and `names.rs`

- M1: `documents.rs` 770 lines of four things: the intake (19 to 71, 206 to 328), the list of documents with its facts (73 to 114, 148 to 204, 395 to 539), a page and the text of a mail (330 to 393), the checks and the two searches (116 to 146, 655 to 770). → fixed: `documents/intake.rs`, `documents/list.rs`, `documents/pages.rs`, `documents/found.rs`
- V1: `mod tests` (541) stands above 230 lines of code. → fixed
- F6 and N3: `row_facts` (149) and `filed_of` (423) run queries, the facts are keyed by `(i64, String)`. → fixed inside the section. Kept: the key, it is named where it is read.
- F1: `document_rows` (480) 59 lines, the day, the amount and the payment of a row inline. → fixed: named steps
- S2: 50 running and 200 failed jobs (290, 295), 24 hours (286), 20 filed documents (434). → fixed
- E1: a failed fill of the quick search is logged and the search goes on (755), a pick that gives no path is no pick (243). → kept: both say why in their place or their log line
- F6 and S1: `shown` of `review.rs` (100) knows which fields are no amounts, the mapping of `AnswerError` stands three times (200, 227, `document_view.rs` 613), the mark of a reading is reckoned inline (149). → fixed: `refused_or_internal` once in each of the two files, since it logs its place as `id32` does, and `commands::mark_on_page`. Kept: `shown`, K-reach.
- F6: `set_name_template` (89) reads the filed documents of a kind itself. → fixed inside the section: `filed_by_template`
- Comments: in `documents.rs` "(#04)", "(#05)" 1, "(#21)" 19, "(#72)" 22, 28, "(#82)" 67, "(#76)" 69, "(#16)" 85, 677, "(#18)" 87, "(#28)" 92, "(#32)" 93, 479, "(#62, #120)" 96, "(#63)", "(#167)" 103, 112, "(#166)" 108, "(#62)" 116, "(#31)" 330, "(#60)" 384, 404, "(#63)" 453, "Measured on the owner's archive (#46)" 479, "(#120)" 512, "(#80)" 711, 743, doc comments that repeat the name at 38, 56, 227, 248, 276, 395, 466, in `review.rs` "(#17)" 1, "(#57)" 50, "(#152)" 52, "(#169)" 101, doc comments at 38, 56, 78, 117, in `names.rs` "(#18)" 1, doc comments at 14, 23, 76. → fixed

### `taxes.rs`

- M1: 622 lines of two things: the types of the window and their mapping (17 to 222, 268 to 522), the commands. → fixed: `taxes/rows.rs` holds the types and how a year and the year beside it become them
- F1, F2 and F6: `year_row` (326) 129 lines, the groups of the return summed inside the struct (367). → fixed: named steps. Kept: the sum of the groups stays in the commands, K-reach, named for #185.
- N3 and S1: `reckoning_row` (272) reads a tuple of five, the groups are pairs read as `(one, _)` (368), `count` (268) and `small` (345) are one function, the amount with its sign is written beside `amount` (492). → fixed: `reckoning_row` builds its row in each arm, `Counted`, `count`, `signed_amount`
- D2 and S2: `"erstausbildung"` (381) beside `taxes::ERSTAUSBILDUNG`, ten letters of a day (322). → fixed
- N1: `cents` (557) converts a percent too. → fixed: `count_of`
- E1 and D1: a count below 0 is 0 (269). → fixed: one line
- Comments: "(#41)" 1, "(#58)" 39, "(#92)" 60, 102, 111, 122, 138, 149, 160, 524, "(#128)" 380, 537, doc comments that repeat the name at 65, 67, 105, 107, 457, 572. → fixed

### `evaluations.rs`, `breakdown.rs`, `chat.rs` and `export.rs`

- F1 and F2: `steps_row` (`evaluations.rs` 272) 127 lines: the bridge with its steps, the groups, the weeks, the grid, the figures, the years. `breakdown::of` (100) 239 lines: the range, the filter of a category, of a party or of a search, the months of every year, the side, the months with their share, the mean, the highest and the lowest, what changed. `ask_chat` (212) 80 lines: the history, the answer of the model, what is kept. → fixed: named steps
- F3: `booked` (`breakdown.rs` 90) takes five arguments, two of them the ends of a range. → fixed: `Range`. `keep` of `chat.rs`, cut out of `ask_chat`, takes what was asked as `Asking`.
- S1: the months in German stand in `breakdown.rs` (64) beside `recurring::MONTHS`, the name of a month of `YYYY-MM` in `month_name` (79) and `money/months.rs` (187), a step of the chat for the window in `message_row` (115) and `ask_chat` (242), the largest part of a side twice in `chat_starters` (367, 379), "written" with its line three times in `export.rs` (92, 169, 206), every booking a filter leaves page by page in `export.rs` (185) and `money/months.rs` (169). → fixed: `money::months::month_word`, `step_row`, `largest`, `written_outcome`, `page::every_row`. Kept: the year of a month is written as a number in "Umsätze" and as its four letters in an "Aufstellung", K-does, so each writes its title around the one word.
- N3: the category and the party of `breakdown::of` are rows read as `(_, name, _)` (144, 145). → fixed
- D2: the three lookups an "Aufstellung" knows are text (`breakdown.rs` 131, 166, 189) beside `chat::Tool`. → kept: K-stored and K-reach, `Asked.tool` is stored text and `Tool` is private to the chat (#178)
- S2: five years (`evaluations.rs` 279), twenty calls of twelve months (`breakdown.rs` 215, 210, 217), tenths of a percent (266), three starters (`chat.rs` 391), ten letters of a day (`breakdown.rs` 311). → fixed
- N4: locals hide `from` and `to` (`evaluations.rs` 446), the closure `days` its argument (455), `fn id` its closure (151), in `ask_chat` `chat`, `answer`, `archive` and `asked`, which is the question, a lookup and the list of them (235, 264, 268, 276, 277). → fixed
- F4 and F3: `tax_year_into` (`export.rs` 79) takes five arguments, the last a flag. → kept: K-reach, it hands the flag to `export::tax_year`, which #178 kept for the same reason
- D1 and E1: `booked` reads a failed query as 0 (96), a row that cannot be read is left out (143, 174), a day that is none in `balance_days` is an internal fault (450), a folder the dialog cannot name is "cancelled" (`export.rs` 118, 149), a poisoned lock keeps no folder (49, 95), `let _ = .emit` (`chat.rs` 241). → kept: K-does for the first four, named in #191. Fixed: one line at the lock and at the event.
- Comments: in `evaluations.rs` "(#33)", "Since #112" 1, "(#86, #112)" 245, "(#86)" 430, doc comments that repeat the name at 23, 62, 66, 249, 414, in `breakdown.rs` "(#90)", "(#64)" 1, "(#134)" 188, "(#151)" 211, doc comments at 15, the what at 102, in `chat.rs` "(#42)" 1, "(#90)" 24, 30, 202, 239, 295, 337, 356, "(#58)" 54, in `export.rs` "(#69)" 1, doc comments at 24, 30, 209, in `breakdown/tests.rs` the steps at 37, 97. → fixed

### `settings.rs`, `folders.rs`, `days.rs`, `parties.rs`, `paid_by.rs`, `recurring.rs`, `mail.rs`, `joined.rs`, `salary.rs`, `hints.rs` and `background.rs`

- F1: `start_days_row` (`days.rs` 121) 119 lines: the groups, a day as booked, a day as expected, what is awaited, what goes out until the salary. → fixed: named steps
- F2 and N3: `model_status` (`settings.rs` 125) reads the settings, asks Ollama and maps both through two tuples of four (128, 142). → fixed: `ModelSettings` and `OllamaAnswer`
- F6: `archive_info` (51) counts with three queries, `row` of `recurring.rs` (59) reads the category of a party and each of twelve payments. → fixed inside the section
- S1: the program that opens a folder (`folders.rs` 238) beside `document_view::show_in_folder`, `folders::add(..).map(|_| ())` twice (147, 168), four closures that pick one case of `Thing` (`joined.rs` 67), the two `MarkError` mapped by the same lines (`paid_by.rs` 129, 161). → fixed: `files::open_in_system`, `watch`, and each case of `Thing` is matched where its field is filled. Kept: the two `MarkError`, two types of the core, K-reach.
- S2: 400 days (`days.rs` 127), twelve payments (`recurring.rs` 68). → fixed: `MAX_DAYS`, `HISTORY_PAYMENTS`
- N4: `fn ids(ids)` (`hints.rs` 30), `fn rows` and `fn row` named alike in four files. → fixed: `ids_of`. Kept: `rows` and `row`, each is said with its module.
- V1: `with_ready` between the commands of `paid_by.rs` (99), `period_row` below its command (`salary.rs` 103), a `use` inside a test (`settings.rs` 443). → fixed. Kept: the `use` in the test, K-test.
- D1 and E1: a count of jobs that fails is 0 (`settings.rs` 136), a model is taken unchecked where Ollama does not answer (264), the category of a party that cannot be read is none (`recurring.rs` 66), `let _ = create_dir_all` (`folders.rs` 237), the handle of the first round is dropped (`mail.rs` 91), autostart the system cannot tell is off (`background.rs` 42), `unwrap_or(u32::MAX)` (`folders.rs` 141). → kept: K-does for the count and the category, named in #191. Fixed: one line at each of the others, the comment at 262 of `settings.rs` says the second already.
- `settings.rs`, tests: T1 at 381, 431, 453. → kept: K-test
- Comments: in `settings.rs` "(#49)", "Since #67" 1, "(#77)" 28, "(#82)" 34, "(#67)" 112, 202, 305, "(#76)" 118, 175, 182, "(#141)" 262, "#67:" 380, doc comments that repeat the name at 38, 205, 321, the steps at 423, in `folders.rs` "(#27)" 1, "(#78)" 24, 29, 37, 53, 118, 173, "(#79)" 324, doc comments at 15, 250, in `days.rs` "(#89)" 1, 101, 241, "(#172)" 65, 73, 84, "(#133)" 115, doc comments at 23, 34, 44, in `parties.rs` "(#66)" 1, "(FA-46)" 21, doc comments at 14, 28, 85, in `paid_by.rs` "(#166)" 1, "(#167)" 150, doc comments at 15, 38, 86, in `recurring.rs` "(#34)" 1, "(#52)" 35, 37, 39, "(#58)" 47, doc comments at 15, 43, in `mail.rs` "(#29)" 1, "(#31)" 26, the doc comment 14, in `joined.rs` "(#73)" 1, in `salary.rs` "(#35)", "(#112)" 1, 42, "(#65)" 36, the doc comment 16, in `hints.rs` "(#39)" 1, "(#65)" 75, the doc comment 61, in `background.rs` "(#71)" 1. → fixed

### Counted after

With `node scripts/count-code.mjs` on the section, on 2026-12-07: 46 files, 11 321 lines (2 039 in tests), 605 comment lines (538 of them doc comments), 422 functions, 47 of them in tests. Before: 32 files, 10 679 lines, 655 comment lines, 335 functions.

Over a threshold are 11 functions and no file, each listed above as kept:

- By lines, in code: `builder` of `mod.rs` (161), one list handed to one macro.
- By arguments, in code: `ask_chat` (6), `create_hand_account`, `list_booking_months` and `not_recurring` (5), K-shape, they are what the window calls. `tax_year_into` of `export.rs` (5), K-reach.
- By lines, in tests: three tests of `money/tests.rs` (163, 130, 105) and the one of `breakdown/tests.rs` (114). K-test.
- By depth, in tests: `no_command_runs_on_the_main_thread` of `mod.rs` (5). K-test.

No function of the code but `builder` is over 60 lines, none is deeper than 3, and no file is over its threshold: `money.rs` went from 1 157 lines to 172 with five files beside it, `documents.rs` from 770 to 131 with four, `document_view.rs` from 716 to 89 with four, `taxes.rs` from 622 to 153 with one.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them. The count command counts a few fewer (655 and 605), since it takes only a line that holds nothing but a comment. They fell from 660 to 609: those of the code from 594 to 582, those of the tests from 66 to 27. The lines of the code grew by 829, from 8 277 to 9 106: fourteen functions over 60 lines and four files over 600 became 87 functions more in fourteen files more, each new file with a head of one or two lines, and E1 asked for a line at every error that is dropped on purpose, about 35 of them. So the comment lines of the code went from 7.2 to 6.4 of every hundred lines. Where a module rose (`breakdown`, `chat`, `document_view`, `documents`), it is by those heads and those lines of E1.

| Module | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `background` | 5 | 5 | 0 | 0 | 78 | 67 |
| `balances` | 7 | 6 | 0 | 0 | 109 | 115 |
| `breakdown` | 21 | 30 | 3 | 1 | 345 | 412 |
| `chat` | 17 | 23 | 0 | 0 | 395 | 403 |
| `days` | 15 | 13 | 0 | 0 | 254 | 252 |
| `document_view` | 92 | 98 | 19 | 9 | 980 | 1 197 |
| `documents` | 62 | 66 | 6 | 0 | 540 | 696 |
| `evaluations` | 30 | 26 | 0 | 0 | 480 | 486 |
| `export` | 13 | 15 | 0 | 0 | 221 | 203 |
| `folders` | 20 | 21 | 0 | 0 | 352 | 328 |
| `hand` | 21 | 19 | 0 | 0 | 302 | 288 |
| `hints` | 6 | 5 | 0 | 0 | 100 | 89 |
| `joined` | 7 | 5 | 0 | 0 | 124 | 121 |
| `konten` | 14 | 13 | 0 | 0 | 210 | 219 |
| `mail` | 11 | 11 | 0 | 0 | 142 | 140 |
| `mod` | 19 | 20 | 8 | 3 | 366 | 393 |
| `money` | 95 | 90 | 27 | 14 | 1 283 | 1 703 |
| `names` | 7 | 5 | 0 | 0 | 125 | 116 |
| `paid_by` | 16 | 15 | 0 | 0 | 183 | 171 |
| `parties` | 12 | 6 | 0 | 0 | 195 | 178 |
| `recurring` | 14 | 12 | 0 | 0 | 165 | 165 |
| `review` | 19 | 12 | 0 | 0 | 232 | 209 |
| `salary` | 10 | 7 | 0 | 0 | 119 | 116 |
| `settings` | 30 | 28 | 3 | 0 | 354 | 374 |
| `taxes` | 31 | 31 | 0 | 0 | 623 | 665 |

**The sample.** `node scripts/count-code.mjs src-tauri/src/commands --sample 30 --seed 179` drew 30 of the comments that stayed. Each was read: 17 say a contract (a format, a unit, an order, what none or a refusal means, what a command does beside its answer), 8 a why, 2 are the head of a file, and 3 said what the name of their type says. Those three went, with 24 more of their kind that a reading of every doc comment of the section with its item found afterwards, 480 of them. None carries a number of an issue, a date or history.

**The tests.** 36 `#[test]` before and 36 after, the same names, compared by a script, with 152 assertions before and after. The test files changed in their comments and in one name, `ROWS_ABOVE_A_JUMP`. The tests of `documents.rs` stay in that file and name what they use from its new files.

**The strings.** Every text between quotation marks of the section outside its tests was compared before and after by a script, white space folded. No German text changed. They are the same but for the texts that now stand once (the months, half of a move, the other half of a pair, a booking in short, the programs that open a path, "written", "[]"), the numbers that are constants now and are written into the same query (`LIMIT 6`, `LIMIT 20`), `min` and `max` with their comparison, which stood as placeholders and are written out in two queries, and the placeholders of `format!` that carry another name. The queries give what they gave.

**The bindings.** `npm run bindings` wrote `src/bindings.ts` anew, since doc comments of commands and of their types went or were cut. Compared without its comments and with white space folded, the file is the same as before: no command, no type and no field changed. The four kinds of an error now stand on one line, where a comment stood between them.

**The names in the decisions.** `knowledge/decision-app-shell.md` named `commands::document_view::open_document`, now `commands::document_view::files::open_document`, and `knowledge/decision-views.md` named `FILTER_CONDITION` in `commands/money.rs`, now `commands/money/filter.rs`. Both follow. `commands::money::bookings_page` of `knowledge/decision-payments.md` is still reached by that name. `knowledge/decision-clean-code.md` names places of this section as its examples at the commit `eaa563c`, which stays the record of what was read then.

**The second readers** (two subagents on Fable 5.2 with a fresh context, each with half of the files, the old files, the new files and requirement 4, decided on the owner's behalf in place of one reader of a diff whose code had moved between files, as #177 and #178 did). They compared every old function with its new place and counted the tests and their assertions. Neither found a change in what the app does. They named places that differ on an input that cannot be, and each stays as it is: a number that fits no `u32` or `i32` is found at another line of the same function, with the same error, the counter of the pages of an export would no longer overflow beyond four thousand million bookings, and an export holds the rows of its bookings for a moment where it held their numbers.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-07, as root in a container, on the commit with the code as it stands): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, a test of #175's section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container. Before that run only the steps without tests ran: `cargo fmt`, `cargo clippy`, `npm run typecheck`, `npm run lint`, and `npm run bindings`, the one generator. The turn of the session was cut once by the usage limit, between the work on the code and the reading of the doc comments. The working tree had kept the work, it was committed as it stood and the session went on.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says ("A decision that lives only in a comment"): `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read and held against the decision `CLAUDE.md` routes its topic to. One stood in a comment alone and was moved before the comment went:

- What a booking shows when it is opened: the booking itself, the documents that paid it or might, its party over the year, the other half of a move, and the statement only as a reference ("(#26, the owner's word of 2026-11-26)", `money.rs` 617). → `knowledge/decision-views.md`, "What a booking shows when it is opened"

The others stand in a decision already: the command off the main thread in `knowledge/decision-stack.md`, "Öffnen" without a permission in `knowledge/decision-app-shell.md`, only a model of this machine in `knowledge/decision-model.md`, the folder of more than 1 000 files in `knowledge/decision-folders.md`, the side an "Aufstellung" counts on in `knowledge/decision-evaluations.md`, the reading connection in `knowledge/decision-archive-file.md`. The comments lose their numbers and keep their why.

### Faults named, not fixed

Cut as #191 (`issues/191-faults-found-reading-the-commands.md`), each seen in the code and none run against real data: a sentence of an error that names another command, the move of a booking that could not be read, a booking that could not be read told as gone, candidates that cannot be read, the category of a recurring payment, an "Aufstellung" that drops what it cannot read, jobs that could not be counted, a day the window sends wrong, a kind of account that is none, a folder the dialog cannot name, and a model taken unchecked.

### Named for #185

Kept here by K-shape and K-reach, for the issue that reads the window and the commands together: the closed sets that cross as text, 0 for "not linked" and for "without a party", the flags and the long lists of arguments of the commands, the tuples of the core the commands read by position, the queries that stand in `commands/` and not in the core, and `id32`, `cents` and `database`, written once per file because each logs its place.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes. Marked on the owner's behalf: the sample held three, which went with their like, as "The sample" says.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type. Marked on the owner's behalf: the strings were compared by a script, and what is worded otherwise stands under "The strings".
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Marked on the owner's behalf: every step passed but `cargo test`, whose one failure is a test of #175's section that cannot pass as root and passed by its name as another user ("The one run of the check" under "Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #180 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #180 in a fresh session on the model that issue names.
4. **Where the chain stops.** #180 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #180 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #177, #178, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
