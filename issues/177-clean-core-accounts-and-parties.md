# #177 The core of statements, accounts and parties is clean

**Goal:** Every file of the modules of statements, accounts, moves, parties and categories keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src-tauri/src/`: `statements`, `accounts`, `account_months`, `balances`, `moves`, `hand`, `depot`, `money`, `days`, `parties`, `categorize`, each with its tests.

Counted on 2026-12-05: 14 516 lines, 917 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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

Read on 2026-12-06 at the commit `ff0d94c`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Seven subagents read the files whole, the session read every file of code itself and every comment of the tests, and opened the places the subagents named. What could not be seen at its place was dropped, among it the claim that `moves::ibans_in` loses an IBAN the reader wrote otherwise (`readers::parse::iban` gives the text as it stands).

**Counted before** with `node scripts/count-code.mjs` on the section: 28 files, 14 516 lines (6 814 in tests), 909 comment lines (659 of them doc comments), 428 functions, 189 of them in tests. Over a threshold: 18 functions by lines, 15 by arguments, 2 by depth, 7 files.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped where the place did not show it. The four reasons to keep of #175 and #176 return and mean here what they meant there. They were decided on the owner's behalf.

- **K-test**: requirement 4 of this issue. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two here, a helper several tests copy (T2) is not moved, and a function the tests call with its arguments keeps them.
- **K-stored**: the text is the spelling the archive stores or a query of another section reads (a rule, a kind, a direction, who gave a category, the kind of a correction).
- **K-does**: settling it would change what the app does or prints (requirement 4). Where it is a fault, the issue cut for it is named.
- **K-reach**: requirement 6 lets this issue reach into another section only for a rename. A tuple, a flag or a list of arguments that the commands of #179 or a module of another section read would change how they are written, so it stays a finding for the issue that reads both sides.

A pair that is named where it is made (`let (id, name) = row`) is no finding of N3 here. A tuple that travels through a signature or is read by `.0` is. The text of a query stays as it is: SQLite has no name for a part of a query, so a condition written in several queries is no finding of S1 unless it is put together in Rust.

### The whole section

- Comments, in every file: the number of an issue or of a requirement ("(#171)", "(FA-28, #23)", "#168 Required 4"), a date and the owner's word, history ("Before, it was a move out", "an archive of before #121", "read better since"), a doc comment that repeats the name, a what above the line that says it, the legend of a tuple, and in tests the steps of a test and "invented". → fixed: each goes or is cut to the part that stays. The places per file stand below.
- S1 nothing twice: a fixed pattern is built with `Regex::new(..).unwrap_or_else(|_| unreachable!(..))` in `statements/layout_a.rs` (18) and four times in `parties.rs` (575 to 598) beside `fixed::pattern`. → fixed
- S1: `INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at)` stands in `moves::record`, `hand::move_to` (329) and `depot::apply_rules` (288), the other half of a move (`INSERT INTO bookings (.. made_by)` with the amount turned round) in `moves::make_half` (253), `hand::move_to` (319) and `depot::apply_rules` (283). → fixed: `moves::Pair` and `moves::Mirrored` store themselves
- S1: `format!("{} {purpose}", other_side..)` with `ibans_in` in `moves.rs` (317) and twice in `depot.rs` (145, 258). → fixed: `moves::ibans_of`
- S1: `checks::chosen(&checks::values(conn, document)?)` in `parties.rs` (515, 545) and `parties/near.rs` (600) beside `checks::chosen_of`, and the sender with its IBAN read from it twice. → fixed
- S1: the umlauts written out are `categorize::folded` (549) and `parties::near::spelled_out` (265). → fixed: one `parties::near::spelled_out`
- S1: "read the mark of a step that runs once, do it, set the mark" is written in `parties::add_shopping_once`, `categorize::ask_again_once` and `categorize::ask_other_again_once`, the query and the insert three times each. → fixed: `once`, `is_done` and `mark_done` in `categorize/again.rs`. Kept: the marks of `naming`, `dates`, `checks/again.rs` and `background` in the other sections, K-reach.
- S1: a day in German (`strftime("%d.%m.%Y")`) is written in `accounts.rs` (187 to 207), `hand.rs` (108) and `depot.rs` (60) and in nine places of other sections. → kept: K-reach, one helper for the whole code is for the issue that reads all sides (#185)
- S1: `SELECT id, name .. FROM accounts ORDER BY name, id` in `accounts::list`, `balances::all` and `account_months::months`, each with other columns. → kept: the text of a query stays
- D2 a closed set is a type: the rule of a move (`"move.own-iban:1"`), the direction of a category (`"in"`, `"out"`), who gave a category (`'owner'`, `'model'`), the source of an opening (`'owner'`, `'statement'`), the kind of a correction (`'merge'`, `'split'`), the layout of a statement (`"A"`, `"B"`), the state of a document in `days::CameIn.state` and the rhythm in `categorize::Context.rhythm` are text. → kept: K-stored for the texts the archive stores, K-reach for `CameIn.state`, which the commands hand to the window, and K-does for the rhythm, which is a word of the question to the model. Fixed: `accounts::OPENING_BY_OWNER` where Rust compares the source in two files.
- Money as a bare `i64`: `account_months::{Month, Reckoning, Pair}`, `days::{Booked, BookedDay, ExpectedPayment, ExpectedDay, Everyday, UntilSalary}` hold cents as `i64` where `knowledge/conventions.md` wants `Cents`. → kept: K-reach, the commands of #179 copy them into the types of the window field by field
- T2: `fn ready`, `fn account`, `fn statement` and `fn booking` stand in the tests of every module of the section, each with its own copy, and the same statement of a current account is set up by hand in `hand/tests.rs` three times. → kept: K-test
- E1: a day past the end of the calendar stays the day (`checked_add(..).unwrap_or(day)`), a stored day that is none is left out (`.parse().ok()`), a text that cannot be read is an empty value (`serde_json::from_str(..).unwrap_or_default()`), a count too large for its type is the largest (`unwrap_or(i64::MAX)`, `unwrap_or(u32::MAX)`). → fixed: one line says why at each, or the name of the function that does it

### `statements/mod.rs`

- F1: `store` (188) 75 lines, the head of a statement written with ten parameters twice. `rebook` (323) 79 lines, its steps marked by comments, eight statements of SQL between calls. → fixed: `Summed` holds a statement with its sum and writes its head, `rebook` is a row of named steps in `statements/rebook.rs`, since `mod.rs` had 604 lines with them
- N3: the local `Row` of `rebook` (324) of five positions read by `.0`, the same five in `same_bookings` (300). → fixed: `Stored`
- N3: `difference_of` (531) answers `(Cents, Cents, Cents, i64)`. → kept: K-reach and K-test, `checks.rs` and `review/questions.rs` read it
- S1: "the newest older twin of a booking" is a query in `rebook` (372) and a part of one in `hand_back` (469). `forget` (493) asks the statement of a document twice, for its id and for its account. `OLD_OF` (317) and the `of` of `detach` (451) are built the same way, "links, pairs, corrections, tax assignments, then the bookings" stands in `rebook` (391), in `detach` (452) and in `forget` (513). → fixed: `older_twin`, `earlier`, `drop_bookings`
- F4: `overlap::hand_over_as(.., true)` is called with a bare flag (379, 477). → fixed, see `overlap.rs`
- S3: `insert_bookings` (264) answers the ids and no caller reads them. → fixed
- S2: the four last letters of an IBAN (125). → fixed: `IBAN_TAIL`
- V1: `account_name` stands above `account_of`, `forget` below its helpers, `OLD_OF` between the functions. → fixed
- Comments: "(FA-25, #20)" 1, "#110" 137, "(#126)" and "(#32)" 186, "(#126)" 319, 406, "(#151)" 367, "(#125)" 448, "(#122)" 465, doc comments that repeat the name at 29, 60, 65, 120, 482, 492, the what at 382. The lessons stand in `knowledge/decision-statements.md`. → fixed

### `statements/layout_a.rs` and `layout_b.rs`

- F1: `layout_a::read` (93) 109 lines: the balances, the IBAN, the number, the bank, the table and the opening day. `layout_b::table` (107) 74 lines: the head and the rows. → fixed: named steps, `Table` of layout A walks the lines
- S1: the amount with its side is written out in two patterns of layout A (24, 29), "Umsatzanzeige" at the start in `looks_like` (72) and `table` (111) of layout B. → fixed
- N4: the function `day` of layout A is hidden by a local in `value_day` (84) and in `read` (187). → fixed: `full_day`
- N3: `layout_b::Table.rows` is `Vec<(Booking, Cents)>`. → kept: K-reach, `commands/document_view/table.rs` reads it
- N2: `layout_b::lines_of` answers `pages::Line` where `read` takes `readers::Line`. → kept: K-reach, the intake turns one into the other
- S3: `recognizes` of layout A and `NAME` of both layouts are public and used in their file alone. → fixed: private
- D2: "S" and "H", "alter" and "neuer" are compared as text. → kept: they are the words the bank prints, read from the pattern beside them
- E1: a cell that is not there is an empty text (`pick`, 154), a booking that cannot be read refuses the whole statement (160, 165). → fixed: one line each
- Comments: "(#141)" 81 and in the test 213, "(#102)" 89, "as the owner's bank writes it" 14, doc comments that repeat the name at 35, 67, 182, 217. → fixed

### `statements/overlap.rs`

- F4: `hand_over_as(conn, from, to, fresh)` (200), `hand_over` its wrapper. → fixed: `hand_over` and `hand_back`, what both do is `move_what_hangs`
- D1: a booking that gives way where the newer statement has none gives way "to itself" (141, 161). → kept: K-stored, `replaced_by = id` is what the archive holds and every query of the code reads
- V1: `inside` and `touches` stand above `load`. → no finding, they are methods of the type they stand in
- Comments: "(#122)" and the owner's word of 2026-12-01 at 1 (stands in `knowledge/decision-statements.md`, "The newer statement counts"), "the lesson of the moves, #23" 6, "(#141)" 159, 198, 206, "before #122" 176, doc comments that repeat the name at 12, 148, the what at 98. → fixed

### `statements/tests.rs`

- Two tests over 100 lines (682, 793), T1 at 125, 149, 193, 294, 328, 439, 529, T2: the archive, the documents, the links and the check of the foreign keys are set up by hand in several tests, helpers stand between the tests, `let _ = store(..)` 496. → kept: K-test
- Comments: "Invented .. Every value is made up" 17, 262, 628, "(#110)" 194, "(#115)" 563, "before #122" 601, "(#126)" in an assertion message 875 and at 910, the steps of a test at 221, 481, 491, 821, 843, 850. The reckoning behind an expected value stays (400, 431, 752). → fixed

### `accounts.rs`, `accounts/kinds.rs` and `accounts/tests.rs`

- V1: `mod tests;` stands in the middle (308), `RenameError` and `rename` after it, `parse_day` and `counted_through` above their callers, `AFTER_OPENING` between the functions. → fixed
- N2: `Listed` (272) is the fourth type of that name the decision counts. → fixed: `ListedAccount`. No other module names the type.
- N3: `Listed.bank_balance` is `Option<(Date, Cents)>`, `kinds::of` answers `(Kind, Expects)`. → kept: K-reach and K-test
- N4: the local `opening` hides the function at 44, 93, 114 and 218. → fixed
- S1: `balance_on` (92) and `counted_on` (113) begin with the same six lines. → fixed: `opening_on`
- N1: `Expects::None` and `account_months::MonthState::None` read like the `None` of an `Option`, the tests write `Option::None` beside them. → kept: K-test, and each is the case its type means ("keine" Auszüge, no state)
- E1: a statement whose day is none is left out of the findings (226), an unknown code reads as the default (`kinds::of`, said by its doc comment). → fixed: one line at the first
- `accounts/tests.rs`: `statement` (25) takes seven arguments, T1 at 60, 112, 219, 268, 312, 371. → kept: K-test
- Comments: "(FA-27, #22)" 1, "(#127)" 84, "(#160)" 89, "(#122)" 136, "(#159)" 216, "(#48, decided by Fable 5.2 for the owner)" 322, in `kinds.rs` "(FA-93, #159)" 1, "(#91)" 73, doc comments that repeat the name at `accounts.rs` 12, 67, 157, 178, 270, 311 and `kinds.rs` 8, 70, 105, in the tests the steps at 126, 224, 295, 317 and the name of the test again at 174. The reckoning stays (206, 248, 355). → fixed

### `account_months.rs` and `account_months/tests.rs`

- F1 and depth: `months` (145) 128 lines and depth 4: the rhythm, the month an account began, the state of each month and the balance that stands at it, two queries between. → fixed: `Covering` holds what is known of one account, each question is a method
- N3: `covered` answers `Vec<(Date, usize)>` read as `(_, at)` in seven places, `MoveRow` (293) of six positions with its legend. → fixed: `Span`, `Moved`. The six columns of `statements` are named where they are read, no finding.
- S2: a quarter of three months and a year of twelve (173, 233). → fixed: `QUARTER`, `YEAR`
- N4: the local `months` hides the function (197). → fixed
- S1: the day of the opening and who typed it are read by two queries (152, 180) beside `accounts::opening`. → fixed
- E1: `u8::try_from(months).unwrap_or(1)` (272) turns back a number that was a `u8`. → fixed: the rhythm stays a `u8`
- `account_months/tests.rs`: `statement` (15) takes eight arguments under a bare `#[allow(clippy::too_many_arguments)]` (12), T1 at 50, 180, 383, 431, the assertion messages "#132" at 276 and 316. → kept: K-test for the tests. Fixed: `#[expect(.., reason = ..)]`, the messages get words.
- Comments: "(#91)", "#22 and #23" 1, "(#159)" 19, 46, 226, "(#68)" 21, "(#115)" 96, "(#132)" 130, 295, 301 with "Before, it was a move out", "(#91)" 288, the legend 292, a comment on the wrong item 35, doc comments that repeat the name at 12, 27, 31, 40, 51, 144, in the tests the steps at 64, 86, 144, 198, 373, 414. The reckoning stays (54, 105, 114, 229, 248, 347, 400, 464). → fixed

