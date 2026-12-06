# #176 The core of checks, review and links is clean

**Goal:** Every file of the modules that check a document, ask the owner and link documents to bookings keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src-tauri/src/`: `checks`, `review`, `corrections`, `links`, `payments`, `paid_by`, `paid_outside`, `invoices`, `joined`, each with its tests.

Counted on 2026-12-05: 12 201 lines, 841 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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

Read on 2026-12-06 at the commit `1c68f4c`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Six subagents read the files whole, the session read every file of code itself and every comment of the tests, and opened the places the subagents named. What could not be seen at its place was dropped, among it the claim that `Payment::payer` and `Payment::outside` have no caller outside the tests (`commands/documents.rs` calls both).

**Counted before** with `node scripts/count-code.mjs` on the section: 18 files, 12 201 lines (5 797 in tests), 841 comment lines (495 of them doc comments), 316 functions, 93 tests (`#[test]`). Over a threshold: 23 functions by lines, 14 by arguments, 4 by depth, 6 files.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped where the place did not show it. The four reasons to keep of #175 return and mean here what they meant there. They were decided on the owner's behalf.

- **K-test**: requirement 4 of this issue. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two here, a helper several tests copy (T2) is not moved, and a function the tests call with its arguments keeps them.
- **K-stored**: the text is the spelling the archive stores or a query of another section reads (a state, a rule, a check, a reader, the key of a group).
- **K-does**: settling it would change what the app does or prints (requirement 4). Where it is a fault, the issue cut for it is named.
- **K-reach**: requirement 6 lets this issue reach into another section only for a rename. A tuple, a flag or a list of arguments that the commands of #179 or a module of another section read would change how they are written, so it stays a finding for the issue that reads both sides.

A pair that is named where it is made (`let (id, kind) = row`) is no finding of N3 here. A tuple that travels through a signature or is read by `.0` is.

**The place of a line of the log.** The three timing lines of the section (`check.duplicate`, `check.parties`, `check.links`) keep their names and their numbers. No line of `log::problem` stands in the section.

### The whole section

- Comments, in every file: the number of an issue or of a requirement ("(#167)", "(FA-29, #24)", "#170 Required 4"), a date and the owner's word, history ("Since #20", "Before, the first stored reading was taken", "before the receipt was read so"), a doc comment that repeats the name, a what above the line that says it, the legend of a tuple, and in tests the steps of a test and "invented". → fixed: each goes or is cut to the part that stays. The places per file stand below.
- S1 nothing twice: `DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL` is written eleven times beside `links::forget_question` (`links.rs` 777, 989, 1139, 1158, 1197, 1247, 1595, `payments.rs` 379, 419, `paid_by.rs` 395, `paid_outside.rs` 81). → fixed: all call `links::forget_question`
- S1: `INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at)` is written in `links::link`, twice in `payments.rs` (374, 408) and in `paid_by.rs` (381). → fixed: one `links::Link` that stores itself
- S1: `checks::chosen(&checks::values(conn, id)?)` with a closure that takes the value of a field is written in `links.rs` (355, 656, 736, 831, 1753, 1796, 1808), `payments.rs` (28), `paid_by.rs` (76), `paid_outside.rs` (54), `invoices.rs` (161, 164), `joined.rs` (321), `review.rs` (306, 394, 501), `corrections.rs` (45) and `checks.rs` (821, 849). → fixed: `checks::chosen_of`. Kept in the other sections, which call the two as before: K-reach.
- S1: `SELECT kind FROM documents WHERE id = ?1` stands in `checks::judge`, `links::amount_of`, `review::kind_of` and `corrections::kind_of` beside `documents::kind_of`. `SELECT coalesce(name, original_name) ..` stands three times in `review.rs` beside `name_of`. → fixed
- S1: a day cut from a stored moment (`text.get(..10)?.parse().ok()`) is `paid_by::day`, `paid_outside::day` and `invoices::date_of`, a day plus days is `links::plus`, `paid_by::plus` and written out in `invoices::payments`. → fixed: `invoices::date_of` and `links::plus` are the two. Kept: `taxes::day_of` of #178, K-reach. Kept: `links::day` and `payments::day_of`, which parse a stored day whole and not its first ten letters.
- D2 a closed set is a type: the state of a document (`"filed"`, `"waiting"`, `"open"`) as the answer of `review::answer` and of `corrections`, the family of a reader in `Seen.family` (`"owner"`, `"code"`, `"model"`, `"image"`, `"e-invoice"`), the id of a check, the id of a rule, the key of a group (`"check:agree gross"`) and the name of a field (`"gross"`, `"invoice_date"`) are text. → kept: K-stored for the texts the archive stores, K-reach for `Seen.family`, which `naming`, `dates` and the commands compare as text, and for the state, which the commands hand to the window.
- T2: `fn ready`, `fn document`, `fn value`, `fn lines` and `fn account` stand in the tests of every module of the section, each with its own copy. → kept: K-test
- E1: a day past the end of the calendar stays the day (`checked_add(..).unwrap_or(day)`), candidates that cannot be read are none (`serde_json::from_str(..).unwrap_or_default()`), a count too large for its type is the largest (`unwrap_or(u32::MAX)`). → fixed: one line says why at each

