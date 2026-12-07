# #178 The core of the evaluations, taxes and the chat is clean

**Goal:** Every file of the modules that reckon and answer over the archive keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src-tauri/src/`: `evaluations`, `recurring`, `salary`, `hints`, `taxes`, `chat`, `search`, `export`, each with its tests.

Counted on 2026-12-05: 8 302 lines, 510 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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

Read on 2026-12-07 at the commit `6c50b37`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Five subagents read the files whole, the session read every file of code itself and every comment of the tests, and opened the places the subagents named. What could not be seen at its place was dropped, among it the claim that `salary::Year::missing` is called by tests alone (the lookup "gehalt" of the chat reads it), that `hints::Kind::code` is unused (`commands/hints.rs` hands it to the window) and that `export::is_empty` does the opposite of what it should (its comment was worded the wrong way round, the function is right).

**Counted before** with `node scripts/count-code.mjs` on the section: 21 files, 8 451 lines (3 517 in tests), 505 comment lines (388 of them doc comments), 286 functions, 131 of them in tests. Over a threshold: 13 functions by lines, 13 by arguments, 4 by depth, 2 files.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped where the place did not show it. The four reasons to keep of #175 to #177 return and mean here what they meant there. They were decided on the owner's behalf.

- **K-test**: requirement 4 of this issue. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two here, a helper several tests copy (T2) is not moved, and a function the tests call with its arguments keeps them.
- **K-stored**: the text is the spelling the archive stores, the model is told or a query of another section reads (a direction, a state, a kind, a field of a document, the role of a message, the name of a lookup, the rhythm of "ist keine").
- **K-does**: settling it would change what the app does or prints (requirement 4). Where it is a fault, the issue cut for it is named.
- **K-reach**: requirement 6 lets this issue reach into another section only for a rename. A tuple, a flag or a list of arguments that the commands of #179 or a module of another section read would change how they are written, so it stays a finding for the issue that reads both sides.

A pair or a row that is named where it is made (`let (id, name) = row`) is no finding of N3 here. A tuple that travels through a signature or is read by `.0` is. The text of a query stays as it is: SQLite has no name for a part of a query, so a condition written in several queries is no finding of S1 unless it is put together in Rust. A parameter that carries the name of its own function (`year(conn, year)`, `period(conn, period)`) hides nothing but the function it stands in and is no finding of N4. A local that hides another function is.

### The whole section

- Comments, in every file: the number of an issue or of a requirement ("(#42, FA-45)", "(#134)", "Since #112"), "taken over from 1.0", history ("Before, only .. was caught", "gave a false difference", "landed on the last named group before"), a doc comment that repeats the name, a what above the line that says it, the legend of a tuple, and in tests the steps of a test and "invented". → fixed: each goes or is cut to the part that stays. The places per file stand below.
- Money as a bare `i64`: `evaluations::{Sum, GridRow, Week, Bridge, Figure, Past}`, `recurring::{Recurring, Change}`, `salary::Month`, `hints::Hint`, `taxes::{YearValues, Assignment, Entry, Section, Year}` and `taxes::parts` hold cents as `i64` where `knowledge/conventions.md` wants `Cents`. → kept: K-reach, the commands of #179 copy them into the types of the window field by field, as #177 found for its modules
- S1 nothing twice: a fixed pattern is built with `Regex::new(..).unwrap_or_else(|_| unreachable!(..))` in `chat.rs` (112) and `hints.rs` (40) beside `fixed::pattern`. → fixed
- S1: the months in German stand in `recurring::MONTHS` and again in `hints.rs` (89), the name of the month of a day is reckoned in both (166, 105). The payments of a year, `12 / rhythm.months()`, are written in `recurring.rs` (360) and `hints.rs` (158). → fixed: `recurring::month_name`, `Rhythm::payments_of_a_year`
- S1: the gross of a document, `chosen.get("gross").and_then(|seen| seen.value.parse::<i64>().ok())`, is written in `chat.rs` (352, 470), `taxes.rs` (578), `export.rs` (288) and for the fields of a payslip twice in `salary.rs` (102, 111), each time after `checks::chosen(&checks::values(..))` beside `checks::chosen_of`. → fixed in the section: each module asks `checks::chosen_of`, the chat reads the gross in `gross_of`, a payslip its cents in one closure. Kept: one reader of cents for the four modules, K-reach, it would stand in `checks`, which is of #176 and has such a reader for itself alone.
- S1: "half of a move" (`EXISTS (SELECT 1 FROM booking_pairs m WHERE ..)`) stands in seven queries of the section and in fourteen of other sections, the category that counts (`iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))`) in six, the name of a document (`coalesce(name, original_name)`) in three. → kept: the text of a query stays. Fixed where Rust puts the query together: the bookings that count of `evaluations.rs` and `evaluations/steps.rs` share `CATEGORY` and `THAT_COUNT`.
- S1: a day in German (`strftime("%d.%m.%Y")`) in `chat.rs` (476, 526), `hints.rs` (373), `search/quick.rs` (205) and `export.rs` (52). → kept: K-reach, as #177 left it for #185
- D2 a closed set is a type: the direction of a category (`"in"`, `"out"`), the state of a document (`"filed"`, `"waiting"`, `"held"`), the kind of a document in a query, the fields of a document (`"gross"`, `"netto"`, `"period"`, `"invoice_date"`), the role of a message (`"owner"`, `"archive"`), the action of a step of the model (`"lookup"`, `"answer"`), the kind of a source in a stored proof (`"document"`, `"booking"`) and the key of a tax category are text. → kept: K-stored. Fixed where Rust compares them in more than one place: `chat::Tool` for the ten lookups, `taxes::SPENDE` and `taxes::ERSTAUSBILDUNG`, `chat::OWNER` and `chat::ARCHIVE`, `salary`'s `PAID_OUT`, `NETTO` and `PERIOD`.
- N2 one word means one thing: `Found` is what a lookup of the chat returned and what the quick search found, `Hit` a booking of the chat and a document of the search, `Span` the months of the salary in a period beside `jiff::Span`, which `recurring.rs` and `hints.rs` use. `Year`, `Month`, `Group`, `Kind`, `Category` and `Entry` are types of several modules. → fixed: `chat::LookedUp`, `chat::BookingHit`, `salary::PeriodMonths`. Kept: the others, each is said with its module wherever two meet (`salary::Year`, `taxes::Year`), and the commands of #179 name them so.
- T2: `fn ready` stands in the tests of every module of the section, `account`, `book` and `booking` in several, each with its own copy. → kept: K-test
- E1: a day past the end of the calendar stays the day (`checked_add(..).unwrap_or(day)`), a stored day that is none is left out (`.parse().ok()`, `continue`), a count too large for its type is the largest (`unwrap_or(u32::MAX)`), a list that cannot be written as JSON is empty (`unwrap_or_else(|_| "[]".into())`), a stored list that cannot be read is empty (`unwrap_or_default()`). → fixed: one line says why at each, or the name of the function that does it
- V1: in every file of code the helpers stand above the public functions that call them, constants and types between the functions. → fixed: what is public and what calls stands first

### `chat.rs`

- M1: 1 138 lines of four things: the ten lookups (19 to 492), the amounts of an answer and their check (103 to 139), the talk with the model (494 to 905) and the chats that are kept (907 to 1135). → fixed: `chat/lookups.rs`, `chat/amounts.rs`, `chat/kept.rs`, the talk stays in `chat.rs`. The names other modules use stay reachable as `chat::..`.
- F1, F2 and depth: `lookup` (226) 265 lines and depth 4, ten lookups as ten arms, queries between calls to other modules. → fixed: one function per lookup
- F1, F3 and depth: `answer_watched` (702) 198 lines, depth 4, seven arguments: the prompt, a lookup, the step line, the three reminders and the check. `finish` (610) takes six. → fixed: `Talk` holds what a question gathered, a lookup and each reminder is a method, `finish` closes it. Kept: the seven arguments of `answer_watched`, the six of `answer_in` and the five of `answer`, K-reach and K-test, `commands/chat.rs`, `examples/measure.rs` and the tests call them so.
- F3: `add` (1054) takes six arguments, the role as text. → kept: K-reach, `commands/chat.rs` calls it with `"owner"`
- F5: `Found::money` (92) gives a text and notes the amount in `self`, the example of the decision. → fixed in its name: `LookedUp::noted` says that it notes the amount. It still answers in the same call, since a lookup must write the amount it notes and no other, and two calls could note one and write another.
- F4: `schema(answer_only)` and `ask_step(.., answer_only)` (494, 660). → fixed: `May`, with `LookUp` and `AnswerOnly`. The three reminders, each given once, are `once`.
- D2 and S1: the ten lookups are text in `TOOLS` (30), `lookup` (229), `tool_word` (586), the list of those without a year (742) and of those over bookings (786). → fixed: `Tool` with `code`, `takes`, `word`, `has_no_year` and `is_over_bookings`, in the order the model was told them. Kept: `Step.tool`, `Asked.tool` and `StepRun.tool` as text, K-stored and K-test, the model writes the first, the archive stores the others and `commands/breakdown.rs` reads `Asked`.
- S3: `TOOLS` and `tool_word` are public and used here alone. → fixed: they are `Tool`
- N3: `found: &[(BTreeSet<String>, Vec<Source>)]` (615, 726), the row of `booking_hits` of six positions (203), `TOOLS` as pairs. → fixed: named fields. Kept: `history: &[(String, String)]` and `Proof.sources: Vec<(String, i64)>`, K-reach and K-stored, and the pair `(i64, Payment)` of `invoices::payments`, named where it is read.
- N1: `(i, s, b)` (237, 250), `normal` (104), `name` for the call of a lookup (802), `wanted` for the words of a query and for what a step was asked (757), `system` for what the model is told (515). → fixed: `InAndOut`, `without_sign`, `call`, `asked_in_words`, `instructions`
- N4: locals hide `system` (711), `messages` (1108), the closure's `found` the argument (620), `let mut step = step` (734). → fixed
- S1: the income, spending and balance of a month and of a year (237, 250), a month from 1 to 12 (198, 232), "außerhalb des Bereichs" (748, 772), `finish(NO_SURE_NUMBERS ..)` three times (841, 858, 889), `unchecked(&text, &amounts)` twice (852, 857). → fixed
- S2: five categories (260), ten bookings (324), eight documents (338), 60 and 80 letters of a title (970, 1023), two letters of a word and three words (165). `HISTORY` says no unit. → fixed: named, `MAX_TURNS`. The comment of `MAX_LOOKUPS` went, its name says it.
- S3: `.get(step)` after `.position(..)` on the same list never misses (631). → fixed
- S3: `answer` and `answer_in` are called by tests and by `examples/measure.rs` alone. → kept: K-test and K-reach
- D1: a lookup without a tool is the lookup `""` (229), `Asked.made_at` is an empty text for "not made yet" (798), a party that is none an empty text (205), "nichts" a result that is none (774). → kept: K-does for the words the model and the window read, K-stored for `Asked`
- E1: a failed query of a lookup becomes `ModelError::BadAnswer` (754). → kept: K-does, named in #190
- Comments: "(#42, FA-45), taken over from 1.0" 1, "(#134) .. Before, only" 110, "(#134)" 185, 314, 549, 732, "(#151)" 196, 300, 619, "(#90)" 532, 544, 559, 575, 689, 701, 922, 937, 983, doc comments that repeat the name at 19, 21, 24, 29, 73, 141, 175, 225, 568, 577, 585, 915, 928, 1004, 1130, the what at 609, 676, 746, 851, 1116, a comment on the wrong item at 968 (`new_chat` takes no range). The decisions stand in `knowledge/decision-chat.md`. → fixed

### `chat/tests.rs`

- T1 at 101, 124, 221, 278, 324, 401, 443, locals hide `answer`, `ready`, `history` and `lookup`, `answer_one` and `answer_two` (132, 140). → kept: K-test
- Comments: the what at 7, 55, the steps of a test at 119, 367, 455, "(#134)" 445. → fixed

### `evaluations.rs` and `evaluations/period.rs`

- N3: `Key` (121) is three positions with a `bool` for the side. → fixed: named fields in the same order, so equal sums keep their order
- N1: `text` (220) gives the text of cents. → kept: K-reach, `commands/evaluations.rs` calls it, and a rename would only move the word
- S1: the bookings that count are a query here (41) and in `steps.rs` (42). → fixed, see "The whole section"
- S1: "the one without an id last, the larger first" is sorted in `sorted` (134) and twice in `steps.rs` (268, 380), each over another type. → kept: three lines each, a shared one would need a trait for three types
- S3: `Period::whole_year` (61) is called by tests alone. → kept: K-test
- E1: `unwrap_or(0)` in `months` (46), `before` (77) and `before_end` (94), `unwrap_or(self.first)` (82, 83), a booking whose day is none is left out (179). → fixed: one line each, the months of a period as a span are `months_as_span`
- F1: `period` (157) came to 62 lines once its key had named fields. → fixed: `Key::on`
- D2: `side_of(.., direction: Option<&str>)` (61). → kept: K-stored and K-test
- A year with nothing but an invoice paid outside is missing from `years` (214). → kept: K-does, named in #190
- Comments: "(#33, FA-37)" and "Since #112" 1, "(#166)" 19, "(#167)" 23, a comment on the wrong item 53, doc comments that repeat the name at 72, 95, 143, 156, 219, the what at 133, in `period.rs` "(#112, ..)" 1 and the doc comment at 40. → fixed

### `evaluations/steps.rs`

- F1 and F2: `of_period` (217) 184 lines: the grid, the groups, the months and weeks, the bridge and the figures, each begun by a comment. → fixed: `grid`, `groups`, `group_of`, `months_by_group`, `month_income`, `weeks`, `bridge`, `spending_by_category`. The bridge and the figures stand in `evaluations/steps/figures.rs`, since the file had 642 lines with the steps.
- F3 and N3: `figures` (449) takes five arguments, two of them pairs of days. → fixed: `Compared`
- N3: `Bridge.spending` is `Vec<(Option<i64>, Option<String>, i64)>`, `AccountDays` and `Days` are tuples, `weeks_of` answers pairs. → kept: K-reach and K-test, `commands/evaluations.rs` and the tests read them. Fixed: the pairs inside `of_period` (`by_category`, the spending of the bridge while it is summed).
- N1 and N4: `one` for a booking and for a year (231, 551), `index` (220), `let figures = figures(..)` (386), `week` an index and a week (325), `spending` a map and a list (368). → fixed
- S1: `of_year` (205) and `history` (552) build the twelve months by hand beside `Period::year`. → kept: K-does, `Period::year` answers `None` for a year the calendar does not hold where these stop the app, and `of_year` is called by tests alone (S3, K-test)
- S2: twelve months of a year (531, 554, 564). → fixed: `MONTHS_OF_A_YEAR`
- D1: a day outside the period is its first month (223), `total_on` is 0 before the first opening (198), what no row holds stands last in `Past.categories` (533). → kept: K-reach for the two the window reads, their doc comments say it. The first cannot happen, the query asks for the days of the period, and one line says so.
- E1: `checked_sub(..).unwrap_or(first)` (354), `"[]"` (426), `unwrap_or(0)` (564). → fixed: one line each
- `fixed` and `without_document` read the table `bookings` where the grid reads the pieces. → kept: K-does, named in #190
- Comments: "(#86, ..)" and "Since #112" 1, "(#84)" 18, "(#135)" 30, 288, 357, 557 with "its days landed on the last named group before" and "stood in it as a made-up difference", "(#63)" 162, 435, a comment on the wrong item 448, "(XL)" 524, doc comments that repeat the name at 21, 148, 166, the markers of the steps at 228, 352. → fixed

### `evaluations/tests.rs` and `evaluations/steps/tests.rs`

- `booking` (16) takes six arguments, one test of 105 lines (168), T1 at 51, 168 and in `steps/tests.rs` at 88, 149, 263, 283, 312. → kept: K-test
- Comments: "#166:" 165 and the name of the test again, the steps of a test at 269, 278 and in `steps/tests.rs` at 140, 228, 355, 373, 384, "(#135)" 468, a comment that says another thing than its item 12. What a booking of the test is there for and the reckoning stay (74 to 94, 182, 203, 210, 229, 236, `steps/tests.rs` 155, 221, 269, 298, 320 to 329, 416, 432). → fixed

### `recurring.rs`

- S2: the days of a rhythm and of a rhythm with one payment missed (49 to 60), the example of the decision, a fifth and a euro (190), three payments of a chain (243), twice its rhythm (345). → fixed: `MONTHLY_DAYS` to `YEARLY_DAYS_ONE_MISSED`, `NEAR_ONE_IN`, `NEAR_MIN_CENTS`, `MIN_PAYMENTS_OF_A_CHAIN`, `RHYTHMS_UNTIL_ENDED`
- F4: the next payment of a chain is looked for with `missed` as `false`, then `true` (219). → fixed: `nearest` takes the question it asks of the days, `Rhythm::fits` or `Rhythm::fits_one_missed`
- S3: `Recurring::varies` (152) is called by tests alone. → kept: K-test
- F1 and depth: `chains` (200) 61 lines and depth 4. → fixed: `Chaining` holds the payments and which are taken, each question is a method
- F1 and F2: `found` (304) 76 lines, a block without a head around the body of its loop (333). → fixed: named steps
- N3: `rejected` answers `Vec<(i64, bool, String, String)>` read as `(p, i, r, s)`, `by_party` holds `(String, Payments, Vec<i64>)` read by `.1` and `.2`, `Payments` is `Vec<(Date, i64)>` through four signatures and read by `.0` and `.1`, `chains` answers `(Rhythm, Vec<usize>)`. → fixed: `Rejected`, `Paid`, `Payment`, `Chain`. Kept: the key of `by_party`, a party and whether the money came in, named `Side` where it is made.
- F3: `reject` (382) takes six arguments. → kept: K-reach, `commands/recurring.rs` calls it
- N4: locals hide `rejected` (328), `chains` (203) and `found` (330). → fixed
- S3: `let Some(..) = run.last() else { continue }` (336) never misses, a chain has three payments. → fixed: the run is asked once
- D2: "ist keine" is stored by the word the window shows (`rhythm.name()`, 340, 392). → kept: K-stored, named in #190
- Comments: "(#34, FA-38)" and "(#33)" 1, "(#172)" 113, 195 with "and ended in the month of the bonus before", doc comments that repeat the name at 24, 64, 90. → fixed

### `recurring/tests.rs`

- T1 at 46, 71, 169, 238, 316, 365, locals hide `day`. → kept: K-test
- Comments: the what at 283, 332, the steps at 373. The reckoning stays (159, 403, 432, 458). → fixed

### `salary.rs` and `salary/tests.rs`

- F1 and F2: `months` (84) 67 lines: the payslips, the amounts, what was paid, the bookings and the months between. → fixed: named steps
- S1 and S2: `PAID_OUT` is a list of one read as `PAID_OUT[0]` (107, 110), `"netto"` and `"period"` bare. → fixed
- N1 and N2: `Month::missing` says yes or no, `Year::missing` counts. → fixed: `Month::is_missing`, renamed in `commands/salary.rs`, `days/awaited.rs` and `chat`
- N4: locals hide `totals` (161) and `years` (172). → fixed
- D1 and E1: `i16::try_from(month.year).unwrap_or(i16::MIN)` (197). → fixed: a year the calendar does not hold is in no period
- N3: `FIELDS` is pairs, the amounts are keyed by the text of a field. → kept: K-reach and K-stored
- The bookings of a month with two payslips are the oldest first per payslip only, a payslip without a month it can read counts nowhere. → kept: K-does, named in #190
- Comments: "(#35, FA-39)", "(#24)" 1, "(#85)" 26, 55, "(#137) .. gave a false difference" 39, "(#65)" 44, "(#112)" 187, doc comments that repeat the name at 152, 159, in the tests the what at 108, "(#65)" in an assertion message 127, "(#137)" 178. The rule of #137 stood in no decision of the salary, see "Decisions that stood in comments". → fixed

### `hints.rs` and `hints/tests.rs`

- N3: `spending` answers `Vec<(i64, i64, Option<String>)>` (230), the sums of `above` are pairs read by `.0` and `.1` (287), `cancellations` answers pairs. → fixed: `Spent`, `Summed`, `Cancellation`
- F1: `twice` (166) builds a hint inside a closure of 30 lines. → fixed: `twice_in`, and `cancels` asks the lines of a letter
- N1: `days_after` (386) answers bookings, `ABOVE_SHARE` is a divisor, `one` for a payment. → fixed: `paid_after`, `MIN_MORE_ONE_IN`, `MIN_MORE_CENTS`
- S2: ten letters of a day (345). → fixed
- E1 and D1: `shown_name` (216) reads a query that fails as "no name", `cancellations` drops a line that cannot be read (332), `unwrap_or(0)` (376). → kept: K-does for the first two, of the kind of #186 and named in #190. Fixed: one line at the third.
- S3: `Kind::code` (60). → dropped, `commands/hints.rs` hands it to the window
- The category of a payment is that of its largest id, a letter of any state and of any time of the party cancels. → kept: K-does, named in #190
- `hints/tests.rs`: `monthly` (39) takes six arguments, T1 at 193, 245, the documents of two tests set up by hand. → kept: K-test
- Comments: "(#39, FA-42)" 1, "(#136) .. Before, any word" 38, the example of the decision, "(#147)", "(#136)" 108, "(#151)" 215, 232, "(#136)" 323, 337, 356, "(#65)" 455, the doc comment at 31, in the tests "(#65)" 203, "(#136)" 252. The reckoning stays (127 to 132, 183). → fixed

### `taxes.rs`

- M1: 738 lines of four things: the categories (18 to 188), the values of a year (190 to 248), the assignments (250 to 398) and the profile with the year (400 to 735). → fixed: `taxes/categories.rs`, `taxes/values.rs`, `taxes/assignments.rs`, `taxes/profile.rs`. The names other modules use stay reachable as `taxes::..`.
- F1 and F2: `entries` (558) 85 lines, `year` (659) 77 lines. → fixed: named steps
- N3: `Stored` (548) of seven positions with its legend, the row of a booking of four (607). → fixed: named fields
- S1 and D2: the column of an assignment is chosen from `On` in `assignment_of` (318), `assign` (351) and `unassign` (389) and handed to `assigned` as text. → fixed: `On::column` and `On::id`
- S1: `counted` (264) reckons what `parts::reckoning(..).counted()` reckons, `entfernungspauschale` (460) and `homeoffice` (472) what `parts::commute` and `parts::homeoffice` write out, and the rounding of a percent stands three times (272, 702, `parts.rs` 67). → kept for the three pairs: K-test, a test holds each pair against the other. Fixed: `percent_of` is the one rounding.
- S2: 20 kilometres at the first rate (461, `parts.rs` 91), 366 days (448, 451), a share from 1 to 100 (348). → fixed: named
- N4: in `year` locals hide `profile`, `entfernungspauschale`, `homeoffice`, `entries` and `counted`, and the argument `profile` of the two lump sums hides the function. → fixed: the function is `profile_of`, no other module calls it
- E1: an assignment whose category is unknown, whose gross or day cannot be read is left out (565, 599, 618). → fixed: one line each
- The year paid is read from a booking that no longer counts too, a booking whose document cannot be counted counts nowhere. → kept: K-does, named in #190
- Comments: "(#41, FA-44), taken over from 1.0" 1, "checked on 2026-10-31 (1.0, ..)" 231 (stands in `knowledge/decision-taxes.md`), "(#128)" 316, 605, the legend 547, doc comments that repeat the name at 190, 250, 289, 400, 497, 513, 521, 658. → fixed

### `taxes/parts.rs` and `taxes/tests.rs`

- F1 and depth: `beside` (215) 94 lines and depth 4. → fixed: named steps
- N1 and N4: `a` and `b` for the earlier and the later year (242, 261), `now` for a year (216), the closure's `year` hides the argument (224). → fixed
- S1: `GROUPS` (206) lists the cases of `Group` again. → fixed: `Group::ALL`
- A year without values stands as 0 beside one with values (250). → kept: K-does, named in #190
- `taxes/tests.rs`: T1 at 62, 81, 120, 179, 240, 261, 324, 357, 410, 471, 536, 611. → kept: K-test
- Comments: "(#92)" 1, "(#128)" 228, doc comments that repeat the name at 10, 30, 168, in the tests "as checked by hand in 1.0" 205, "(#128)" 337 and in an assertion message 640, the steps at 74, 143, 462, 578, 597, 646. The reckoning stays (66, 205, 303, 366 to 376, 418 to 446, 531, 617). → fixed

### `search.rs` and `search/quick.rs`

- F1 and F2: `quick::search` (112) 103 lines, four searches. → fixed: one function per group
- V1: `pub mod quick;` stands below the functions of `search.rs` (139). → fixed. Kept: its tests stand in the file, K-test.
- S1: the amount as the owner types it is read in both files (68, 119), the parties that fit are a condition put together twice (159, 183), the list of fields in quotation marks twice (61, 72). → fixed: `typed_amount`, `fitting_parties`, `quoted`
- S1 and S2: `unwrap_or(20)` beside `PER_GROUP` (118), 2 000 lines (86). `MOST` and `PER_GROUP` say neither what nor a bound. → fixed: `MAX_DOCUMENTS`, `MAX_PER_GROUP`, `MAX_LINES`, renamed in `commands/documents.rs` and `examples/measure.rs`. Their comments went, the names say them.
- N3: the rows of `mend_lines` (106) and `fill` (89) are read by position. → fixed. The rows named where they are read are no finding.
- N1 and N4: `like` (78) answers a pattern, `day` is a text, a day and a text again (201), the closure `add` takes the list it adds to (46). → fixed: `like_pattern`, `stored_day` and `shown_day`, `Once`
- S3: `word.replace('"', "")` (32) finds nothing after the split. → kept: K-does is not at stake, but the line guards the query against a change of the split, and one line says so
- S1: the letters that fold stand in `fold` (14) and in `folded` (46), and the two differ. → kept: K-does, named in #190
- E1: `"[]"` (190). → fixed: one line
- Comments: "(#62)" 1, "(#158)" 81, 100, "(#155)" 99, history 127, the doc comment at 19, in the tests of the file the steps at 222 to 246 and 317, "invented in the shapes of #155" 252, "before migration 41" 325, in `quick.rs` "(#80)" 1, 45, 86, "(#141): .. did not find" 59, the doc comment at 10, the what at 154. Why the quick search folds in SQL stood in no decision, see "Decisions that stood in comments". → fixed

### `search/quick/tests.rs`

- `booking` (24) takes six arguments, T1 at 40. → kept: K-test
- Comments: none of a kind that goes. The use of the measurement (142) stays.

### `export.rs`

- F1: `tax_year` (165) 92 lines: the head, the entries of a section, the sums and the file. → fixed: named steps
- F3 and F4: `tax_year` takes five arguments, one of them the flag `into_non_empty`. → kept: K-reach and K-test, `commands/export.rs` and the tests call it so
- F3: `copy_original` (133) takes five arguments. → fixed: `Copies` holds where the originals come from and which names are taken
- N3: `BookingLine` (324) of eight positions with its legend. → fixed: named fields. The five of `documents` (276) are named where they are read.
- S1: the sender or the employer (116, 310), a row of a sum (225, 236), the heads of the three tables inside their functions. → fixed: `sender_in`, `sum_line`, `TAX_COLUMNS`, `DOCUMENT_COLUMNS`, `BOOKING_COLUMNS`
- N4: locals hide `day` (50) and `field` (287), `state` is the stored state and the word of the table (291). → fixed
- D1: `party_of_booking` (121) answers an empty text for a booking that is gone. → kept: K-does, the table shows an empty cell
- `unwrap_or(document_name(..)?)` (200) asks the name also where a sender stands, a second export into a full folder numbers every file anew. → kept: K-does, named in #190
- Comments: "(#69)" 1, 265, 335, "(#120, #141)" 303, doc comments that repeat the name at 17, 28, 31, 96, the legend 323. Which date a list writes stood in no decision, see "Decisions that stood in comments". → fixed

### `export/tests.rs`

- `invoice` (18) takes six arguments, one test of 110 lines (126), T1 at 126, 243, 277. → kept: K-test
- Comments: "invented" 17, the steps at 205, 224, 233. → fixed

### Counted after

With `node scripts/count-code.mjs` on the section, on 2026-12-07: 29 files, 9 117 lines (3 481 in tests), 525 comment lines (424 of them doc comments), 376 functions, 131 of them in tests. Before: 21 files, 8 451 lines, 505 comment lines, 286 functions.

Over a threshold are 12 functions and no file, each listed above as kept:

- By arguments, in code: `chat::answer` (5), `chat::answer_in` (6), `chat::answer_watched` (7), `chat::add` (6), `export::tax_year` (5), `recurring::reject` (6). K-reach and K-test.
- By arguments, in tests: `booking` of `evaluations` (6) and of `search/quick` (6), `invoice` of `export` (6), `monthly` of `hints` (6). K-test.
- By lines, in tests: one test of `evaluations` (105) and one of `export` (110). K-test.

No function of the code is over 60 lines or deeper than 3, and no file is over its threshold.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them, the tests inside `search.rs` counted as tests. The count command counts a few fewer (505 and 525), since it takes only a line that holds nothing but a comment. They rose from 517 to 536: those of the tests fell by 36, from 93 to 57, while those of the code rose by 55, from 424 to 479. That rise is to be looked at, as the owner asked of #174, and this is where it comes from. In the code the numbers of issues, the history, the legends of tuples and the doc comments that repeated a name went. But the lines of the code grew by 702, from 4 933 to 5 635: eleven functions over 60 lines and three files over 600 became 90 functions more in eight files more. Each new file has a head of one or two lines. The bare numbers that got a name carry a line where the name cannot say what the number holds back (the days of a rhythm, a fifth and a euro, a quarter and 100 €). E1 asked for a line at every error that is dropped on purpose, about 30 of them. And the ten lookups as a type carry a line at each of their five questions. So the comment lines of the code went from 8.6 to 8.5 of every hundred lines. The chat carries most of the rise, the module whose two longest functions, of 265 and 198 lines, were cut into the most steps.

| Module | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `chat` | 71 | 96 | 6 | 2 | 1 138 | 1 357 |
| `evaluations` | 107 | 117 | 32 | 22 | 913 | 1 009 |
| `recurring` | 48 | 52 | 7 | 4 | 398 | 483 |
| `salary` | 28 | 29 | 3 | 2 | 214 | 231 |
| `hints` | 37 | 39 | 6 | 5 | 462 | 476 |
| `taxes` | 79 | 84 | 22 | 15 | 1 047 | 1 188 |
| `search` | 29 | 34 | 11 | 4 | 364 | 465 |
| `export` | 25 | 28 | 6 | 3 | 397 | 426 |

**The sample.** `node scripts/count-code.mjs <the section> --sample 30 --seed 178` draws 30 of the 423 comments that stayed. Each was read: 13 say a why or a rule from outside, 9 a contract (what `None` or an empty list means, an order, what a field holds), 1 is the head of a file, 7 the reckoning behind an expected value of a test or what a booking of the test is there for. None repeats its name, none carries a number of an issue, a date or history. Before the draw every comment of the code that stands on one item was read with its item, 190 of them, and seven that repeated a name went.

**The tests.** 80 `#[test]` before and 80 after, by module 15, 11, 17, 7, 9, 13, 5 and 3, the same names in the same order, compared by a script. The test files changed in their comments, in two assertion messages that lost the number of an issue ("(#65)", "(#128)"), and in four names: `Month::is_missing`, `MAX_PER_GROUP`, `MAX_DOCUMENTS`, and nothing else, since the tests name no type that was renamed. What the tests reached through `use super::*` and now stands in a file of its own (`rusqlite::params`), the parent hands on to them under `#[cfg(test)]`.