### `balances.rs` and `balances/tests.rs`

- F1 and F2: `of_account` (44) 65 lines, two queries and a loop. → fixed: named steps
- S1: "every day from the first to the last" is a loop in `of_account` (90) and in `all` (159). → fixed: `days_through`
- N1 and N4: `next` (38), `a`, `d` (148 to 154), the local `accounts` hides the module (139). → fixed
- N3: `Total` is `Vec<(Date, Cents)>`, `all` answers `(Vec<Account>, Total)`. → kept: K-reach, `days.rs`, `chat.rs`, `evaluations/steps.rs` and the commands read both
- `balances/tests.rs`: `statement` (19) takes eight arguments under a bare `#[allow]` (18), T1 at 54, 103, 131, 168, the two seconds of 194. → kept: K-test. Fixed: `#[expect(.., reason = ..)]`.
- Comments: "(#36, FA-40)" 1, "(#160)" 73, the pointer at 48, doc comments that repeat the name at 15, 120, 123, 175, in the tests the steps at 123, 162. → fixed

### `moves.rs`

- M1: 872 lines of four things: what a booking says of itself (72 to 215), the search with its rounds (53 to 599), taking the pairs back and finding them again (601 to 698) and what the other modules do with a half (700 to 869). → fixed: `moves/signs.rs`, `moves/search.rs`, `moves/halves.rs`. The names other modules use stay reachable as `moves::..`.
- F4: `pick(.., both_sides, split)` (422), called as `false, true`, `false, false` and `true, true`. → fixed: `the_one` and `first_of_equal_parts`, the caller asks `clear_from`
- F3: `record` (217) and `Search::pair` (465) take six arguments. → fixed: `Pair` stores itself, the search knows its moment
- S1: `is_move` (830) only hands on `paired` (96). `is_alone` (702) writes the condition of `alone_pair` (717). The free bookings of one amount on a day are counted in `clear_from` (395) and in `pick` (447), the day and the cents of the inputs are set in `pair` (475) and `alone` (590). → fixed
- N2 and N4: `by_rule` (771) is a condition of SQL here and a category in `categorize`, `Candidate.names` are accounts and `Search.names` the owner's names, the closure at 325 hides `own`. → fixed: `made_by_a_rule`, `names_accounts`, `owner_names`
- N1: `marked` and `internal` (172, 178), `starts` (366), `decided` (69). → fixed: `is_marked_a_move`, `is_marked_internal`, `may_start`, `said_by_the_owner`
- S2: two to four words of a name (135), printed at least twice (145), the name of the savepoint three times (668). → fixed: `WORDS_OF_A_PERSONS_NAME`, `MIN_TIMES_PRINTED`, `SAVEPOINT`
- E1: `let _ = conn.execute_batch("ROLLBACK ..")` (675). → fixed: one line says why
- S3: `owner_names` and six of the seven rules are wider than their use. → kept: K-test, the tests name them
- F5: `take_back` and `keep_identity` change and answer, `by_iban` makes a half while it searches. → kept: their doc comments say it, a contract
- V1: `find` stands below all it calls, the types between the functions. → fixed with the split
- Comments: "(FA-28, #23)" 1, "(#108)" 20, 92, 177, 419, 571, "(#171)" 25, 39, 119, 183, 260, 372, 418, 488, 572, 661, "(#171, the owner's word of 2026-12-02)" 28, 32 (stands in `knowledge/decision-statements.md`, "Moves found whole"), "(lesson of 1.0)" 86, "(#160)" 664, 691, 852, "(#23)" 736, "(#125)" 738, 780, 795, "(#68)" 770, "(#151)" 806, doc comments that repeat the name at 53, 63, 171, 271, 346, 464, 536, 601, 618, 829, the what at 73, 249. → fixed