### `checks.rs`

- M1: 1 363 lines. Beside the values, the verdict and its storing it holds the proofs of a gross (300 to 426, 515 to 592), the sums of an invoice and of a payslip (428 to 783), the double and the part of a whole (785 to 867) and the catching up of an older archive (709 to 755, 1253 to 1327). → fixed: `checks/decisive.rs`, `checks/gross.rs`, `checks/sums.rs`, `checks/doubles.rs`, `checks/again.rs`. The names stay reachable as `checks::..`.
- F1, F2 and depth: `judge` (883) 266 lines and depth 5, its steps marked by comments, a query between calls. → fixed: `Judged` holds a document while its checks run, each kind of document and each check is a step of it, and `Verdict::store_decision` writes the decision
- S1: "pass the failed checks of a field and say why" is written seven times in `judge` (984, 994, 1004, 1028, 1056, 1079, 1101). → fixed: `Judged::second`, six of the seven. The seventh replaces the sentence instead of adding to it and stays written out.
- S1: `kind != Kind::Payslip` is asked five times inside an arm that matches the kind again. → fixed with the steps
- F1: `decisive_checks` (168) 84 lines, three checks in one. → fixed: `present`, `source`, `agreement`
- S1: the closures `code` and `amount` stand in `code_proves_gross` (520) and in `code_sum_adds_up` (570). → fixed
- S1: "the text names the gross and prints this amount" stands in `gross_stands_twice` (352) and `gross_at_a_total` (413). → fixed
- S1: the sentence of an undone filing stands in `judge` (906) and in `undo` (1246), `since` and `log::timing` three times. → fixed: the sentence has a name. Kept: the three timings, each names its own step.
- S2: the German rates `19, 7` (558), the cent a tax may be off (562, 635), half a point between two lines (316, 351), the euro below which figures set apart are not told (421). → fixed: `GERMAN_RATES`, `MAX_CENTS_OFF_THE_RATE`, `SAME_LINE_POINTS`, `MIN_CENTS_SET_APART`. Kept: the `0.5` in the query of `gross_by_strong_label`, the text of the query stays.
- N3: `gross_stands_twice` reads `(String, Option<i64>, Option<f64>)` and packs the lines into `(i64, f64, String)`. → fixed
- N3: `Shown.outcomes` is `Vec<(String, Option<String>, bool, Option<String>)>`. → kept: K-reach, `commands/documents.rs` reads it
- N3: `sum_parts` answers `(Option<Cents>, Option<Cents>, Option<u32>)`. → fixed: `SumParts`
- N2: `label` gives the German name of a field, where `Kind::label` and three more give the name of a kind. `review::field_label` is a second list of the same names with fewer of them. → fixed: `checks::field_label`, `commands/document_view/sender.rs` follows. Kept: the list of `review`, K-does, it answers "Wert" where this one answers "Steuersatz" or "Datum", named in #188.
- N4: the local `family` hides the function (131), `values` and `chosen` hide theirs in `judge`, `by_code` is a closure, a map and a yes or no in four functions. → fixed
- A comment on the wrong item: the doc comment of `invoice_sum` stands on `STRONG_GROSS` (296), "The deductions of a payslip .." mixes the list and a rule (654). → fixed
- V1: `accepted` stands between the constants, `Verdict` and `Shown` below their users. → fixed with the split
- D1: `requeue_unchecked` (1316) writes an empty path into the job of a document whose file is not known. → kept: K-does, named in #188
- F5: `duplicate_of` answers and writes a timing line. → kept: the line is what the app does, the doc comment says it
- `decisive` (163) only hands on `readers::image::decisive`. → kept: it is the name under which `checks` and `review` ask, the intake asks the reader itself
- `whole_of` is public for `links::tests` alone. → kept: K-test
- Comments: "(FA-21, #16)" 1, "the owner's choice of 2026-11-25. Since #20 .." 16 (stands in `knowledge/decision-checks.md`), "(#17)" 20, "#16" 34, "(#169)" 43, 254, 1127, "(#31 ..)" 298, 1279, "(#113)" 299, 310, 610, 615, 979, "(#153)" 329, 494, 516, 1077, "(#155)" 345, 410, 470, 500, 556, 567, 616, "(#170)" 359, 377, 407, 434, 458, 961, 1014, 1091, 1123, "(#152)" 468, 481, "(#85)" 655, 688, 1046, "(#109)" 567, 671, 687, 709, 1049, 1077, "(#168)" 830, 842, 857, 1117, "#20" 918, 1254, "(#99)" 1133, "(#17)" 1151, "(#25)" 1214, "(#24)" 1218, "(#144)" 1239, "(#16)" 1301, "(#146)" 1320, doc comments that repeat the name at 14, 26, 50, 147, 162, 757, 806, 869, 1329, the what at 210 and 1171. The owner's word of #85 and the lessons of #109, #113, #152, #153, #155 and #170 stand in `knowledge/decision-checks.md` and `decision-reading.md`. → fixed