**The strings.** Every text between quotation marks of the eight modules was compared before and after by a script, white space folded. No German text changed. They are the same but for the texts that now stand once (the months, the condition of the parties that fit, the bookings that count, `fixed::pattern`, the column of a tax assignment, which `unassign` now puts into one text where it wrote two), the placeholders of `format!` that carry another name, and "Hinweis: Antworte jetzt mit action answer und einem text.", whose end of line was a break in the source and is `\n` now, the same sign. The queries give what they gave. No command and none of its types changed, so `src/bindings.ts` is as it was. `npm run bindings` was not run, it runs a test, and the check holds the file against the code.

**The names in the decisions.** No decision names a function, a type or a constant that moved or was renamed, searched by each old name. `knowledge/decision-clean-code.md` names `chat.rs:92` `Found::money` as its example of F5 at the commit `eaa563c`, which stays the record of what was read then.

**The second readers** (two subagents on Fable 5.2 with a fresh context, each with half of the modules, the old files, the new files and requirement 4, decided on the owner's behalf in place of one reader of a diff of 9 000 lines whose code had moved between files, as #177 did). They compared every old function with its new place and counted the tests and their assertions. Neither found a change in what the app does. They named three places that differ on an input that cannot be, and each stays as it is: the bound of a group of the quick search would be none where 20 does not fit its type, a row of `booking_hits` reads its last column before its purpose, and `recurring::found` asks what the owner said is none before it reads the bookings, so of two queries that fail at once the other error is told. The step of a lookup is told to the window after its result is kept where it was told before, which the window cannot see.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-07, as root in a container): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, no test of this section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container. A fault of the session, told as it was: after the commit it called `node scripts/check.mjs --help` by mistake, which takes no `--help` and ran the whole check a second time, against the owner's word of one run of the tests per session. Its output was thrown away and nothing was changed on it.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says ("A decision that lives only in a comment"): `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read and held against the decision `CLAUDE.md` routes its topic to. Three stood in a comment alone and were moved before the comment went:

- The quick search folds in SQL, since a function of Rust per row took 40 ms for 50 000 bookings, a booking keeps its folded text, and the fold in SQL holds the letters of `fold` ("(#80)" and "(#141)", `search/quick.rs` 44, 59, 86), with "no guessing of ae for ä", which stood in an assertion message alone. → `knowledge/decision-search.md`, a new file with its row in `CLAUDE.md`, since no decision held the quick search
- A list that goes out writes the date the list shows: of an invoice, of a paper, of a statement's end, of a payslip's month ("(#120, #141)", `export.rs` 303). → `knowledge/decision-search.md`
- Two payslips of a month count each with its own payout, else its Netto ("(#137)", `salary.rs` 39). → `knowledge/decision-salary.md`, at the payout against the booking

The others stand in a decision already: the check of every way an amount is written, the month without a year, the chat held to a year and the bookings of every year in `knowledge/decision-chat.md`, the rest group, the bridge that counts what the balances count, the transfer for an invoice someone else paid and the six grays in `knowledge/decision-evaluations.md`, the salary with a bonus month and the window of a payment in `knowledge/decision-recurring.md`, the cancellation that needs a cancellation and the category by the key of the rules in `knowledge/decision-hints.md`, the payment that counts once, the cap of the Erstausbildung and the values checked on 2026-10-31 in `knowledge/decision-taxes.md`, the mended lines in `knowledge/decision-reading.md`. The comments lose their numbers and keep their why.

### Faults named, not fixed

Cut as #190 (`issues/190-faults-found-reading-evaluations-taxes-chat.md`), each seen in the code and none run against real data: an amount without its point checked as another, a failed query told as a bad answer of the model, an answer on taxes without its notice, the "Aufstellung" of a month without a year, a chat kept in two steps, a year with nothing but an invoice paid outside, figures that count otherwise than the figure beside them, "ist keine" stored by a word of the window, the window of a payment after two missed, the bookings of a month with two payslips, the category of a recurring payment, a letter that cancels, the year paid of a document, a year without values beside one with, letters the quick search folds one way, and an export that asks more than it needs.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type. Marked on the owner's behalf: the strings were compared by a script, what is worded otherwise stands under "The strings", and `npm run bindings` was not run, since no command and no type of one changed and the check holds the file against the code.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Marked on the owner's behalf: every step passed but `cargo test`, whose one failure is a test of #175's section that cannot pass as root and passed by its name as another user ("The one run of the check" under "Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #179 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #179 in a fresh session on the model that issue names.
4. **Where the chain stops.** #179 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #179 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #177, #179, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