### `moves/tests.rs`

- 1 090 lines, a test file over 1 000. `booking` (15) takes seven arguments, one test of 101 lines (807), T1 at 142, 196, 305, 468, 566, 638, 916, 981, the local `marked` hides the function (147), `PairRow` (545) with its legend, helpers and constants between the tests. → kept: K-test. The file falls by the comments that go.
- Comments: "(lesson of 1.0)" 201, "(#108)" 309, "(#125)" 413, the marker "---------- #171: moves found whole ----------" 515, "An invented owner" 517, the steps of a test at 221, 277, 330, 357, 367, 394, 480, 492, 574, 599, 740, 768, 813, 819, 847, 891, 900, 998. The reckoning stays (643, 662, 681, 931), why the third IBAN is none (519), and the legend of `PairRow` (544), which stays a tuple. → fixed

### `hand.rs` and `hand/tests.rs`

- F3 and F4: `record(conn, id, before, removed, now)` (195), five arguments and a flag. → fixed: `Stood` is a booking as it stood and records what became of it
- F3: `create_account` (70) takes six arguments. → kept: K-reach and K-test
- N3: `StatementBooking` (286) of six positions with its legend, the three positions of `current` (189). → fixed
- S1: `HandKind::code` (60) spells three kinds beside `accounts::kinds::Kind::code`. The day of a booking is parsed with the same refusal in `validate` (128) and `move_to` (315). → fixed
- S3: `BY_OWNER` is public for its tests alone. → kept: K-test
- A bad day and a change that cannot be read are refused as "Nicht gefunden." (128, 202, 271). → kept: K-does, named in #189
- `hand/tests.rs`: one test of 111 lines (252), T1 at 33, 89, 158, 367. → kept: K-test
- Comments: "(#68, ..)" and "(FA-28)" 1, 289, "(#160)" 54, 373, "(#159)" 83, "(#127)" 103, 223, "(#151)" 137, 223, "(#171)" 311, "(#123)" 362, the legend 285, doc comments that repeat the name at 13, 50, 91, 144, 167, 337, 347, in the tests "(#127)" 390 and "(#151)" 450 in assertion messages and the steps at 47, 82, 126, 238. → fixed