### `checks/tests.rs`

- 1 020 lines, a test file over 1 000. → fixed by the comments that go: 992 lines
- `value` (30) takes seven arguments, the seventh a flag. T1 at 138, 215, 329, 386, 493, 537, 587, 805, 898, 960. `use crate::money::Cents` twice inside a test. → kept: K-test
- Comments: "As the rule before #31 judged it" 416, "#113" 539, "Invented, in the shape of a PayPal mail of 2026-12-02 (#152)" 588, "(#152)" 629, "Invented, in the shape of .. #153" 658, "#155" 727, 740, 761, "#170 Required 4, invented" 806, 899, 961, the steps of a test at 558, 613, 651, 830, 839, 852, 882, 926, 931, 939, 1005, 1017, doc comments that repeat the name at 13, 46, 570. "gives it its date" at 782 is wrong, the helper sets none. → fixed

### `review.rs` and `review/tests.rs`

- M1: 909 lines of three things: the groups (13 to 149), the question of each kind (151 to 618) and taking an answer (620 to 906). → fixed: `review/questions.rs` and `review/answers.rs`
- F1 and depth: `answer` (701) 173 lines, five kinds of question answered one after the other. `question` (295) 87 lines, `link_question` (385) 64. → fixed: one function per kind of question, named steps
- S1: the sender of a question (" von „..“") three times, a day in German three times, "{day} · {amount} · {text}" three times, a `Reading` without a place four times, the end of a `Question` five times, `key.split(' ').next()` four times, `u32::try_from(..).unwrap_or(u32::MAX)` four times, "filed" or "waiting" of a verdict in `answer` and in `corrections::decide`. → fixed
- A comment on the wrong item: "The pages of a document, at least one." stands on `is_mail` (248). → fixed
- V1: `HOLD`, `LINK`, `PAIR`, `DATE` and `PAID_BY` stand between the functions, `kind_of` and `name_of` below their users. → fixed
- S1: `'hold'` is written in the query of `waiting` beside `HOLD`. → kept: the text of the query stays, `checks`, `payments`, `dates` and `readers/run.rs` write it too (K-reach)
- F3: `store_owner` (666) takes seven arguments, `answer` five. → kept: K-reach, `dates.rs` calls the first and the command the second, and K-test for the second
- N3: `Reading.size` is `(f64, f64)`, `groups` answers `Vec<(String, u32)>`, `typed` `(String, String)`. → kept: K-reach, the commands and `dates.rs` read them
- `field_label` and `HOLD` are public and used in `review` alone. → fixed: private. The list of `field_label` beside `checks::field_label`: see `checks.rs`.
- E1: the refusal of `paid_by::mark` is answered as `Refused::Mismatch` (759), so the owner reads "Diese Antwort passt nicht zu der Frage." where `mark` said why. → kept: K-does, named in #188
- "Nein" to the question of a value changes nothing and decides again (845). → kept: it is what the app does, one line says why
- The sender of the question of a date leaves the employer out (502). → kept: only an invoice, a receipt, a contract and a delivery note are asked for a date
- `review/tests.rs`: `value` (28) takes six arguments, T1 at 62, 168, 230, 300, 384, 492, 566, 639, the assertion message "(#144)" 442. → kept: K-test. Fixed: the message loses its number.
- Comments: "(FA-22, #17)" 1, "(#144); before, it waited in none .. (#169)" 13, "(#24)" 102, 384, "(#163)" 105, 433, 461, "(#163, #169)" 108, 497, "(#166)" 111, 543, "(#57)" 161, 175, "(#152)" 177, "(#169)" 296, 492, 792, "(#167)" 420, "(#168)" 425, doc comments that repeat the name at 36, 74, 91, 151, 164, 620, the what at 229, 748, 763, 789, 797, 833, 838, in the tests "(#152)" 130, "(#144)" 470, "#163" 494, 568, "#167" 641, "#168" 673 and the steps at 105, 324, 544. → fixed

