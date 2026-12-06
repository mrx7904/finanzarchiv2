# #174 The core that reads a document is clean

**Goal:** Every file of the modules that read a document keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src-tauri/src/`: `readers`, `kinds`, `dates`, `naming`, `pages`, `pdf`, `previews`, `ollama`, `measured`, each with its tests.

Counted on 2026-12-05: 11 111 lines, 748 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` after `npm run bindings` differs at most in the comments and names it carries over, never in the shape of a type. `npm run bindings` left it unchanged on 2026-12-05, and no command or type of a command changed after that.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Run once on 2026-12-06 in a Linux container: every step passed but `cargo test` with 579 of 580 (5 ignored), `npm test` 371 of 371. The one test, `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, takes all rights from a folder and expects a refusal, and the container runs as root, whom no mode refuses. Run by its name as a user who is not root it passes. It belongs to the section of #175 and is untouched by this issue.

## Found

Read on 2026-12-05 at the commit `9733549`, before a line was changed. Five subagents read the files whole, the session read every file of code itself and opened the places they named. What could not be seen at its place was dropped, among it the claim that `Ollama::unload` has no caller (`examples/measure.rs` calls it).

**Counted before** with `node scripts/count-code.mjs` on the section: 22 files, 11 333 lines (4 593 in tests), 753 comment lines (579 of them doc comments), 421 functions, 145 tests (`#[test]`). Over a threshold: 9 functions by lines, 5 by arguments, 1 by depth, 5 files. The count of the issue's head (11 111 and 748) was taken before #158 was merged.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped where the place did not show it. Three reasons to keep return and are written once here. They were decided on the owner's behalf.

- **K-test**: requirement 4 of this issue. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two here, and a helper several tests copy (T2) is not moved. Both stay findings for an issue that may change tests.
- **K-stored**: the text is the spelling the archive stores or a query of another section reads (the name of a field, the state of a document, the code of a kind, a reader). A type for it has to arrive in every section at once, and requirement 6 lets this issue reach into another section only for a rename.
- **K-does**: settling it would change what the app does or prints (requirement 4). Where it is a fault, the issue cut for it is named.

A pair that is named where it is made (`let (id, kind) = row`) is no finding of N3 here. A tuple that travels through a signature or is read by `.0` is.

### The whole section

- Comments, in every file: the number of an issue or of a requirement ("(#118)", "(FA-15, #11)"), a date and the owner's word, history ("before", "then", "lesson of 1.0"), a doc comment that repeats the name, a what above the line that says it, the marker of a step, and in tests where the data come from ("Invented, in the shape of #153") and the steps of a test. → fixed: each goes or is cut to the part that stays. The places per file stand below.
- S1 nothing twice: `Regex::new(..).unwrap_or_else(|_| unreachable!("a fixed pattern"))` is written out at every fixed pattern of the section, and `readers/name.rs:10` has `fn pattern` for it that only its file uses. → fixed: one function for the section. The other sections keep theirs until their issue.
- S1: what a value holds as cents is matched out of `Normalized` in `readers/invoice.rs` (`cents_of`), `readers/model.rs` (`amount_of`) and twice in `readers/paypal.rs`. → fixed: one function.
- S1: "delete the findings of a check of a document, then write one row per finding" stands in `readers/mod.rs:455`, `readers/model.rs:424` and `readers/image.rs:235`. → fixed for the two models: `model::ByModel::save` stores the values and the findings of both. The place in `readers/mod.rs` turned out another thing, one row that says whether the XML could be read, and is now `run::check_e_invoice`.
- T2: `fn ready` opens an archive in `dates/tests.rs:8`, `readers/mod.rs:605` and more test modules, `fn lines` is copied in `readers/model.rs:517` and `readers/means.rs:277`. → kept: K-test.
- D2 a closed set is a type: the names of fields (`"gross"`, `"sender"`, `"invoice_date"`), the states (`'filed'`, `'waiting'`), the readers (`'owner'`, `'model:%'`, `'code:%'`) and the codes of kinds are text in `dates.rs`, `naming.rs`, `readers/mod.rs`, `readers/model.rs`, `readers/means.rs` and the readers by code. → kept: K-stored.

### `ollama.rs`