### `depot.rs` and `depot/tests.rs`

- F1 and F2: `apply_rules` (215) 82 lines: the rules, the bookings that are open, which rule speaks for a booking, the opening, the half and the pair. → fixed: named steps
- N3: `Rule` (199) of five positions and `Open` (201) of seven with their legends, `payee_of` answers `(Option<String>, Option<i64>, String)`. → fixed: named fields, `Payee`
- N3: `value_on` and `values` answer `(Date, Cents)`, `Depot.value` holds it. → kept: K-reach and K-test
- F3: `set_value` (46) and `always` (173) take five arguments. → kept: K-reach
- N4 and N1: the local `of` hides the function (260), `let tx = conn` (280) is no transaction. → fixed
- S3: `is_depot` is public and used here alone. → fixed: private
- E1: `unwrap_or(Cents::new(0))` (126). → fixed: `Cents::ZERO` and why
- `depot/tests.rs`: `paid` (40) takes six arguments, two tests over 100 lines (165, 350), T1 at 85, 289, locals hide `giro` and `depot`. → kept: K-test
- Comments: "(FA-94, #160)" 1, "(#171)" 237, "(#127)" 272, the legends 198, 200, doc comments that repeat the name at 13, 32, 71, 83, 99, 166, in the tests "invented" 16 and the steps at 91, 151, 182, 187, 202, 214, 241, 246, 271, 314, 322, 377, 422, 429, 441, 454. The reckoning stays (263). → fixed