### `corrections.rs` and `corrections/tests.rs`

- S1: `correct` (60) and `undo` (95) end with the same three steps. `kind_of` is the third copy. → fixed
- N2: `decide` here answers the state as text, `checks::decide` a verdict. → fixed: `state_after_checks`
- F2: a query on the bookings of a statement between calls in `change_kind` (140). → fixed
- F3: `correct` takes five arguments. N3: `fields` answers `Vec<(&'static str, Form)>`. → kept: K-reach and K-test
- `corrections/tests.rs`: `value` takes six arguments, T1 at 82, 125, 168, 255, the assertion message "(#137)" 290. → kept: K-test. Fixed: the message loses its number.
- Comments: "(#61)" and "(FA-15)" 1, "(#137)" 33, 81, 162, "(#166)" and "(#167)" 172, the what at 58, 94, 194, in the tests "invented" 36 and the steps at 115, 247, 250, 292. → fixed

### `links.rs`

- M1: 1 876 lines. Beside the rules it holds what a document and a booking bring to them (128 to 541, 596 to 673, 790 to 894), letting go of what an older reading linked (675 to 788) and the question with the owner's answer (1626 to 1873). → fixed: `links/open.rs`, `links/bookings.rs`, `links/release.rs`, `links/questions.rs`, `links/run.rs` and the passes in `links/by_number.rs`, `links/by_amount.rs` with `links/off_amount.rs` and `links/in_parts.rs`, and `links/decided.rs`. The names other modules use stay reachable as `links::..`.
- F1, F2 and depth: `find` (914) 618 lines and depth 5, five passes marked "1.", "2.", "2b.", "2c." and "3." in comments, ten statements of SQL between them. → fixed: `links::Run` holds what a run knows, each pass is a file of named steps
- S1: "link, note the document, forget its question, take the booking away, count" is written seven times in `find`, the question that is stored twice (1277, 1417), the numbers of a document twice (947, 1498), "the first five ids" three times, "a word of the sender stands in the purpose" three times (250, 1026, 1081), "the party of the booking is the document's" five times, the fixed order twice. → fixed
- F1 and depth: `open_documents` (341) 103 lines and depth 4, a payslip and an invoice built in one loop. `parts_of` (257) depth 4. `release_named` (697) 61 lines. `answer` (1627) 71 lines. → fixed
- F3: `link` (896) takes seven arguments, `named_by` (238) five. → fixed: `Link`, and `named_by` is the method of `Document` and of the payee of a link alone
- N3: `BookingRow` of seven positions, `SettlementRow` of six, two local `Row`, the candidates of `parts_of` as `(i64, Date, i64)` read by `.0`, `.1` and `.2`, `points` as `Vec<(i64, Vec<i64>)>`, the answer of `final_charge` as `(i64, i64, i64)`, `found` of the last pass as `(&Paid, i64, i64, Date)`. → fixed: named fields
- N3: `Candidate` is `(i64, String, i64, Option<String>)`, read as `first.2` and `first.3` (1740, 1793). → kept as a type: K-test, the tests of `links` and of `review` take it apart by position. Fixed where it is read: by name.
- N3: `find` answers `(usize, usize)`. → kept: K-reach and K-test
- N4 and N2: `sure` and `candidates` are bound twice in one loop with two meanings beside `struct Sure`, `paid` is the documents a booking paid and the invoices with a booking, `by_receipts` is bound twice, `paypal` is a field, a method and two locals, `nearer` and `nearest`, `settled` and `settlement`, `link` is a function, a row and an argument, `payee` a closure and a field, two `Row`. → fixed
- N1: `takes`, `asks`, `near_fits`, `paid_by`, `day`, `plus`, `Sure`. → fixed: `Booking::can_have_paid`, `Booking::is_asked_about_for`, `Booking::is_worth_a_look_for`, `making_the_amount`, `Decided`. Kept: `day` and `plus`, which read well where they are called (`plus(issued, -DAYS_BEFORE)`).
- S3: `undated` (1825) has no caller, `dates::undated` is the one in use. → fixed: gone
- S2: `100` and `10_000` in `near` (145), "paypal" (492), "Ihr Einkauf bei" in a query (712). → fixed: `PERCENT`, `HUNDREDTHS_OF_A_PERCENT`, `PAYPAL`. Kept: the text of the query.
- A comment that is wrong: "when the next is a week further" (1084), `NEAREST_GAP` is 20 days. → fixed
- D1: an empty text is "no sender" in `Document.sender` and `Receipt.payee` (359, 488, 667, 742). → kept: K-does, the names are compared as text and an `Option` would have to mean the same at ten places. It is said once at the field.
- D1 and E1: candidates that cannot be read are an empty list (770, 1716). → fixed: the why beside each
- The day an invoice counts as old from is the day of UTC (938), where `knowledge/conventions.md`, "The owner's day", wants the owner's. → kept: K-does, named in #188
- V1: `find` stands below its helpers and above `partners`, the types between the functions. → fixed with the split
- `parameters::FEE_SHARE` and `FEE_FIXED` say their unit in a comment, `MIN_WORD` stands a second time in `paid_by::parameters`. → fixed: `FEE_HUNDREDTHS_OF_A_PERCENT`, `FEE_FIXED_CENTS`, one `MIN_WORD`
- Comments: "(FA-29, #24)" 1, "(#156)" 28, 31, 33, 66, 85, 340, 1000, 1084, 1099, 1138, 1143, "(#167)" 35, 38, 97, 100, 108, 128, 166, 168, 170, 256, 400, 416, 500, 515, 637, 676, 857, 915, 935, 1014, 1168, 1286, 1300, 1610, 1679, 1745, 1768, 1780, 1795, "(#170)" 41, 44, 46, 112, 114, 174, 187, 202, 215, 525, 532, 543, 559, 920, 1005, 1255, 1265, 1314, 1366, 1398, 1413, 1434, 1470, "(#163)" 87, 91, 138, 288, 445, 891, 929, 965, 1028, 1255, 1312, 1604, 1733, 1819, 1822, "(#168)" 103, 106, 172, 181, 208, 237, 474, 479, 695, 762, 790, 917, 926, 937, 1040, 1100, 1215, 1334, 1537, 1773, 1795, "(#32)" 158, 164, "(#105)" 495, 596, "#111" 500, "(#137)" 1634, "(#151)" 1648, "(#166)" 1861, the markers of the passes at 941, 998, 1434, 1470, 1537, the legends of tuples at 450, 603, 698, 804, 1555, doc comments that repeat the name at 51, 151, 802, 1704, 1841, the what at 915, 917, 1019, 1138, 1143, 1171, 1203, 1271, 1600, 1604. Every rule and its numbers stand in `knowledge/decision-payments.md`. → fixed