- N3: `spent: [u64; 3]` carries load, prompt and answer time by position through `ask_keeping` and `chat`, and `post` answers `(u16, String)`. → fixed
- S2: the port `11434` stands in `DEFAULT_HOST` and in a `format!`, the connect timeout, the states `503`, `404`, `200` and the divisor `1_000_000` have no names. → fixed: `DEFAULT_PORT`, `CONNECT_LIMIT`, `STATUS_OK`, `STATUS_NOT_FOUND`, `STATUS_BUSY`, `NANOS_PER_MS`. Kept: the text of `DEFAULT_HOST` still spells the port, since a constant text cannot be joined from a number and other sections read the constant. `DEFAULT_PORT` stands on the line below it and says so.
- E1: `let _ = self.post(..)` in `settle` (273) drops the error without its why. → fixed
- V1: three `impl Ollama` blocks, the private steps above the public ones. → fixed
- T1: tests that prove several things. → kept: K-test
- Comments: numbers at 1, 14, 76, 162, 268, 285, 400 and more (#14, #15, #67, #76, #147, #151, #161, #162), the dates 2026-11-30 and 2026-12-02. The why of a busy server at 400 stands in no decision yet. → fixed, the decision moves to `knowledge/decision-model.md` first

### `pages.rs`

- S2: the gap of `0.2` of a line's height that parts two words has no name. → fixed
- S1: a PDF is loaded from its bytes with the same error mapping twice. → fixed
- Comments: "(FA-10)", "(#146)" with "Before, one such page .." and "stage 2". → fixed

### `pdf.rs`

- S3: `reasons` builds a text that nothing reads. → fixed
- Comments: "(#82)", "(#70)". → fixed

### `previews.rs`

- F3: `page_png` (36) takes six arguments, four of them travel on to `cached_path`. → fixed: the asked page is one type, the callers in `commands/documents.rs` and `examples/measure.rs` follow
- N4: `let width = snap_width(width)` hides the width that was asked. → fixed
- Comments: two doc comments stand on `WIDTHS`, one of them for another item, "(FA-10)", "(#54)". The why of the five widths stands in no decision yet. → fixed, the why moves to `knowledge/decision-views.md` first

### `kinds.rs`

- F1: `classify` (245) has 81 lines of three steps that comments mark: terms by their title, papers of the payroll, the strongest signals. → fixed
- S1: eight `Classified { kind, signals }` literals, `found(&text, INVOICE)` reckoned twice, the joining of two signal lists twice. → fixed: `Classified::of` and one joining. Kept: the signals of an invoice are asked for in two of the steps `classify` was cut into, since each step asks for what it needs and handing one step's list to the other would tie them together again.
- N1: `found` and `NEEDED` do not say what is found and needed, the lists `RECEIPT`, `INVOICE`, `PAYSLIP`, `STATEMENT` read like kinds beside `Kind::Receipt`, `paper` answers yes or no and reads as a noun. → fixed, `paper` also at its callers in other sections
- V1: `found` and `TERMS` stand above `classify`, between the lists and their caller. → fixed
- D1: `Kind::Unknown` means an unknown code, no text and a tie. → kept: K-stored, `unknown` is the stored code and "Unbekannt" what the window shows for all three
- A why is missing at `"überweisungsbetra"` (135), a word cut on purpose. → fixed
- T1: `names_the_kinds_by_their_signals`, `one_signal_is_not_enough_and_a_tie_stays_open`, the test of the papers (453) and the test at 522 prove several things. → kept: K-test
- Comments: "(FA-14, #10)", "(#99)" eight times, "(#113)", "(#85)", "(#152)", "(#153)", "lesson of 1.0", doc comments that repeat the name at 161, 169, 178, 190, 244, "Invented .." at 343, 455, 524, 565. → fixed

### `dates.rs` and `dates/tests.rs`

- N2: `arrived` (80) only forwards to `mail_day`, one thing with two words, and N4: locals named `arrived` hide it at 206 and more. → fixed: `mail_day` is the one name, also in `checks.rs`
- V1: `local_day`, `split_readings`, `alone`, `names_a_date` and `dates_in` stand above their callers. → fixed
- S2: `16`, the length of the name of a mail's folder, stands bare in the code and in the query, the format `"%d.%m.%Y"` stands twice. → fixed: `MAIL_FOLDER_LETTERS`, which the query is now written with (the text of the query is the same), and `PRINTED`
- N3 and S2: the array `[(2, 1, 3), (1, 2, 3), (3, 1, 2)]` of `split_readings` (108) is read by position, and `part` answers `""` for a missing group (D1). → fixed
- E1: `.ok()` on a stored moment that cannot be read (44), `_ => false` (36) and the `continue` on a date that cannot be read (332) drop an error without its why. → fixed: the why beside each
- N1: `OFFERED` is said to be the most dates a question offers and also caps the dates of one line (195). → fixed: the comment says both
- D2: `Candidate.source` is the text "Text" or "Mail", `set` answers the state as text. → kept: both are carried into `src/bindings.ts`, whose types keep their shape in this issue, and the state is K-stored
- `dates/tests.rs:70` F3: `value` takes six arguments. → kept: K-test, a helper that writes a row takes its columns
- T1: the tests at 127, 247, 296, 354 and 408 prove several things. → kept: K-test
- Comments: "(#169)", "(#140)", "(#163)", the owner's word of 2026-12-02 at 76 (stands in `knowledge/decision-reading.md`, "Plausible dates"), whats at 29, 84, 137, 269, 299, in the tests the steps at 144, 203, 217, 257, 268, 280, 323, 365, 399, 413, 424, 446, 456 and "invented" at 15 and 79. → fixed

### `naming.rs`

- V1: `setting`, `kind_word` and `filling` stand above their callers. → fixed
- N1: `setting` answers the key of a template, `safe` does not say safe for what. N4: the argument `template` hides `fn template`, `known` means two things in one function (96, 98). → fixed
- S1: the template `"{datum}_{absender}_{thema}"` stands in two arms, `.trim().trim_end_matches(',').trim()` twice, and `kind_word` says the same as `readers::model::kind_label`. → fixed
- S2: `.take(120)`, the longest name in characters. → fixed
- N3: `TemplateError::Unknown(String, String)` is read as `{0}` and `{1}`. → fixed
- E1: `map_err(|_| TemplateError::Database)` (87, 108) drops the error of the archive without its why, `.parse::<i64>().ok()` (257) a stored amount that is no number. → fixed: the why beside each
- D2: the placeholders are text keys. → kept: K-stored, they are what the owner types into a template and what the archive keeps
- A comment on the wrong item: the doc of `without_legal_form` stands on `CO_KG` (156). → fixed
- T1: the tests at 386, 437, 477, 492, 509, 536 and 548 prove several things. → kept: K-test
- Comments: "(FA-23, #18)", "as the owner chose in 1.0" (stands in `knowledge/decision-names.md`), "(#118)", "(#141): before ..", "(#148)", "(#110)", "(#103)", "#118: the kinds of #99 .." in a test. → fixed

### `measured.rs`

- F1: `to_json` (178) has 71 lines: the steps with their share, the rounds, the calls of the model, the waits for the lock. → fixed
- V1: `start_of`, `per_mille` and `rounds_json` stand above `summarize` and `to_json`. → fixed
- S2 and S1: the names of the steps (`"intake."`, `"mail.round"`, `"intake.check"`, `"lock.wait"` and more) stand as bare text in `summarize` and again in `to_json`. → fixed: names
- E1: `unwrap_or(i64::MAX)` and `unwrap_or(Timestamp::UNIX_EPOCH)` (95, 99) stand without their why. → fixed
- S2: the keys `waited_over_200_ms`, `waits_over_200_ms` and `holds_over_200_ms` carry the 200 of `SLOW_MS` in their text. → kept: K-does, the keys are what the command prints
- D1: `Waiting.reason` is `"NONE"` where no check failed. → kept: K-does, the word is printed
- A comment that misleads: "from this long on" at `SLOW_MS` (78), the code counts what is longer. → fixed
- T1: the tests at 353, 375 and 465 prove several things. → kept: K-test
- Comments: "What #161 reads back", "as #161 names them", "(#161)", doc comments that repeat the name at 13, 54, 83. → fixed

### `readers/mod.rs`

- M1: 900 lines. Beside the types of a reader and the storing of values it holds the finding of the lines of a sender and of the recipient (206 to 338), the names known from the archive (364 to 418) and the run of all readers (420 to 596). → fixed: `readers/head.rs` and `readers/run.rs`, the tests in `readers/tests.rs`
- F1 and F2: `read_document` (422) has 76 lines with a raw query between calls to other modules, `read_outdated` (506) 81 lines of steps marked by comments. → fixed
- S1: the query whether a document is a mail stands at 443 and 521. → fixed: one function. E1 and D1: the first copy reads a failed query as "no mail" (`.unwrap_or(false)`), the second hands the error on. → kept: K-does, named in the issue of the faults below
- N4: `let mut kind = Kind::from_code(kind)` (515) hides the text of the row. S2: `"[\"owner\"]"`, the signals of a kind the owner chose, stands twice (519, 537). → fixed
- F3: `save` (161) takes five arguments. → fixed
- S3 and S2: `reach` is 5 in both branches of `recipient_lines` (239), so the arm `None => {}` can never run, and its comment says "at most four" and "at most three". → fixed: one named number, the comment says what the code does
- S2: the limits of words and lines in `head_line`, `could_be_a_name`, `names_in`, `known_names` and `own_names` (6, 9, 3, 5, 2) have no names. → fixed
- D1: `mail_head` answers 0 for "no mail". → dropped at its place: it answers how many lines the head takes, and a document without a head has none. Its comment says so.
- S1: `"Von:"` stands at 303 and 320 beside `MAIL_HEAD`. → fixed
- V1: `read_document` and `read_outdated` stand last, `name_words` and `family` away from their callers. → fixed with the split
- T1: `reading_stores_each_value_with_its_line_and_keeps_the_owners`, the tests at 756 and 831. → kept: K-test
- Comments: numbers at 1, 37, 47, 81, 142, 147, 217, 231, 242, 264, 282, 295, 298, 314, 330, 364, 393, 440, 472 to 499, 516, 533, 545, 568, doc comments that repeat the name at 26, 72, 126, 198, 345, whats at 204, 420, 574, 584, in tests 757, 788, 863. → fixed

### `readers/model.rs`

- M1: 718 lines. Beside the question to the model and its answer it holds which model is the default and the two settings of the owner (102 to 186). → fixed: `readers/model/settings.rs`, the tests in `readers/model/tests.rs`
- N3: `Field` is a tuple of name, meaning and form read by position here, in `readers/image.rs` and in other sections. → fixed: a struct, the readers of it follow
- N1: `INVOICE` and `PAYSLIP` are lists of fields, `LARGE_MEMORY` holds bytes, `amount_of` answers any normalized value, `fold` does not say what it folds. → fixed: `INVOICE_FIELDS`, `PAYSLIP_FIELDS`, `LARGE_MEMORY_BYTES`, `value_of`. Kept: `fold`, the word the code has for a spelling made comparable (`parties::fold`, `search::quick::fold`), one word for one thing (N2).
- F1: `take` (309) has 69 lines: one field of the answer, then two rules over the amounts. N4: `number` and `printed` are hidden inside it. → fixed
- F3: `save` (410) takes five arguments. → fixed
- E1: `.ok()` in `configured` (143) and `is_ok_and` in `without_model` (172) read a failed query as the default. → kept: K-does, named in the issue of the faults below
- D1: `Finding.field` is `""` for no field. → kept: K-test, the tests of this section and of the intake compare the field as text. Its doc comment now states the contract.
- V1: `ask` stands last, the settings between the fields and the question. → fixed
- T1: the tests at 471, 560, 607, 630 and 666. → kept: K-test
- Comments: "(FA-19, #14)", "(#110)", "(#103)", "(#76)" with its date, "(#67)", "(#154)", "(#152)", "(#100)", "(#113)", doc comments that repeat the name at 27, 93, 112, 136, 165, 175, 196, 203, 256, 405, 443, in tests 473 to 479, 534, 667, and the numbers in the messages of two assertions (648, 661). → fixed

### `readers/mend.rs`

- N1: `SPLIT_SHARE` is the one-in-how-many, no share. N4: `mend` and `mended` differ by an ending, and a local `mended` hides the function. → fixed
- F2: `joins` (25) is one chain of seven conditions without names. → fixed
- S2: the two blanks that part two words stand twice (54, 57), `3` and `2` in `set_once` bare. → fixed
- V1: `mended`, the one entry, stands last. → fixed
- Comments: "(#155)", "(#157)", whats at 11, 24, 90, 100, 114, "Invented .." at 135, 192. → fixed

### `readers/means.rs`

- N1: `holds` and `same` do not say what they ask, `from_balance` and `credit_note` answer a value and are documented as "Whether". → fixed
- N3: `found: Option<(&'static str, &Line)>` read by position. S2: the limits of words (6, 8, 4) bare. → fixed
- D2: the means of payment are text. → kept: K-stored
- Comments: "(#167)" five times, doc comments that repeat the name at 10, 20, 90, 165, 173, 220, 242. → fixed

### `readers/name.rs`

- N1: `CUT`, `letters` (a count), `address` (answers yes or no). The doc of `has_legal_form` says "ends with", the code finds the form anywhere after two letters. → fixed: the names, and the comment says what the code does
- D2: `no_sender` answers `Option<bool>` for three cases. → fixed: a type with three names
- S1: the legal form after at least two letters is looked for at 150 and 170. → fixed
- S2: the bare numbers of `clean` and `capitals_apart`. → fixed
- N3: `firm_of_web` answers `(String, usize)`. → fixed
- V1: `clean` and `no_sender` stand below what they call. → fixed
- T1: `a_number_before_and_a_branch_after_the_name_go`. → kept: K-test
- Comments: "(#110)", "(#155)", "(#118)", "(#154)", "(#157)", "(#158)", doc comments that repeat the name at 49, 216, 273, 325, "Invented .." at 348, 518, 536, the number in the message of an assertion (428). → fixed

### `readers/parse.rs`

- F1: `first_date` holds three closures without names, one per form of a date. → fixed
- S1: the names of the months stand in three places. S2: the pivot of a year of two figures (70, 1900, 2000) and the numbers of an IBAN (15, 34, 55, 97) bare. → fixed: `ENGLISH_MONTHS`, `YEAR_PIVOT`, `THIS_CENTURY`, `LAST_CENTURY`, `IBAN_LENGTHS`, `IBAN_HEAD`, `IBAN_MODULUS`. Kept: the months inside the two patterns, since a pattern is read whole and accepts more spellings than the list has names.
- Comments: "lesson of 1.0: a model wrote 1234 for "1.234,56"" at 1 stands in no decision. "Invented .." at 434, 454, 518, 532. → fixed, the lesson moves to `knowledge/decision-reading.md` first

### `readers/invoice.rs`

- M1: 1 803 lines, 863 of them code: the amounts with their taxes, the sender, the order and the item, and three test modules. → fixed: `readers/invoice/amounts.rs`, `sender.rs`, `order.rs` and `item.rs`, the three test modules in files of their own under their old names
- V1: `InvoiceCode` is declared at 220, its `impl Reader` stands at 824. → fixed
- S1: `TAX_WORDS` repeats `VAT`, `taxes_on(&lower, &[label])` is reckoned twice. → fixed: reckoned once. Kept: the two lists, since `TAX_WORDS` is `VAT` and the bare word "Steuer", which is no label of the tax's amount, and a constant list cannot be joined from another. Its comment says how they differ.
- N4: `amounts_on` and `amount_on` differ by a letter. N1: `base` holds the amounts that are not the base, `a`, `b`, `c` in `tax_table`. → fixed
- F4: `field == "gross"` chooses the behaviour inside one function. → fixed
- N3: `(String, Cents)` travels through the amounts. S2: bare limits of lines and words. → fixed: the limits have names (`SPREAD_LABEL_LETTERS`, `LINES_NEAR`, `TABLE_ROWS`, `DATE_LINES_BELOW`, `ORDER_LETTERS`, `HEAD_WORDS`, `ITEM_LETTERS`). Kept: the pair of what is printed and its cents, since it is what `parse::amounts` and `parse::last_amount` answer and `checks.rs`, `orders.rs` and `statements` read it. A type for it changes those sections by more than a rename (requirement 6).
- T1: many tests whose name joins two things. → kept: K-test
- Comments: "(FA-16 ..)", "(#153)", "(#155)", "(#113)", "(#152)", "(#103)", "(#118)", "(#168)", "(#32)", "(#154)", "(#158)", "(#167)", "(#100)", "(#141)", "(#157)", "seen in the owner's invoices on 2026-11-25", "Invented .." in 18 tests. → fixed

### `readers/paypal.rs`

- F1: `read_payment` (113) has 183 lines of steps marked by comments: the payee, the amount, net and tax, the day, the code, the order. → fixed
- S1: `Value::on("sender", name.clone(), Normalized::Text(name), line)` five times. S2: the `6` lines of a mail's head three times. → fixed
- M1: 682 lines with its tests. → fixed: the tests in `readers/paypal/tests.rs`
- Comments: the numbers, the markers of the steps, "Invented ..". → fixed

### `readers/payslip.rs`

- F1: `by_wage_types` (197) has 78 lines. → fixed
- N3 and D1: `(String, Cents, char)` with `' '` for no mark, `(&Line, &str, String)`. → fixed
- F4: `amount(.., year_column: bool)`. → fixed
- V1: `PayslipCode` is declared far above its `impl`. → fixed
- M1: 662 lines with its tests. → fixed: the tests in `readers/payslip/tests.rs`
- Comments: the numbers, "Invented ..". → fixed

### `readers/e_invoice.rs`

- F1: `elements` (155) has 68 lines and depth 4, `read_xml` (244) 74 lines. → fixed
- N3: `open: Vec<(Option<String>, Option<String>)>`, and `FIELDS` with four positions. → fixed
- Comments: "(FA-17, #12)", "(#15)", doc comments that repeat the name. → fixed

### `readers/image.rs`

- F3: `save` (235) takes five arguments and repeats the storing of `readers/model.rs` (S1). → fixed
- F4: `schema(fields, with_kind)` and `take(.., with_kind)`. → fixed
- N1: `lacks_decisive` answers a list and reads as yes or no. → fixed
- Comments: the numbers. → fixed

### `readers/paper.rs` and `readers/paper/tests.rs`

- S1: the lines of page 1 are filtered three times, `"SV-Meldung"` stands three times. → fixed: `SV_NOTICE`. Dropped at its place: the three filters choose three different sets of lines.
- `paper/tests.rs:137`: `input.known.clear()` on a list that is empty. → kept: K-test
- Comments: the numbers, "Invented ..". → fixed

### Decisions that stood only in a comment

Searched with the marks of `knowledge/decision-clean-code.md` (`owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date, `#\d+`), every hit read. Already in its decision file, so the comment only loses its history: the day of arrival of a folder's document, the measured layout of PayPal, the check of KoSIT, the models and the line of 14 GB, `keep_alive`, the birth date that is no invoice date, the date first in a name, the lesson of the Stripe receipts, the rate of a payslip, the model never asked how sure it is, the page without text, the hardened runtime. Moved first:

- `readers/parse.rs:1`, the lesson of 1.0 that a model wrote 1234 for "1.234,56" → `knowledge/decision-reading.md`
- `ollama.rs:400`, why a busy server waits and any other failure is the finding of one document → `knowledge/decision-model.md`
- `previews.rs:13`, why a page is drawn in five widths → `knowledge/decision-views.md`

### Found while fixing

- `readers/e_invoice.rs`: `attachments` answered pairs of a name and its bytes read by position (N3). → fixed: `Attachment`, `examples/measure.rs` follows
- `readers/e_invoice.rs` and `ollama.rs` were over 600 lines with their tests (M1). → fixed: the tests in `readers/e_invoice/tests.rs` and `ollama/tests.rs`
- A text stored as it is printed was built with `Value::on(field, text.clone(), Normalized::Text(text), line)` in five readers (S1). → fixed: `Value::text_on`
- Comments in tests that name the case a datum stands for ("A firm with its legal form", "The day before its mail") stay: they are the why of the datum in a test of several cases, which K-test keeps whole.
- `src-tauri/src/fixed.rs` is new and holds `fixed::pattern`, the one function for a fixed pattern. It belongs to no section of #173 yet and is counted with this one.

### Faults, not fixed here

Named above with K-does. They are [#186](186-failed-query-is-no-default.md), cut with the `issue-writing` skill on 2026-12-05: a query that fails is read as "no mail" in `readers/run.rs`, as the default model in `model::configured` and as "off" in `model::without_model`.

### Counted after

`node scripts/count-code.mjs --sections` on 2026-12-06: 38 files, 11 847 lines (4 546 in tests), 789 comment lines (675 of them doc comments), 487 functions, 145 tests. `src-tauri/src/fixed.rs` is counted with no section yet. Over a threshold: one function, `dates/tests.rs` `value` with six arguments, kept above with K-test. No file and no function of the code is over a threshold.

**Why the comment lines grew from 753 to 789.** The owner asked on 2026-12-05 that this be read before the merge, since FA-100 asks for fewer comments. Counted by where a comment stands, before and after:

| Where | Before | After |
|---|---|---|
| Above a constant or a pattern | 133 | 174 |
| Above a function, a type or a field | 377 | 428 |
| The head of a file | 59 | 69 |
| Inside a function | 102 | 74 |
| In tests | 82 | 46 |

The table counts `src-tauri/src/fixed.rs` with its 2 lines, so its right column sums to 791.

- The comments of the kinds that go are gone: inside functions and in tests 64 lines fewer, and every number of an issue, date, word of the owner and piece of history above an item.
- S2 gave 88 numbers and texts that stood bare a name (144 constants before, 232 after). A name such as `ADDRESS_LINES` cannot say why it is 4, so most carry one line of the kind "a why" or "a contract". That is 41 lines more.
- F1 and M1 cut long functions and files: 421 functions became 487, 22 files 38. A new step whose name cannot say its contract (what `None` means, which line counts) carries it, and each new file has its head. That is 61 lines more.
- Read on 2026-12-06, every comment of the code of the section. Ten said only what a better name says and went: eight constants took "the most" or "the fewest" into their name (`MIN_ORDER_LETTERS`, `MAX_HEAD_WORDS`, `MIN_ITEM_LETTERS`, `MAX_TITLE_WORDS`, `MAX_KNOWN_NAME_WORDS`, `MIN_NAME_LETTERS` twice, `MIN_WORD_LETTERS`, `LONGEST_NAME_CHARS`), and the doc comments of `ReadBy` and `Field` repeated the name. `MAX_MEANS_LINE_WORDS` and `MAX_BALANCE_LINE_WORDS` were renamed alike and keep their line, which says which line is meant.

So the number rose because the rules N3, S2, F1 and M1 add items that need a line, by more than the kinds that go took away. The count has no target (`knowledge/decision-clean-code.md`, "The baseline of the eleven sections"). The sections after this one will show the same where many numbers stand bare.

A sample of 30 comments that stayed (`--sample 30 --seed 2`) was read on 2026-12-06 and holds none of a kind that goes: 21 contracts of a function, a type, a field or a constant, 7 lines of a why or of a rule from outside, 2 in tests that name the case a datum stands for.

Tests: 145 `#[test]` before and 145 after, the same 145 names (compared as sorted lists). No test was removed and no assertion changed. Tests changed only where a name they use changed, and in their comments.

### The second pair of eyes

One subagent on `fable` read the whole diff of `src-tauri` against requirement 4 on 2026-12-05. It found no changed string, stored value, line of the log or result of a query, no test missing and no assertion weakened, and named five points. Settled on 2026-12-06:

1. `readers/run.rs` `own_names`: the two numbers of the query had become parameters. → fixed: they are written into the text again with `format!`, as `dates.rs` does, so the text of the query is what it was.
2. `dates.rs` `candidates`: `mail_day` is asked once where it was asked twice. → kept: the result is the same, it is the finding N2 above.
3. `readers/payslip.rs` `wage_month`: a month whose figures cannot be parsed dropped only the period, before it dropped the whole reading by wage types. → fixed: `wage_month` hands the error on and `by_wage_types` gives up as before.
4. Three messages of assertions lost the number of an issue. → kept: the finding of the comments above, the expected values are unchanged.
5. Comments inside tests were removed or reworded. → kept: requirement 3.

The work of 2026-12-06 after that reading is small and was read by the session itself: the two fixes above, the renames of the constants and the comments that went.

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #175 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #175 in a fresh session on the model that issue names.
4. **Where the chain stops.** #175 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #175 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #175, #176, #177, #178, #179, #180, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