### `money.rs`

- No function, argument list or file over a threshold. The sign is read in `parse_decimal` (40) and in `parse_de` (84). → kept: the two read other signs, a machine writes no U+2212
- T1: `refuses_a_point_before_the_cents_and_says_what_was_meant` (226), `refuses_what_is_no_amount` (249). → kept: K-test
- Comments: "(FA-05)" 1, doc comments that repeat the name at 5. → fixed

### `days.rs` and `days/tests.rs`

- M1: 643 lines of three things: what was booked on the days back, what is expected ahead, and the payslips that are awaited. → fixed: `days/booked.rs`, `days/expected.rs`, `days/awaited.rs`
- F1 and F2: `days` (435) 189 lines, its steps marked by comments at 449, 494 and 570, a query between. `awaited_payslips` (357) 75 lines. → fixed: named steps
- Depth: `expected_payments` (155) depth 4. F3: `forecast` (293) takes five arguments. → fixed: `payment_on`, and `Outlook` holds what the forecast starts from
- N3: `BookingOfDay` (217), nine positions, the example of the decision. The documents of the days are five positions read by `.3` (496), `ranked` three sorted by `.0` and `.2` (461), `paid` (369), `lowest` (599). → fixed: named fields
- N4: locals hide `everyday` (585), `days` (598), and the modules `recurring` (537) and `salary` (576). → fixed
- N1: `day_after(day, days)` is called with days back (179, 413, 436). → fixed: `plus_days`
- S1: the count of months of a day is `month_index` (349) and a closure (359). → fixed
- S2: 400 payments of a run (167), 400 days ahead (581), six payslips (374), two months ahead (402), the 25th and ten days after the end of a month (418), and the names `EVERYDAY_LEAST`, `OF_THESE_DAYS`, `PAYSLIP_AROUND`, `AWAITED_BACK`, `GROUPS` say no unit. → fixed
- D1: `Group` says "the rest" by `id: None` and by `rest`, a booking without a name is "Buchung" (544). → kept: K-reach for `Group`, K-does for the word the window shows
- S3: `expected_payments` is public and used here alone. → fixed
- M1: `local_today` (638) is the owner's day for eight other modules. → kept: `knowledge/conventions.md` names it there
- A forecast without a balance starts from 0 (589). → kept: K-does, `until_salary` is none then and the window shows no line
- `days/tests.rs`: `document` (203) takes six arguments, T1 at 82, 147, 180, 264, 301, 441, 514, locals hide `ready` and `document`. → kept: K-test
- Comments: "(#89, FA-43)", "(#172)", "#34" 1, "(#84)" 20, "(#172)" 27, 72, 353, 495, 571, "(#133)" 137, 571, "(#135)" 476, "(#140)" and "was yesterday" 636, the legend 216, the markers of the steps 368, 449, 494, 570, doc comments that repeat the name at 33, 42, 52, 111, 202, 292, 434, in the tests "(#172)" 102, 192, "(#133). Before, .." 191, a comment on the wrong item 14, the steps at 110, 122, 276, 289, 352, 472, 532. The reckoning stays (185, 190, 270, 448, 461, 493). → fixed

### `parties.rs`