### `links/tests.rs`

- 1 975 lines, a test file over 1 000. `the_one_booking_near_the_amount_..` (478) 147 lines, `the_nearer_of_two_invoices_..` (1230) 126. T1 at 127, 190, 226, 277, 411, 478, 701, 771, 957, 1003, 1079, 1127, 1230, 1567, 1716, 1897. T2 and S1: `links_of` and `parts_linked` are one query, the id of a link is read four times, helpers stand between the tests. N4: `ready`, `document`, `party` and `booking` are hidden by locals. → kept: K-test
- Comments: "(#151)" 177, "Invented, in the shape of #156" 278, 447, "#163 and #170, invented" 479, "#170" 523, 1101, "#163, invented" 639, "#163 .. Since #168" 702, "#167 Required n, invented" 772, 866, 958, 1004, 1080, 1128, 1186, "(#168)" 1047, "#168 Required n, invented" 1232, 1366, 1412, 1491, 1568, 1642, "#170 Required n, invented" 1717, 1775, 1898, "#170, invented" 1869, history at 821, 1530, 1820, the steps of a test at 544, 575, 616, 675, 731, 940, 973, 986, 1023, 1063, 1071, 1165, 1202, 1265, 1294, 1330, 1450, 1527, 1553, 1626, 1672, 1707, 1762, 1798, 1844, 1882, 1927, 1933, 1936, 1939, 1964, doc comments that repeat the name at 18, 1213. The reckoning behind an expected value stays (230, 813, 1069, 1092, 1252, 1387, 1588). → fixed