- M1: 971 lines of four things: the categories and their list (7 to 219), the payee a booking names (221 to 255, 574 to 750), joining and parting (321 to 429, 808 to 965) and the party of a spelling. → fixed: `parties/categories.rs`, `parties/payees.rs`, `parties/joins.rs`. The names other modules use stay reachable as `parties::..`.
- F1 and F2: `refold` (325) 102 lines: the parted parties, the groups, the weight of a party, the merge and the marks. → fixed: named steps
- F3 and F4: `choose_category(.., for_party, now)` (762), five arguments and a flag. → kept: K-reach and K-test
- N3: the aliases of `refold` are four and three positions read by `.0` and `.1`, the weight `(bool, i64)`, the documents of `payees_by_documents` `(i64, String, bool)` (719). → fixed: named fields
- S1: the name before the SEPA references is cut in `payee_of` (621) and in `bought_at` (648), `without_legal_form` runs twice in `fold` (310, 314), the table check twice (53, 112). → fixed. Kept: the second `without_legal_form`, K-does, the name of a shop can end in a legal form the first run did not see.
- S1: who the owner parted is read in `refold` (339) and in `near::kept_apart` (399). → kept: K-does, the two differ for a correction that names one party only
- S2: the sign `#` of a spelling `refold` marked (334, 356, 411, 417, 919), three digits of a store's number (277). → fixed: `MARK`, `MIN_DIGITS_OF_A_STORE`
- N1: `let tx = conn` (490). F5: `party_of` answers and makes the party. → fixed: the first. Kept: the second, its doc comment says it, and K-reach.
- S3: `DEFAULT_CATEGORIES` and `bank_fee` are public and used in the section alone. → kept: K-test for the first. Fixed: the second.
- D1: an empty text is "no key" in `fold` (306). → kept: K-reach, `links` and `payments` compare the key as text
- V1: constants and patterns between the functions, `clean_name`, `taken` and `iban_in` above their callers, the modules declared last. → fixed with the split
- `undo` moves nothing back that `merge` moved beside spellings, bookings and documents, a detail that cannot be read counts as undone, `taken` reads one row, `choose_category` for a whole party changes one booking when the booking has none. → kept: K-does, named in #189
- Comments: "(FA-30, #25)" 1, the owner's word of 2026-11-26 at 7 (stands in `knowledge/decision-parties.md`), "(#121) .. Before it" 41, 46, 49, "before #25" 52, 111, "(#151)" 165, "(#105)" 221, 224, 238, 241, 606, "(#98)" 257, 262, 268, 271, 303, 321, 620, 670, "(#117)" 303, 308, 533, "(#148)" 379, 847, "(#43)" 498, 657, 778, "(#110) .. as before" 516, "seen by the owner on 2026-12-02" 578, "(#111)" 588, 595, 699, "(#116)" 590, "(#168)" 644, "(#149)" 793, 892, "(#166)" 837, "(#160)" 842, doc comments that repeat the name at 109, 174, 480, 752, 867, 926, the what at 406, 718, 782. → fixed

### `parties/near.rs`

- M1: 654 lines of two things: the chains (9 to 154, 630 to 654) and the names that are alike. → fixed: `parties/chains.rs`
- F1 and F2: `merge_alike` (431) 129 lines: the parties, the groups, the category of a group, the merge and the name. → fixed: named steps
- N3: `Apart` (394) is a pair of sets with two doc comments, the rows of `merge_alike` five positions, `Party.rule` an `Option<Option<i64>>`. → fixed: named fields. Kept: the verdict of a rule, see `categorize.rs`.
- S2: three letters of a first word (318), eight of a name cut and joined (327), two to four words of a person of two letters (333, 336). → fixed
- N4: `chain` is a function, a closure's argument and a loop's (18, 151, 634). → fixed
- E1: a query that fails reads as "not the owner's name" (378). → kept: K-does, named in #189
- S3: `words_of`, `alike` and `named_by_app` are public and used here alone. → fixed: private
- Comments: "(#117)" 1, 567, 630, "(#148)" 338, 371, 475, 502, the two doc comments of `Apart` 392, doc comments that repeat the name at 140, 357, the what at 469, 532, 547. → fixed

### `parties/overview.rs`, `parties/tests.rs` and `parties/overview/tests.rs`

- N4: the local `spellings` hides the function (54). → fixed. The pair `(Spelling, String)` (95) is named where it is read, no finding.
- F5: `rename` (140) also marks the name as the owner's. → kept: its comment says why, a contract
- `parties/tests.rs`: one test of 105 lines (233), T1 at 45, 76, 161, 204, 442, 504, 606, 669, 679, 731, `party_named` answers a pair read by `.0`, the assertion messages "#149" 662, 674, "(#148)" 713, "#148" 759. → kept: K-test. Fixed: the messages get words.
- Comments: in `overview.rs` "(#66)" 1, "before #43" 33, "(#149)" 128, "(#148)" 142, "(#43)" 150, doc comments that repeat the name at 12, 27, 41, 93, in the tests "invented" 12, 386, "(#101)" 209, "As before #101" 248, 354, "(#117)" 386, "before #121" 626, "#168 Required 4" 764, the steps at 290, 464, 623, 637, 664. The reckoning stays (225, 406, 580, 698, 701, 782). → fixed

### `categorize.rs`

- M1: 1 221 lines of five things: the words of the rules (93 to 520), the rules (522 to 723), the question to the model (16 to 91, 725 to 918), the pass (920 to 1012, 1190 to 1218) and what an older archive catches up on (1014 to 1188). → fixed: `categorize/words.rs`, `categorize/rules.rs`, `categorize/question.rs`, `categorize/again.rs`. The names other modules use stay reachable as `categorize::..`.
- N3: the categories travel as `&[(i64, String, String)]` through eight signatures, the verdict of a rule is an `Option<Option<i64>>` whose `Some(None)` the doc comments explain, `Context.typical` is `(Cents, u32)`. → kept: K-test, the tests build the list and compare the verdict and the context as they are
- F3 and F4: `rule_of` (658) takes five arguments, `incoming` chooses the direction in three signatures. → kept: K-test, the tests call `rule_of` and `by_rule` with them. The three catch-ups ask through `Asked::rule`.
- S1: `ask_again_once` (1088) and `ask_other_again_once` (1145) are one function twice, the category of a name in a direction is found in `in_direction` (533) and in `ask` (837). → fixed: `once`, `Asked` and `forget_the_answer` are what the two share, each keeps its query, and `ask` asks `in_direction`
- F1: `rules_over_model` (1018) 59 lines of three verdicts on a party, each with its statement. `context_of` (869) reads, counts and picks. → fixed: named steps
- N3: the bookings of `context_of` are read by `.0` and `.1` (878 to 888), the parties of the three catch-ups are four and five positions. → fixed
- S2: 90 seconds, 600 seconds and 40 parties (1194 to 1201), 90 letters of a purpose, three kinds and six purposes (892 to 896), the days of a rhythm (860 to 863), `SQUEEZED_LEAST`. → fixed: named, the unit in the name
- N4 and N1: `folded` and `squeezed` are functions and locals of `by_rule` (613), `named` a function and a count (646), `with` (957). → fixed: `names`, `at_a_machine`, `in_the_archive`
- A comment on the wrong item: two doc comments on `categories` (920). → fixed
- E1: `with` (965) drops the error of the database, `pass` the answer of `keep` (991, 997, 1007), a reply that is no JSON reads as "keine" (825). → fixed: one line each says what is dropped. Kept as it is: K-does, named in #189.
- The direction of a party is counted in three ways (878, 1023), the key `categorize.other_asked_again.121` carries the number of an issue. → kept: K-does and K-stored, the first named in #189
- S3: `by_model` (1207) is called by a test alone, seven more functions are public for the tests. → fixed: `by_model` is compiled for tests and said to be their seam. Kept: the others, K-test.
- Comments: "(#43, FA-46)" 1, "(#100, #111)" 93, "(#147)" 523, 557, 721, 922, 1002, "(#116)" 547, 578, 696, 1017, 1045, 1134, 1138, 1141, "(#105)" 606, 677, 833, 1055, "(#111)" 626, 637, 695, 726, 773, 1015, 1081, 1084, "(#100)" 1014, "since #121" 1135, doc comments that repeat the name at 16, 573, 623, 761, 868, 1206, the what at 827. The lessons stand in `knowledge/decision-parties.md`. → fixed

### `categorize/tests.rs`

- 1 066 lines, a test file over 1 000. T1 at 49, 76, 238, 273, 313, 435, 443, 535, 578, 825, 923, 991, 1048, tests of `parties::payee_of` and `payees` stand here (158, 701, 743), helpers copied, `category_of_party` answers three positions. → kept: K-test. The file falls by the comments that go.
- Comments: "Invented .. (#105)" 275, "(#111)" 391, 703, "(#116)" 827, 873, the assertion messages "(#101)" 189, "(#147)" 1019, 1037 and "#147" alone 1057, the steps at 83, 121, 221, 353, 523. → fixed

### Counted after

With `node scripts/count-code.mjs` on the section, on 2026-12-06: 43 files, 15 423 lines (6 751 in tests), 947 comment lines (792 of them doc comments), 512 functions, 189 of them in tests. Before: 28 files, 14 516 lines, 909 comment lines, 428 functions.

Over a threshold are 18 functions and two files, each listed above as kept:

- By arguments, in code: `categorize::rule_of` (5), `depot::set_value` (5), `depot::always` (5), `hand::create_account` (6), `parties::choose_category` (5). K-reach and K-test.
- By arguments, in tests: `statement` of `account_months` (8), `accounts` (7) and `balances` (8), `document` of `days` (6), `paid` of `depot` (6), `booking` of `moves` (7). K-test.
- By lines, in tests: two tests of `depot` (109, 112), two of `statements` (104, 105), one each of `hand` (111), `moves` (101) and `parties` (105). K-test.
- By lines of a file: `categorize/tests.rs` (1 056), `moves/tests.rs` (1 071). K-test.

No function of the code is over 60 lines or deeper than 3, and no file of the code is over 600 lines.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them. The count command counts a few fewer (909 and 947), since it takes only a line that holds nothing but a comment. They rose from 917 to 954: those of the tests fell by 83, from 164 to 81, while those of the code rose by 120, from 753 to 873. That rise is to be looked at, as the owner asked of #174, and this is where it comes from. In the code the numbers of issues, the dates, the history and the legends of tuples went. But the lines of the code grew by 969, from 7 891 to 8 860: eleven functions over 60 lines and five files over 600 became 84 functions more in fifteen files more. Each new file but two has a head of one or two lines, since its name does not say what it holds. A step that a comment had marked inside a long function carries that sentence as the doc comment of its function, where it is a why. The bare numbers and texts that got a name carry a line where the name cannot say what the number holds back. And E1 asked for a line at every error that is dropped on purpose. These were not counted one by one. So the comment lines of the code went from 9.5 to 9.9 of every hundred lines. `days` and `parties` carry most of it, the two modules whose long functions were cut into the most steps.