### `payments.rs` and `payments/tests.rs`

- M1: 708 lines. Beside the pairs and their bookings it holds the question of a receipt of another gross with its answer (427 to 606) and how two documents name one seller (47 to 143). → fixed: `payments/questions.rs`, `payments/sellers.rs`
- F1 and F2: `pair` (147) 77 lines, `pair_by_order` (272) 62, `pair_questions` (444) 126 with two queries and three loops. → fixed: named steps
- F3: `same_seller` (108) takes five arguments. → fixed: the receipt and the invoice each with its name
- S1: the gross of a document as cents five times, the days of a receipt and its invoice three times, `INSERT INTO receipts_of` four times, `'reimbursement'` in two queries beside `paid_by::RULE_LINK`. → fixed: `cents_of`, `days_apart`, `Pair::store`. The two queries take `paid_by::RULE_LINK` as a parameter where they spelled its text, every other query is what it was.
- S1: `'PayPal'` in three queries, the two lines `NOT EXISTS (.. receipts_of ..)` in four. → kept: SQLite has no name for a part of a query, and the text of the queries stays
- N3: the fitting invoices of a receipt are `(i64, i32, i64, String)`, sorted by their positions and explained by a comment (470), the pairs of `share_bookings` `(i64, i64, bool, i64, i64)` (343). → fixed: named fields, the first in the order it is sorted by
- N3: `pair_of` and `pairs` answer `(i64, bool)`. F4: `answer_pair(.., belongs: bool)`. → kept: K-reach and K-test
- S3: `pair_of` (610) is called by tests only. → fixed: compiled for tests and said to be their seam
- N1 and N4: `value`, `day` (hidden by a local at 555), `CONTAINED_LEAST`, `TEXT_NUMBER_LEAST`, `DAYS` as `i64` beside `CLOSE_DAYS` as `i32`, cast three times. → fixed: `value_of`, `day_of`, `MIN_CONTAINED_NAME`, `MIN_NUMBER_IN_TEXT`. Kept: the two types of the days, `DAYS` is bound into a query as it is and `links` reads it.
- F5: `pair` also shares the bookings, `answer_pair` runs the rules. → kept: their doc comments say it, a contract
- E1: `documents::delete(..).is_ok()` (667) drops why a twin could not go. → fixed: the why beside it
- V1: the constants stand in two places, the helpers above `pair`. → fixed
- `payments/tests.rs`: `paypal` (37) takes six arguments, `a_receipt_of_another_gross_..` (340) has 106 lines, T1 at 54, 141, 263, `let _ = second` 331, the assertion message "(#150)" 297. → kept: K-test. Fixed: the message loses its number.
- Comments: "(#32, FA-36)" 1, "(#156)" 17, 229, "(#163)" 19, 339, 427, 437, 577, "(#150) .. Before, the first stored reading was taken" 24, "(#150)" 47, 172, 338, 658, "(#168)" 63, 65, 68, 71, 91, 105, 169, 268, 442, 505, "(#151)" 378, "(#167)" 388, "(#170)" 464, "(#60)" 621, "(#32)" 686, the legends of tuples at 342 and 470, doc comments that repeat the name at 38, 76, 84, in the tests "#163, invented" 341, "#170 Required 3, invented" 454 and the steps at 77, 307, 364, 395, 426. → fixed

### `paid_by.rs` and `paid_by/tests.rs`