| Module | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `statements` | 109 | 128 | 27 | 19 | 1 260 | 1 407 |
| `accounts` | 57 | 56 | 9 | 4 | 514 | 513 |
| `account_months` | 41 | 49 | 18 | 12 | 335 | 402 |
| `balances` | 22 | 24 | 4 | 2 | 191 | 204 |
| `moves` | 123 | 137 | 30 | 11 | 872 | 988 |
| `hand` | 37 | 36 | 4 | 0 | 388 | 429 |
| `depot` | 33 | 33 | 20 | 4 | 303 | 353 |
| `money` | 13 | 13 | 0 | 0 | 369 | 369 |
| `days` | 72 | 107 | 22 | 15 | 643 | 849 |
| `parties` | 154 | 188 | 20 | 14 | 1 795 | 1 999 |
| `categorize` | 92 | 102 | 10 | 0 | 1 221 | 1 347 |

**The sample.** `node scripts/count-code.mjs <the section> --sample 30 --seed 177` draws 30 of the 589 comments that stayed. Each was read: 12 say a why or a rule from outside, 10 a contract (what `None` means, an order, what a field holds), 4 are the head of a file, 4 the reckoning behind an expected value of a test. None repeats its name, none carries a number of an issue, a date or history. Before the draw every one-line doc comment of the code was read with its item, 249 of them, and nine that repeated a name went.

**The tests.** 131 `#[test]` before and 131 after, by module 16, 8, 8, 6, 16, 6, 5, 11, 11, 21 and 23, the same names in the same order. The test files changed in their comments, in nine assertion messages that lost the number of an issue or got words in its place, in two `#[allow]` that became `#[expect(.., reason = ..)]`, and in one name, `BANK_DAYS_APART`, now `MAX_BANK_DAYS_APART`. What the tests reached through `use super::*` and now stands in a file of its own, the parent hands on to them under `#[cfg(test)]`.

**The strings.** Every text between quotation marks of the eleven modules was compared before and after by a script, white space folded. No German text changed. They are the same but for the texts that now stand once (`moves::Pair::store`, `Mirrored::store_on`, `forget_the_answer`, `is_done`, `mark_done`, `fixed::pattern`), the patterns of layout A, put together from the same parts, and these queries, which give what they gave: the table check of `parties/categories.rs` asks once per table, the three queries of `statements/rebook.rs` also read the kind, `statements::forget` drops the bookings by their statement where it dropped them by their document (one statement per document, `statements.document_id` is unique), `hand_back_to_twins` asks the twin of each booking by itself, and `account_months::months` reads the name of an account in one query and its opening in another. No command and none of its types changed, so `src/bindings.ts` is as it was. `npm run bindings` was not run, it runs a test, and the check holds the file against the code.

**The second readers** (two subagents on Fable 5.2 with a fresh context, each with half of the modules, the old files, the new files and requirement 4, decided on the owner's behalf in place of one reader of a diff of 13 000 lines whose code had moved between files). They compared every old function with its new place and counted the tests and their assertions. Neither found a change in what the app does. Each named one place that differs on a damaged archive alone, and both were put back as they were: `account_months` reads the day and the source of an opening by themselves again, so an opening without an amount still begins an account kept without statements, and `refold` reads the owner's categories of a group of one party again, so a category that cannot be read still stops it.

**The names in the decisions.** `knowledge/decision-payments.md`, `decision-views.md` and `decision-parties.md` name functions that moved or were renamed. They name them where they stand now.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-06, as root in a container): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, no test of this section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says ("A decision that lives only in a comment"): `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read. Two decisions stood in a comment alone and were moved before the comment went:

- "Konto umbenennen …" changes the name only, and a statement read later does not write over it ("#48, decided by Fable 5.2 for the owner", `accounts.rs` 322). → `knowledge/decision-statements.md`, beside "Konto entfernen …"
- The bank wraps a purpose and may split a word, "Ihr Einka uf bei" ("seen by the owner on 2026-12-02", `parties.rs` 578). → `knowledge/decision-parties.md`, "A purpose the bank wrapped"

The others stand in a decision already: the owner's word on the newer statement of 2026-12-01 and the two of 2026-12-02 on the halves alone in `knowledge/decision-statements.md`, the owner's word on the list of categories of 2026-11-26 in `knowledge/decision-parties.md`, the lessons of #98 to #172 in the decisions of their topics. The comments lose their numbers and keep their why.

### Faults named, not fixed

Cut as #189 (`issues/189-faults-found-reading-accounts-and-parties.md`): a pass of the categories that cannot keep its answer, a reply of the model that is no answer, the direction of a party counted three ways, "Rückgängig" of a join that gives back a part, a failed query read as "not the owner's name", refusals of `hand` that say "Nicht gefunden.", "Für alle von …" without a party, and a name of a category taken twice.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type. Marked on the owner's behalf: the strings were compared by a script, the queries that are worded otherwise stand under "The strings", and `npm run bindings` was not run, since no command and no type of one changed and the check holds the file against the code.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Marked on the owner's behalf: every step passed but `cargo test`, whose one failure is a test of #175's section that cannot pass as root and passed by its name as another user ("The one run of the check" under "Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #178 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #178 in a fresh session on the model that issue names.
4. **Where the chain stops.** #178 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #178 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #178, #179, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