- F1 and F3: `mark` (332) 68 lines and five arguments, `questions` (496) 71 lines with two queries between calls. → fixed: `Decision` with `parts_of`, and `paid_by/questions.rs` with named steps. Kept: the five arguments, K-reach and K-test.
- N2: `Payer` is a person, `payers` answers `Paid`, `persons` answers `Payer`, the function `invoice` answers an `Invoice` and is hidden by a local three times. `plain` is a text and a yes or no. → fixed inside: `invoice_of`, the local names. Kept: `Payer`, `Paid`, `persons` and `payers`, K-reach, the commands and the tests of the evaluations name them.
- N2: `Asked` here and in `payments` are two questions. → kept: K-reach, each is read under its module (`paid_by::Asked`, `payments::Asked`)
- N3: `PaidRow` of six positions with its legend, the rows of `persons` of four, the parts of `mark` as `(i64, i64)`. → fixed
- S2: two to four words of a name (115), two letters of a word (117), the gross and its half, third and quarter (234). → fixed: `WORDS_OF_A_PERSONS_NAME`, `MIN_LETTERS_OF_A_NAME_WORD`, `parameters::MAX_SHARERS`. N1: `suggest` and `a_share` → fixed: `tick_the_likely`, `is_a_share`
- S1: `day`, `plus`, `MIN_WORD`, the `NOT EXISTS (.. booking_pairs ..)` three times. → fixed but the last, which is part of three queries whose text stays
- F5: `transfers` answers the list and ticks it. → kept: its doc comment says it, a contract
- V1: the helpers stand above `persons` and `offer`. → fixed
- `paid_by/tests.rs`: `invoice` (57) and `transfer` (96) take six arguments, `an_invoice_long_overdue_..` (494) has 106 lines, T1 at 128, 325, 381, 615. → kept: K-test
- Comments: "(FA-97, #166)" 1, "(#167)" 270, "(#140)" 465, "(#166, Required 5)" 492, the legend at 434, doc comments that repeat the name at 13, 20, 34, 126, 182, 250, 421, 437, the what at 394, in the tests "invented" 56 and the steps at 195, 303, 361, 399, 430, 434, 547, 556, 569, 581, 609. → fixed

### `paid_outside.rs` and `paid_outside/tests.rs`

- S1: `day` (16), the query of "nothing paid it yet" beside `paid_by::unpaid`. → fixed: `invoices::date_of`. Kept: the query, which also asks for the kind and the state in one statement, and its text stays.
- `paid_outside/tests.rs`: `an_invoice_paid_from_an_account_without_statements_..` (70) has 108 lines and proves six things. → kept: K-test
- Comments: "(#167)" 1, doc comments that repeat the name at 13, 99, 110, the what at 80, in the tests "#167 Required 7, invented" 71 and the steps at 140, 155, 172. → fixed

### `invoices.rs` and `invoices/tests.rs`

- F1 and F2: `payments` (91) 101 lines, six queries and a loop of seven answers. → fixed: `Known` holds what is read once, `payment_of` answers for one invoice
- S1: `word` and `code` match the same cases, the fields of `PaidBy` are copied one by one from `paid_by::Paid`. → kept: `word` is German for the owner and `code` the spelling of the window, two lists by purpose. `PaidBy` keeps its fields, K-reach, `chat.rs` and the commands read them.
- `invoices/tests.rs`: the one test of 116 lines proves five things, the local `overdue` hides the function (148). → kept: K-test
- Comments: "(#63)" 1, "(#166)" 17, 72, 127, "(#167)" 25, 27, 80, 120, 141, 146, "(#170)" 171, doc comments that repeat the name at 38, 49, 90, 200, in the tests "#170" 36 and the steps at 137, 149, 172. → fixed

### `joined.rs` and `joined/tests.rs`

- F3 and F4: `join` (165) takes five arguments, the fifth a flag that `add` (147) takes too. → fixed: a `Join` is handed over whole, and `Path` says whether the walk goes on
- F1: `card` (301) 66 lines, the card of a document at another level than the others. → fixed: `document_card`
- N3: the rows of `document` and `booking` are named where they are made. → no finding
- D2 and S1: `why` (76) spells the rules as text beside `links::RULE_*` and `moves::RULE_*`. → kept: K-stored, it reads the rule as the archive stored it, without its version
- F5 and D1: `add` answers whether the thing is in the picture and changes the walk, and "full" and "not there" are one answer. → kept: both end a path the same way, the doc comment says it
- `MOST` is public and used here alone, `Thing::Tax` is a tax assignment as its comment says. → fixed: `MAX_THINGS`, private, and `Thing::TaxAssignment`. The key the window gets stays `tax:..`.
- `joined/tests.rs`: the first test has 111 lines, T1 at 42 and 159. → kept: K-test
- Comments: "(#73)" 1, doc comments that repeat the name at 22, 40, 52, 59, 75, in the tests "#170" 198 and the steps at 80, 142, 152. → fixed

### Counted after

With `node scripts/count-code.mjs` on the section, on 2026-12-06: 38 files, 12 951 lines (5 649 in tests), 699 comment lines (609 of them doc comments), 443 functions, 93 tests (`#[test]`). Before: 18 files, 12 201 lines, 841 comment lines, 316 functions, 93 tests.

Over a threshold are 17 functions and one file, each listed above as kept:

- By arguments, in code: `corrections::correct` (5), `paid_by::mark` (5), `review::answer` (5), `review::store_owner` (7). K-reach and K-test.
- By arguments, in tests: `value` of `checks` (7), `corrections` (6) and `review` (6), `invoice` and `transfer` of `paid_by` (6), `paypal` of `payments` (6). K-test.
- By lines, in tests: two tests of `links` (147, 126), one each of `invoices` (116), `joined` (111), `paid_outside` (108), `paid_by` (106) and `payments` (106). K-test.
- By lines of a file: `links/tests.rs` (1 907). K-test.

No function of the code is over 60 lines or deeper than 3, and no file of the code is over 600 lines.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them. They fell from 841 to 699: by 158 in the tests, from 181 to 23, while those of the code rose by 16, from 660 to 676. In the code the numbers of issues, the history, the markers of the passes and the legends of tuples went. But its lines grew by 898, from 6 404 to 7 302: the 618 lines of `find` and the 266 of `judge` became 127 functions more, and a step that a comment had marked inside them now carries that sentence as the doc comment of its function, where it is a why. Eleven bare numbers got a name, six of them with a line that says what the number holds back. So the comment lines of the code fell from 10.3 to 9.3 of every hundred lines.

| Module | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `checks` | 127 | 124 | 31 | 3 | 1 363 | 1 499 |
| `review` | 56 | 60 | 12 | 1 | 909 | 954 |
| `corrections` | 23 | 23 | 6 | 1 | 226 | 228 |
| `links` | 250 | 265 | 81 | 8 | 1 876 | 2 307 |
| `payments` | 77 | 88 | 8 | 0 | 708 | 870 |
| `paid_by` | 65 | 63 | 26 | 7 | 572 | 628 |
| `paid_outside` | 17 | 11 | 8 | 2 | 136 | 125 |
| `invoices` | 26 | 26 | 5 | 1 | 210 | 258 |
| `joined` | 19 | 16 | 4 | 0 | 404 | 433 |

**The sample.** `node scripts/count-code.mjs <the section> --sample 30 --seed 176` draws 30 of the 470 comments that stayed. Each was read: 19 say a why or a rule from outside, 9 a contract (a unit, an order, what `None` means, what a field holds), 2 the reckoning behind an expected value of a test. None repeats its name, none carries a number of an issue, a date or history. A first draw with the same seed held four doc comments that repeated a name. They went, with twelve more of their kind that a reading of every one-line comment of the code found.

**The tests.** 93 before and 93 after, by module 24, 14, 6, 29, 6, 7, 2, 2 and 3, the same names in the same order. The test files changed in their comments, in three assertion messages that lost the number of an issue, and in the imports of `links/tests.rs` and `review/tests.rs`, which took `Kind`, `Cents`, `params`, `json`, `means`, `checks` and `parts_of` through their parent before.

**The strings.** Every text between quotation marks of the nine modules was compared before and after by a script, white space folded. They are the same but for the texts that now stand once (`links::forget_question`, `Link::store`, `Pair::store`, `documents::kind_of`, the sentence of `Judged::second`) and for `'reimbursement'` in two queries of `payments`, now the parameter `paid_by::RULE_LINK`. `npm run bindings` leaves `src/bindings.ts` as it was.

**The second reader** (a subagent on Fable 5.2 with a fresh context, the diff and requirement 4) compared all nine modules whole, the tests and the commands, and found no difference in what the app does.

**The names in the decisions.** `knowledge/decision-payments.md` and `knowledge/decision-checks.md` name functions that moved or were renamed. They name them where they stand now.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-06, as root in a container): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, no test of this section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says ("A decision that lives only in a comment"): `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read. No decision was found that stands in a comment alone. The rules of the links, their days and percents, the pairs, the parts, the settlements and the authorisations stand in `knowledge/decision-payments.md`, the checks, the owner's word on the sum of a payslip and what holds a gross in `knowledge/decision-checks.md` and `knowledge/decision-reading.md`. The comments lose their numbers and keep their why.

### Faults named, not fixed

Cut as #188 (`issues/188-faults-found-reading-checks-and-links.md`): the day of UTC in `links::find`, the reason of `paid_by::mark` that `review::answer` drops, the empty path of `checks::requeue_unchecked`, and the two lists of the German names of a field.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Marked on the owner's behalf: every step passed but `cargo test`, whose one failure is a test of #175's section that cannot pass as root and passed by its name as another user ("The one run of the check" under "Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #177 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #177 in a fresh session on the model that issue names.
4. **Where the chain stops.** #177 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #177 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #177, #178, #179, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
