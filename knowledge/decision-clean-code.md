# Decision: the rules of clean code and of a needed comment, with numbers where a number decides

**Decided:** 2026-12-05 (#173, FA-99, FA-100) · applies to all code of the repository: `src-tauri/src/`, `src-tauri/examples/`, `src-tauri/build.rs`, `src/`, `scripts/` and the comments of the build files. Never to what is generated or never edited: `src/bindings.ts`, `src-tauri/gen/`, `src-tauri/migrations/`.

The owner asked on 2026-12-05 that the whole code be read against "Clean Code" by Robert C. Martin (2008) and that only the comments the code needs stay. The owner was away while this was written. Every line marked **(on the owner's behalf)** was decided by the session of #173 (Fable 5.2) and stands until the owner says otherwise.

The checklist at the end is mandatory for every change (`conventions.md`, "Code"). The reasons stand here.

## The rules

Each rule is stated in the words of this project, for Rust and for TypeScript with React alike unless it says otherwise. The examples were opened on 2026-12-05 at the commit `eaa563c`. A broken example is a finding for the issue of its section, not a verdict on the whole file.

### Names (chapter 2)

| # | Rule | Broken | Kept |
|---|---|---|---|
| N1 | A name says what the thing holds or answers, so the reader need not open it. | `src/taxes/Taxes.tsx:725` `number` gives back a text field, no number | `src-tauri/src/recurring.rs:291` `known_until` |
| N2 | One word means one thing in the whole code, and one thing has one word. | `Listed` is a document (`documents.rs:364`), a job (`intake/jobs.rs:209`) and an order (`orders.rs:124`) | `days::local_today` (`days.rs:638`) is the one "today" of the core |
| N3 | What has parts has named parts: a struct or an object, never positions of a tuple that the reader counts. | `src-tauri/src/days.rs:217` `BookingOfDay`, nine positions, read as `(id, day, cents, _, _, _, direction, _, moved)` at `:266` | `src-tauri/src/documents.rs:364` a row with named fields |
| N4 | Two names in one scope differ by more than a letter or an ending, and no name hides another that is in reach. | `src/start/Timeline.tsx:106` `dayWidth` and `:154` `dayW` | `src/money/hand.ts` `typedCents`, `signed`, `centsText` |

A function that answers is named for its answer (`known_until`, `category_of`), one that changes something is named by a verb, one that says yes or no reads as a statement (`names_a_tax`, `is_final`). German domain terms stay German (`conventions.md`, "Language").

### Functions (chapter 3)

| # | Rule | Broken | Kept |
|---|---|---|---|
| F1 | A function does one thing. If its steps can be given names, they are functions. | `src-tauri/src/links.rs:914` `find`, 618 lines, five passes marked "1." to "3." in comments | `src-tauri/src/moves.rs:96` `paired` |
| F2 | The statements of a function stand on one level: it either says what happens or does one step of it. | `src-tauri/src/readers/mod.rs:443` a raw query between calls to other modules in `read_document` | `src-tauri/src/commands/money.rs:1011` `undo_move` |
| F3 | Few arguments. Arguments that travel together are one type. The threshold stands below. | `src-tauri/src/links.rs:896` `link` takes seven | `src-tauri/src/taxes.rs:186` `category_of` |
| F4 | No flag chooses between two behaviours: two functions, or a type with named cases. | `src-tauri/src/moves.rs:422` `pick(.., both_sides, split)`, called as `false, true` at `:513` | `src/joined/Together.tsx:20` `TogetherShape`, three named shapes |
| F5 | A function answers or changes, not both, and it changes nothing its name does not say. | `src-tauri/src/chat.rs:92` `Found::money` gives a text and notes the amount in `self` | `src-tauri/src/moves.rs:96` `paired` only asks |
| F6 | A command is thin: it takes the archive, calls the core and maps the error (`conventions.md`, "Rust"). | `src-tauri/src/commands/money.rs:1128` `set_needs_no_document` runs its own `UPDATE` | `src-tauri/src/commands/money.rs:1011` `undo_move` |
| F7 | The window holds no business rule: no sum, no match, no judgement of better or worse (`conventions.md`, "TypeScript"). What a view derives for its layout is its own. | `src/evaluations/Overview.tsx:48` `change` reckons the percent and which way is better | `src/money/konten.ts:11` `monthsFor`, the months that fit a width |

### Comments (chapter 4)

One rule: **a comment stays only where the code cannot say it.** The kinds follow in "The kinds of comments".

### Formatting (chapter 5)

| # | Rule | Broken | Kept |
|---|---|---|---|
| V1 | A file reads from top to bottom: what is public and what calls stands above what is called, and the tests stand last. | `src-tauri/src/accounts.rs:308` `mod tests;` in the middle, code after it | `src-tauri/src/log.rs:152` the tests end the file |

Everything else of the chapter belongs to the formatter, see "What does not hold".

### Data (chapter 6)

| # | Rule | Broken | Kept |
|---|---|---|---|
| D1 | A value that may be missing is an `Option` or `null`, never a number or text that means "none". | `src-tauri/src/commands/money.rs:564` "0 for a candidate not linked yet" | `src-tauri/src/taxes.rs:186` gives an `Option` |
| D2 | A closed set of cases is a type, never a text the reader must know the spellings of. | `src-tauri/src/commands/export.rs:29` `status: String` with three spellings in its comment | `src-tauri/src/mail/round.rs:105` `Unanswered` with `Away` and `Failed` |

### Errors (chapter 7)

| # | Rule | Broken | Kept |
|---|---|---|---|
| E1 | An error is handled or handed on. Where it is dropped on purpose, one line says why. | `src-tauri/src/folders.rs:664` `let _ = mark_seen(..)` inside a transaction that is committed | `src-tauri/src/log.rs:88` "A log that cannot be written must never stop the app." |

The typing of errors is `conventions.md`, "Rust". D1 holds for errors too: a failed query is no empty list and no `false`.

### Tests (chapter 9)

| # | Rule | Broken | Kept |
|---|---|---|---|
| T1 | A test proves one thing, and its name is the sentence it proves. | `src-tauri/src/links/tests.rs:478` one test of 158 lines whose name joins two things with "and" | `src-tauri/src/documents.rs:882` `the_same_file_twice_is_stored_once` |
| T2 | Test code keeps every rule of this file. What several tests need to stand up is written once. | `fn ready(..)` opens an archive in 30 test files, each with its own copy | `src-tauri/src/testing.rs` holds the PDFs and the clock for all |

Tests are fast, need nothing outside the repository and nothing of another test. A test is never removed and an assertion never weakened to meet a rule.

### Modules and components (chapter 10)

| # | Rule | Broken | Kept |
|---|---|---|---|
| M1 | A module, a file and a component have one reason to change. A file over the threshold is asked what its second reason is. | `src/money/Bookings.tsx:42` `Bookings`, 487 lines: loading, filters, selection, keys and five dialogs | `src/documents/pages.ts` turning and zooming, pure, with its tests |

### Smells (chapter 17)

| # | Rule | Broken | Kept |
|---|---|---|---|
| S1 | Nothing twice: the same logic, query or list stands in one place. | `fn with_ready` is written 13 times in `src-tauri/src/commands/`, `fn id32` 11 times | `src-tauri/src/links.rs:551` `forget_question` is one function, though 11 places still write its query themselves |
| S2 | A number or text with a meaning has a name, with its unit where it has one. `0`, `1` and what a name beside it already says need none. | `src-tauri/src/recurring.rs:49` `(25..=36)`, `(80..=100)`, `(350..=380)` | `src-tauri/src/recurring.rs:122` `WINDOW_PAYMENTS`, `SPAN_AMOUNTS`, `EXACT_DAYS` |
| S3 | No dead code: nothing unused, nothing that only a test calls, nothing commented out. | `src-tauri/src/downloads.rs:132` `SETTING` is read nowhere | no line of commented-out code was found in any of the eleven sections |

A function that only a test calls is dead unless it is a seam made for the test and says so. `clippy` does not find it, because the test uses it.

## What does not hold, and what stands in its place

The book is written for Java. These rules do not carry over.

| Of the book | Why not | In its place |
|---|---|---|
| Classes: small, cohesive, built for change (10) | The code has no classes. | The module in Rust, the file and the component in the window: M1 and the threshold of a file. |
| Class names are nouns, method names are verbs (2) | Rust names a function that answers for its answer. | The paragraph under N4. |
| Formatting: width, indentation, spacing (5) | `cargo fmt` decides it for Rust and the check refuses anything else. The window has no formatter in the check. | Nothing is formatted by hand in Rust. In the window the lines stay as they are written, and no change reformats a file it does not otherwise touch. Only V1 is a rule. |
| Exceptions instead of return codes, no checked exceptions, never return or pass null (7) | Rust has no exceptions and no null. TypeScript is strict here, so a `null` is seen by the type checker. | `Result` and `?`, errors typed per module, `unwrap` and `expect` denied (`conventions.md`, "Rust"). In the window a command answers with `status`, and every call reads its failure (`scripts/check-errors.mjs`). D1 and E1. |
| Objects hide their data, the Law of Demeter (6) | A struct of Rust with public fields and a type of `src/bindings.ts` are plain data, and that is right for them. | A type hides its inside where it guards a rule, as `Cents` does. Plain data needs no getter. D1 and D2. |
| Polymorphism instead of `switch` (3, 17) | A `match` over an enum is checked whole by the compiler. | A `match` stays. The same `match` in several places is S1. |
| A function is hardly ever 20 lines long, and best takes no argument (3) | A number from Java of 2008 is not a measurement of this code. A free function has no fields to read instead. | The thresholds below, set from this code. |
| One assert per test (9) | One fact often needs several assertions. | T1: one thing per test. |
| Javadoc on every public item, a header of licence and authors, a journal of changes (4) | The repository has one owner, and git keeps who and when. | "The kinds of comments". |
| The heuristics of Java (J1 to J3), of the build and of running the tests (E1, E2, T1 to T9 of 17) | They name tools this project does not have, or what the check already holds. | `node scripts/check.mjs` is the one step (`conventions.md`, "Check"). |
| Chapters 1, 8 and 11 to 16 | The owner's word names the conventions of the book, and #173 lists the chapters that carry rules for code as it is written. Boundaries, systems and concurrency are architecture. | `decision-stack.md` and the decisions of each part. |

**A component is a function (on the owner's behalf).** The markup a component gives back counts into its length like any line. A component over the threshold is split into components or hooks with names. Where the markup is one piece that reads from top to bottom, that is a reason a section may give.

## Thresholds

A threshold is a number a section is counted against. It is no rule that splits a function that reads well: what stays over it is listed with its reason in the issue of its section. The numbers are decided **on the owner's behalf**, from the measurement below.

| Measure | Code | Tests |
|---|---|---|
| Lines of a function | 60 | 100 |
| Arguments of a function | 4 | 5 |
| Depth of a function | 3 | 3 |
| Lines of a file | 600 | 1 000 |

Over the threshold is what is greater than the number. `scripts/count-code.test.mjs` holds this table and `THRESHOLDS` of the count command together.

### How each is measured

- **Lines of a function**: from the line of its head to its closing brace, without empty lines and lines that hold only a comment. So no comment is cut and no line is joined to meet the number.
- **Arguments**: what stands between the brackets of the head, without `self`. The props of a component are one argument. A `State` that Tauri hands a command counts, and is a reason a section may give.
- **Depth**: how deep `if`, `else`, `match`, `for`, `while` and `loop` stand in each other, in the window `if`, `else`, `for`, `while`, `do`, `switch`, `try`, `catch` and `finally`. The body is depth 0. A struct, an object, a closure and a function given to a call are no step: they are functions of their own with their own count.
- **Lines of a file**: every line. A file is a test file when it is `*.test.*` in the window, or in Rust a module its parent declares under `#[cfg(test)]`. A `mod tests { .. }` inside a file of code counts as code for the length of the file, and its functions as tests.
- **A function** is a `fn` in Rust. In the window it is a `function`, an arrow with a body in braces or brackets, and a method. The function given to `describe` is none, it only groups tests.
- **A test** is a function in a test file, in a module under `#[cfg(test)]`, or under `#[test]`.

### The measurement they come from

Counted on 2026-12-05 with `node scripts/count-code.mjs src-tauri/src src scripts src-tauri/examples src-tauri/build.rs --distribution`: 326 files, 97 234 lines, 30 919 of them in tests, 6 376 comment lines, 4 249 functions, 1 209 of them in tests.

| Group | Measure | Functions or files | Half | 90 % | 95 % | 99 % | Most |
|---|---|---|---|---|---|---|---|
| Rust, code | lines of a function | 1 464 | 12 | 45 | 67 | 161 | 618 |
| Rust, code | arguments | 1 464 | 2 | 4 | 4 | 6 | 7 |
| Rust, code | depth | 1 464 | 1 | 2 | 3 | 4 | 5 |
| Rust, code | lines of a file | 110 | 342 | 971 | 1 157 | 1 876 | 2 677 |
| Rust, tests | lines of a function | 872 | 21 | 62 | 81 | 111 | 163 |
| Rust, tests | arguments | 872 | 0 | 2 | 4 | 6 | 8 |
| Rust, tests | depth | 872 | 0 | 1 | 1 | 3 | 5 |
| Rust, tests | lines of a file | 43 | 460 | 1 020 | 1 090 | 1 975 | 1 975 |
| Window and scripts, code | lines of a function | 1 576 | 5 | 26 | 47 | 166 | 487 |
| Window and scripts, code | arguments | 1 576 | 1 | 2 | 3 | 4 | 9 |
| Window and scripts, code | depth | 1 576 | 0 | 1 | 1 | 2 | 6 |
| Window and scripts, code | lines of a file | 121 | 109 | 418 | 586 | 930 | 1 101 |
| Window and scripts, tests | lines of a function | 337 | 6 | 11 | 13 | 18 | 32 |
| Window and scripts, tests | arguments | 337 | 0 | 1 | 2 | 3 | 8 |
| Window and scripts, tests | depth | 337 | 0 | 0 | 0 | 1 | 3 |
| Window and scripts, tests | lines of a file | 49 | 50 | 163 | 173 | 302 | 302 |

How many are over each candidate, Rust and window together:

| Measure | Code | Tests |
|---|---|---|
| Lines of a function | over 40: 281 · over 50: 185 · **over 60: 135** · over 80: 92 · over 100: 66 | over 60: 90 · over 80: 45 · **over 100: 25** · over 150: 1 |
| Arguments | over 3: 195 · **over 4: 67** · over 5: 28 · over 6: 11 | over 4: 33 · **over 5: 18** · over 6: 6 |
| Depth | over 2: 90 · **over 3: 21** · over 4: 4 | over 2: 10 · **over 3: 2** |
| Lines of a file | over 400: 58 · over 500: 49 · **over 600: 32** · over 800: 19 | over 600: 12 · over 800: 6 · **over 1 000: 5** |

Why these numbers:

- **60 lines** is where the long tail begins: 19 of 20 functions of the code are shorter in both languages (95 % at 67 and 47). The book's 20 lines would name 644 functions, more than a reading of eleven sections can give reasons for. 60 names 135, and each can be read.
- **100 lines for a test**, because a test of this code builds an archive, files documents and bookings and then asserts: half of the tests of the core have 21 lines, and 25 are over 100.
- **4 arguments**: nine of ten functions take four or fewer. The book wants three at most, which 195 functions miss, many of them a connection, a moment and two values. A test helper that builds a row takes its columns, so tests get one more.
- **Depth 3**: 99 of 100 functions stay at 4 or below in Rust and at 2 in the window. Over 3 are 21 functions, and each is a place where an early return or a named step helps.
- **600 lines for a file** names the 32 files a reader cannot hold. **1 000 for a test file**, because the tests of one module stand in one file by the layout of the core.

## The kinds of comments

A comment stays only where the code cannot say it (FA-100). The kinds, each with an example from this code opened on 2026-12-05.

### Kinds that stay

| Kind | What it says | Example |
|---|---|---|
| A why | the reason for a line that looks wrong or needless without it | `src-tauri/src/previews.rs:57` "A cache that cannot be written costs time, never the image." |
| A warning | what goes wrong if the next reader changes this | `src-tauri/src/mail/guard.rs:4` "Nothing of a line is ever logged, since the line of `LOGIN` carries the app password." |
| A rule from outside | what a bank, a format, a system or a library does that the code answers to | `src-tauri/src/ollama.rs:249` "On Windows a closed port is refused only when the connect times out" |
| A contract | on a public item: a unit, a format, a range, what `None` or an empty value means, what the caller must do first | `src-tauri/src/review.rs:158` "left, bottom, right, top in PDF points." |
| A note for a tool | what a tool reads, see below | `src/chat/Chat.tsx:279` |
| The head of a file | one `//!` or one comment at the top that says what the module is for and where its border runs, where the name of the file does not | `src/documents/pages.ts:1`, without its "(#54)" |
| The use of a script | the command lines of a script or an example, at its top | `scripts/check.mjs:2` |

### Kinds that go

| Kind | Why it goes | Example | What takes its place |
|---|---|---|---|
| A what | it says what the next line says | `src-tauri/src/readers/mod.rs:477` "And the moves between own accounts are paired (#23)." above `crate::moves::find` | nothing, or a better name |
| A doc comment that repeats the name | see question 1 | `src-tauri/src/review.rs:36` "The German name of a group." on `group_label` | nothing |
| History | git keeps it, and it describes code that is gone | `src-tauri/src/checks.rs:17` "Since #20 a statement passes .." | the commit message |
| The number of an issue | see question 3 | `src-tauri/src/chat.rs:196` "(#151)" | the sentence without the number |
| A date, who decided, the owner's word | a decision lives in `knowledge/`, see "A decision that lives only in a comment" | `src/money/Bookings.tsx:652` "(decided by Fable 5.2 for the owner)" | the decision file |
| A marker of a section or a step | the function or the file wants to be split | `scripts/check.mjs:23` "// ---------- files ----------", `src-tauri/src/links.rs:941` "// 1. Numbers in a purpose" | functions or files with those names |
| A comment on the wrong item | it misleads | `src-tauri/src/archive/mod.rs:78` "Opens the archive .." stands on `lock`, `open` at `:147` has none | moved to its item if it is of a kind that stays, else gone |
| Where test data come from | every test datum is invented, `decision-public-repository.md` says it once | `src/documents/csvTable.test.ts:5` | nothing |
| Code commented out | git keeps it | none found | nothing |
| A TODO | open work lives in `issues/` | none found | an issue |

A comment that mixes kinds is cut down to the part that stays. `src-tauri/src/hints.rs:38` says "Before, any word that began so counted, also "Kündigungsfrist" printed on every invoice." The history goes and the trap stays, in the present: a word that only begins so is no cancellation, "Kündigungsfrist" stands on every invoice.

Before a comment goes, the reader asks whether a name can carry it. "Typing replaces a text a jump set" above a line is a what. As the name of the function that does it, it stays for good.

### The questions of #173

All five are decided **on the owner's behalf**, from the owner's word that only the comments that are really needed stay.

1. **Does a doc comment on a public item stay when it says only what the name and the types say?** No. Being public is no reason. It stays when it is a contract in the sense above. `src-tauri/src/measured.rs:13` "One timing line of the log." on `struct Timing` goes, `src-tauri/src/pages.rs:8` "One line of text and its box on the page, in PDF points from the lower left corner." stays. 4 345 of the 6 376 comment lines are doc comments, so this question decides most of FA-100.
2. **Does a doc comment on a command stay because `tauri-specta` carries it into `src/bindings.ts`?** No. Being carried is no reason either, the same test holds: `src-tauri/src/commands/documents.rs:227` "Asks for files in the dialog of the system and puts them into the queue." says what `import_files` and its answer `Queued` say. It stays where it tells the caller in the window what it cannot see: what a refusal means, a unit, what else changes. When such a comment goes, `npm run bindings` writes `src/bindings.ts` anew in the same change. That is the generated file following its source, and nothing the app does changes by it.
3. **Does the number of an issue in a comment stay?** No. "since #70", "(#151)" and "as before #96" are history, and `git log -S` and `git blame` lead from any line to the commit, whose message names the issue (`conventions.md`, "Commits"). The reason stays without its number. Where a comment has to point somewhere, it names the file of the decision, as `src-tauri/src/lib.rs:439` names `knowledge/conventions.md`. An assertion whose message is only a number (`"#146"`) gets words instead. The numbers in `conventions.md` and in the decisions stay: there they are the record.
4. **Which comments does a tool need?** These stay, each with its reason in a place the tool reads:
   - A lint switched off in Rust carries its reason in the attribute: `#[expect(clippy::too_many_arguments, reason = "..")]`. `expect` and not `allow`, so the attribute falls away with the fault. A bare `#[allow(..)]` as at `src-tauri/src/account_months/tests.rs:12` is a finding.
   - A lint switched off in the window carries its reason on the same line after `--`, as `src/chat/Chat.tsx:279` does. The five of `src/money/HandDialogs.tsx:100` and its like have the reason on the line above and move it there.
   - `// @ts-expect-error` with its reason, never `@ts-ignore`. None exists today.
   - `// failure: ..` beside a call of a command. `scripts/check-errors.mjs` reads it, and it says what a failure leaves (`src/taxes/Taxes.tsx:101`).
   - The first line `#!/usr/bin/env node` of a script.
   - `// SAFETY:` would stay, but `unsafe_code` is forbidden (`src-tauri/Cargo.toml`), so none exists.
   - An attribute is no comment: `#[ignore = "writes src/bindings.ts, run by npm run bindings"]` stays as it is.
5. **Do the same kinds hold in tests, in CSS and in configuration files?** Yes, with what follows from their form:
   - **Tests.** A comment that tells the steps of a test goes, the name of the test says what is proved. The reckoning behind an expected value stays, as `src/money/describe.test.ts:55` does.
   - **CSS.** The why of a value stays (`src/ui/tokens.css:97`, without its "#84"). A word that heads a group of tokens, as `/* Text */` at `src/ui/tokens.css:131`, stays too: a style sheet has no function and no module to carry that name.
   - **Configuration.** The why of a setting stays (`src-tauri/clippy.toml:1`). When a version was checked, as in `src-tauri/Cargo.toml:47`, is history and belongs to `decision-stack.md`.

## A decision that lives only in a comment

Some comments are the only place a decision of the owner stands, as `src-tauri/src/statements/overlap.rs:2` with the owner's word of 2026-12-01. Removing them would lose it.

**How a section finds them.** It searches its files for the marks of a decision and reads every hit: `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date (`20\d\d-\d\d-\d\d`) and the number of an issue (`#\d+`). `node scripts/count-code.mjs <path> --sample 20` draws comments by chance as a second look at what the search missed.

**Where the content goes, before the comment goes.**

1. The section opens the decision file `CLAUDE.md` routes the topic to.
2. If the decision stands there, the comment loses its history and keeps at most its why.
3. If it does not, the section writes it into that file in the same change: the rule, the owner's word with its date as the comment had it, and the file it stood in. Then the comment goes.
4. If no decision file fits the topic, it goes to `conventions.md` when it holds everywhere, else into a new `knowledge/decision-*.md` with its row in `CLAUDE.md`.

The issue of the section lists under "Found" each decision it moved and where to.

## The count

`node scripts/count-code.mjs <path>...` names a path that does not exist and ends with 1, and prints for any other path the files, the lines, the comment lines, the functions and everything over a threshold with file and line. `--sample n` adds `n` comments drawn by chance, the same ones for one `--seed`. `--distribution` adds the spread the thresholds were set from. `--sections` prints the table below, with a row of the files no section covers, if any, and a row of the whole code. It reads text and builds nothing, so it runs in a second, and twice on the same tree it prints the same. Its test is `scripts/count-code.test.mjs`.

A comment line is a line that holds only a comment. A `//` inside a string is none, the command walks the file to tell them apart. Its limits stand at its top: the text of an element of JSX with an apostrophe or with `//` can mislead it, and it names a file whose braces do not close instead of counting it wrong. On 2026-12-05 it names none.

### The baseline of the eleven sections

Counted on 2026-12-05 with `node scripts/count-code.mjs --sections`, before any section was read. At the commit before it (`fd64038`) the lines agreed to the line with what the issues #174 to #183 had counted. Since then #158 was merged, which added to #174, #175, #178, #179 and #181 to #183, and #184 has grown by the count command itself and now counts its four build files.

| Issue | Files | Lines | In tests | Comment lines | Doc comments | Functions | Over: lines | Over: arguments | Over: depth | Files over |
|---|---|---|---|---|---|---|---|---|---|---|
| #174 | 22 | 11 333 | 4 593 | 753 | 579 | 421 | 9 | 5 | 1 | 5 |
| #175 | 29 | 12 041 | 4 886 | 728 | 557 | 469 | 14 | 12 | 8 | 6 |
| #176 | 18 | 12 201 | 5 797 | 841 | 495 | 316 | 23 | 14 | 4 | 6 |
| #177 | 28 | 14 516 | 6 814 | 909 | 659 | 428 | 18 | 15 | 2 | 7 |
| #178 | 21 | 8 451 | 3 517 | 505 | 388 | 286 | 13 | 13 | 4 | 2 |
| #179 | 32 | 10 681 | 2 061 | 655 | 595 | 335 | 15 | 6 | 1 | 4 |
| #180 | 77 | 7 902 | 1 334 | 681 | 306 | 658 | 10 | 11 | 0 | 1 |
| #181 | 35 | 4 995 | 636 | 347 | 182 | 401 | 18 | 1 | 0 | 1 |
| #182 | 31 | 4 948 | 396 | 347 | 178 | 406 | 14 | 1 | 0 | 1 |
| #183 | 20 | 4 107 | 668 | 235 | 134 | 325 | 11 | 1 | 0 | 1 |
| #184 | 17 | 6 167 | 217 | 383 | 272 | 204 | 15 | 6 | 3 | 3 |

A section is done when each of its four "over" numbers is 0 or every function and file behind it stands in its issue with its reason, and when its comment lines are only of the kinds that stay. The number of comment lines has no target: it falls by what goes.

### Before and after the eleven sections

Counted on 2026-12-07 by #185 with the count command as it stands, `SECTIONS` and `CODE_PATHS` of `scripts/count-code.mjs`: before at the commit `9733549`, the merge of #173, after at the end of #185. Before gives the baseline above to the number. "The whole code" is every file the rules hold for (`node scripts/count-code.mjs --sections`, its last row). `src-tauri/src/fixed.rs` and `src-tauri/src/catch_up.rs`, new since, count with #174 and #175, and the row of #184 holds the step of #185 with its test.

| Section | Files | Lines | In tests | Comment lines | Doc comments | Functions | Over: lines | Over: arguments | Over: depth | Files over |
|---|---|---|---|---|---|---|---|---|---|---|
| #174 | 22 → 39 | 11 333 → 11 851 | 4 593 → 4 546 | 753 → 790 | 579 → 676 | 421 → 488 | 9 → 0 | 5 → 1 | 1 → 0 | 5 → 0 |
| #175 | 29 → 41 | 12 041 → 12 696 | 4 886 → 4 847 | 728 → 787 | 557 → 670 | 469 → 575 | 14 → 5 | 12 → 7 | 8 → 1 | 6 → 1 |
| #176 | 18 → 38 | 12 201 → 12 951 | 5 797 → 5 649 | 841 → 699 | 495 → 609 | 316 → 443 | 23 → 7 | 14 → 10 | 4 → 0 | 6 → 1 |
| #177 | 28 → 43 | 14 516 → 15 423 | 6 814 → 6 751 | 909 → 947 | 659 → 792 | 428 → 512 | 18 → 7 | 15 → 11 | 2 → 0 | 7 → 2 |
| #178 | 21 → 29 | 8 451 → 9 117 | 3 517 → 3 481 | 505 → 525 | 388 → 424 | 286 → 376 | 13 → 2 | 13 → 10 | 4 → 0 | 2 → 0 |
| #179 | 32 → 46 | 10 681 → 11 321 | 2 061 → 2 039 | 655 → 605 | 595 → 538 | 335 → 422 | 15 → 5 | 6 → 5 | 1 → 1 | 4 → 0 |
| #180 | 77 → 91 | 7 902 → 8 199 | 1 334 → 1 317 | 681 → 575 | 306 → 289 | 658 → 706 | 10 → 0 | 11 → 5 | 0 → 0 | 1 → 0 |
| #181 | 35 → 45 | 4 995 → 5 446 | 636 → 630 | 347 → 373 | 182 → 263 | 401 → 498 | 18 → 0 | 1 → 1 | 0 → 0 | 1 → 0 |
| #182 | 31 → 38 | 4 948 → 5 397 | 396 → 396 | 347 → 364 | 178 → 254 | 406 → 502 | 14 → 0 | 1 → 1 | 0 → 0 | 1 → 0 |
| #183 | 20 → 35 | 4 107 → 4 602 | 668 → 667 | 235 → 236 | 134 → 168 | 325 → 397 | 11 → 0 | 1 → 1 | 0 → 0 | 1 → 0 |
| #184 | 17 → 39 | 6 167 → 6 751 | 217 → 271 | 383 → 500 | 272 → 404 | 204 → 310 | 15 → 0 | 6 → 0 | 3 → 0 | 3 → 0 |
| the whole code | 330 → 484 | 97 342 → 103 754 | 30 919 → 30 594 | 6 384 → 6 401 | 4 345 → 5 087 | 4 249 → 5 229 | 160 → 26 | 85 → 52 | 23 → 2 | 37 → 4 |

What the table shows:

- **Over a threshold**: 242 functions before, 79 after (160 → 26 by lines, 85 → 52 by arguments, 23 → 2 by depth), and 37 files → 4. Every one of the 79 and the 4 stands in "What stays over a threshold" below. Of the code outside tests only `builder` of `commands/mod.rs` stays over 60 lines, nothing deeper than 3 and no file over 600 lines; the rest are argument lists and tests.
- **Functions** 4 249 → 5 229 and **files** 330 → 484: the long functions and files were cut into named pieces.
- **Comment lines** 6 384 → 6 401, about the same in number but not in kind: the doc comments rose 4 345 → 5 087 and the other lines fell 2 039 → 1 314. What went is history, the numbers of issues, markers of steps and whats inside functions and tests; what came is the contract of a new piece and the head of a new file, as each section says under "Counted after".
- **Lines in tests** 30 919 → 30 594, with no test removed: the tests lost their comments of the kinds that go, and #185 added the 54 lines of its own test.


## What stays over a threshold

Every function and file of the code that stays over a threshold, each with its reason, taken from "Found" and "Counted after" of the issue of its section (#174 to #184) and gathered by #185 on 2026-12-07. The reasons are named there in full: **K-test** a test, a helper of the tests or an argument list the tests hand by place, which a section that changes no test does not cut; **K-reach** an argument list the commands or another section call, which a section reaches into only for a rename; **K-shape** what the window calls, whose shape `src/bindings.ts` keeps.

On 2026-12-07 #195 brought the count to what "How each is measured" says: the branches of a closure and of a function inside another are left out of its depth, and a `match` right after a bracket (`Ok(match x {`) is a branch, where the first letter of the head was lost. 265 functions count shallower and 10 deeper, none over its threshold; `no_command_runs_on_the_main_thread` counts 3 and its row went, so 78 functions and 4 files stay.

This list is the only way past the step "thresholds" of `node scripts/check.mjs` (`scripts/check-thresholds.mjs`). A row keeps a function by its file and its name and lets it be at most its count. A row that keeps nothing any more fails the step too, so the list stays true: a change that brings a function under its threshold removes its row. A new row needs its reason here and in the commit message.

| File | Function | Measure | Count | Reason |
|---|---|---|---|---|
| `src-tauri/src/account_months/tests.rs` | `statement` | arguments | 8 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#177) |
| `src-tauri/src/accounts/tests.rs` | `statement` | arguments | 7 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#177) |
| `src-tauri/src/archive/migrations.rs` | `the_kinds_of_accounts_keep_every_account_and_booking` | lines | 109 | K-test: a test that proves several things is cut only by an issue that may change tests (#175) |
| `src-tauri/src/balances/tests.rs` | `statement` | arguments | 8 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#177) |
| `src-tauri/src/categorize/rules.rs` | `rule_of` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#177) |
| `src-tauri/src/categorize/tests.rs` | the file | lines | 1 017 | K-test: the tests of one module stand in one file, and the section changed no test (#177) |
| `src-tauri/src/chat.rs` | `answer` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#178) |
| `src-tauri/src/chat.rs` | `answer_in` | arguments | 6 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#178) |
| `src-tauri/src/chat.rs` | `answer_watched` | arguments | 7 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#178) |
| `src-tauri/src/chat/kept.rs` | `add` | arguments | 6 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#178) |
| `src-tauri/src/checks/tests.rs` | `value` | arguments | 7 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#176) |
| `src-tauri/src/commands/breakdown/tests.rs` | `an_aufstellung_sums_its_months_to_the_cent_and_its_bookings_to_their_month` | lines | 114 | K-test: a test that proves several things is cut only by an issue that may change tests (#179) |
| `src-tauri/src/commands/chat.rs` | `ask_chat` | arguments | 6 | K-shape: the window calls it with these arguments, and `src/bindings.ts` keeps them (#179) |
| `src-tauri/src/commands/export.rs` | `tax_year_into` | arguments | 5 | K-reach: it hands on the arguments of `export::tax_year`, which the core keeps (#179) |
| `src-tauri/src/commands/hand.rs` | `create_hand_account` | arguments | 5 | K-shape: the window calls it with these arguments, and `src/bindings.ts` keeps them (#179) |
| `src-tauri/src/commands/mod.rs` | `builder` | lines | 162 | one list of the commands handed to one macro of `tauri-specta`, with no step that could carry a name (#179) |
| `src-tauri/src/commands/money.rs` | `list_booking_months` | arguments | 5 | K-shape: the window calls it with these arguments, and `src/bindings.ts` keeps them (#179) |
| `src-tauri/src/commands/money/tests.rs` | `a_figure_of_the_evaluations_opens_the_bookings_that_make_it_to_the_cent` | lines | 130 | K-test: a test that proves several things is cut only by an issue that may change tests (#179) |
| `src-tauri/src/commands/money/tests.rs` | `a_cell_of_category_by_month_and_a_part_of_a_week_open_the_bookings_that_make_them_to_the_cent` | lines | 105 | K-test: a test that proves several things is cut only by an issue that may change tests (#179) |
| `src-tauri/src/commands/money/tests.rs` | `the_head_of_a_month_is_the_sum_of_its_rows_and_the_days_sum_to_the_months_under_any_filter` | lines | 163 | K-test: a test that proves several things is cut only by an issue that may change tests (#179) |
| `src-tauri/src/commands/recurring.rs` | `not_recurring` | arguments | 5 | K-shape: the window calls it with these arguments, and `src/bindings.ts` keeps them (#179) |
| `src-tauri/src/corrections.rs` | `correct` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#176) |
| `src-tauri/src/corrections/tests.rs` | `value` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#176) |
| `src-tauri/src/dates/tests.rs` | `value` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#174) |
| `src-tauri/src/days/tests.rs` | `document` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#177) |
| `src-tauri/src/depot.rs` | `set_value` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#177) |
| `src-tauri/src/depot.rs` | `always` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#177) |
| `src-tauri/src/depot/tests.rs` | `paid` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#177) |
| `src-tauri/src/depot/tests.rs` | `the_balance_of_a_depot_is_its_last_value_and_the_deposits_after_it` | lines | 109 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src-tauri/src/depot/tests.rs` | `kuenftig_immer_moves_the_next_booking_of_the_payee_and_rueckgaengig_gives_it_back` | lines | 112 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src-tauri/src/documents.rs` | `import_bytes` | arguments | 7 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/documents.rs` | `import_paths` | arguments | 6 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/evaluations/tests.rs` | `booking` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#178) |
| `src-tauri/src/evaluations/tests.rs` | `a_transfer_for_an_invoice_someone_else_paid_counts_in_the_category_of_the_invoices_party` | lines | 105 | K-test: a test that proves several things is cut only by an issue that may change tests (#178) |
| `src-tauri/src/export.rs` | `tax_year` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#178) |
| `src-tauri/src/export/tests.rs` | `invoice` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#178) |
| `src-tauri/src/export/tests.rs` | `a_tax_year_goes_out_as_a_table_with_the_sums_of_the_view_and_every_file` | lines | 110 | K-test: a test that proves several things is cut only by an issue that may change tests (#178) |
| `src-tauri/src/hand.rs` | `create_account` | arguments | 6 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#177) |
| `src-tauri/src/hand/tests.rs` | `an_account_without_statements_is_removed_with_its_bookings_and_moves` | lines | 111 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src-tauri/src/hints/tests.rs` | `monthly` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#178) |
| `src-tauri/src/intake/stages.rs` | `process` | arguments | 6 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/intake/tests.rs` | the file | lines | 1 182 | K-test: the tests of one module stand in one file, and the section changed no test (#175) |
| `src-tauri/src/intake/tests.rs` | `without_ollama_a_job_waits_with_its_reason_and_goes_on_when_it_answers` | lines | 107 | K-test: a test that proves several things is cut only by an issue that may change tests (#175) |
| `src-tauri/src/invoices/tests.rs` | `an_invoice_is_paid_by_a_link_or_a_receipt_open_overdue_or_no_longer_expected` | lines | 116 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/joined/tests.rs` | `an_invoice_shows_its_receipt_its_order_its_booking_and_what_the_booking_stands_in` | lines | 111 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/links/tests.rs` | the file | lines | 1 852 | K-test: the tests of one module stand in one file, and the section changed no test (#176), and #188 moved its helpers to `links/test_rows.rs` |
| `src-tauri/src/links/tests.rs` | `the_one_booking_near_the_amount_that_names_the_sender_is_linked_and_two_are_asked` | lines | 147 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/links/tests.rs` | `the_nearer_of_two_invoices_takes_the_booking_and_a_balance_receipt_pairs_with_its_sellers_invoice` | lines | 126 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/mail/fake.rs` | `serve` | lines | 126 | K-test: the fake mail server of the tests answers every command in one loop, and the section changed no test but for a name it uses (#175) |
| `src-tauri/src/mail/fake.rs` | `serve` | depth | 5 | K-test: the same loop of the fake mail server (#175) |
| `src-tauri/src/mail/mod.rs` | `add` | arguments | 6 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/mail/mod.rs` | `test` | arguments | 5 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/mail/reader.rs` | `keep` | arguments | 5 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/mail/round.rs` | `read` | arguments | 7 | K-test: the tests call it with these arguments (#175) |
| `src-tauri/src/mail/round/tests.rs` | `a_round_takes_invoices_and_looks_at_every_mail_once` | lines | 105 | K-test: a test that proves several things is cut only by an issue that may change tests (#175) |
| `src-tauri/src/mail/round/tests.rs` | `paypal_is_read_by_code_once_and_amazon_tells_its_orders` | lines | 101 | K-test: a test that proves several things is cut only by an issue that may change tests (#175) |
| `src-tauri/src/moves/tests.rs` | the file | lines | 1 071 | K-test: the tests of one module stand in one file, and the section changed no test (#177) |
| `src-tauri/src/moves/tests.rs` | `booking` | arguments | 7 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#177) |
| `src-tauri/src/moves/tests.rs` | `money_from_the_owners_full_name_is_a_move_and_a_relatives_is_not` | lines | 101 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src-tauri/src/paid_by.rs` | `mark` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#176) |
| `src-tauri/src/paid_by/tests.rs` | `invoice` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#176) |
| `src-tauri/src/paid_by/tests.rs` | `transfer` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#176) |
| `src-tauri/src/paid_by/tests.rs` | `an_invoice_long_overdue_is_asked_about_with_the_right_transfers_first_and_never_decided_by_itself` | lines | 106 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/paid_outside/tests.rs` | `an_invoice_paid_from_an_account_without_statements_is_paid_and_counts_as_spending` | lines | 108 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/parties/categories.rs` | `choose_category` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#177) |
| `src-tauri/src/parties/tests.rs` | `parties_of_one_shop_read_before_are_merged_once_unless_the_owner_parted_them` | lines | 105 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src-tauri/src/payments/tests.rs` | `paypal` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#176) |
| `src-tauri/src/payments/tests.rs` | `a_receipt_of_another_gross_is_asked_about_and_once_paired_shares_one_booking` | lines | 106 | K-test: a test that proves several things is cut only by an issue that may change tests (#176) |
| `src-tauri/src/recurring.rs` | `reject` | arguments | 6 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#178) |
| `src-tauri/src/review/answers.rs` | `answer` | arguments | 5 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#176) |
| `src-tauri/src/review/answers.rs` | `store_owner` | arguments | 7 | K-reach and K-test: the commands or another section call it with these arguments, and so do its tests (#176) |
| `src-tauri/src/review/tests.rs` | `value` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#176) |
| `src-tauri/src/search/quick/tests.rs` | `booking` | arguments | 6 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#178) |
| `src-tauri/src/statements/tests.rs` | `two_pdf_statements_that_overlap_count_each_booking_once_the_newer_first` | lines | 104 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src-tauri/src/statements/tests.rs` | `a_statement_read_again_with_changed_bookings_keeps_the_owners_decisions` | lines | 105 | K-test: a test that proves several things is cut only by an issue that may change tests (#177) |
| `src/documents/pages.ts` | `wheelTurn` | arguments | 5 | K-test: its test hands it the arguments by place (#181) |
| `src/money/describe.ts` | `bookingFilter` | arguments | 9 | K-test: its test hands it the arguments by place (#182) |
| `src/taxes/steuern.test.ts` | `way` | arguments | 8 | K-test: a helper of the tests that builds a row takes its columns, and the tests hand them by place (#183) |
| `src/ui/tipLogic.ts` | `stackColumnTip` | arguments | 6 | K-test: its test hands it the arguments by place (#180) |
| `src/ui/tipLogic.ts` | `stackPartTip` | arguments | 6 | K-test: its test hands it the arguments by place (#180) |
| `src/ui/tipLogic.ts` | `cellTip` | arguments | 5 | K-test: its test hands it the arguments by place (#180) |
| `src/ui/tipLogic.ts` | `bridgeTip` | arguments | 5 | K-test: its test hands it the arguments by place (#180) |
| `src/ui/virtual.ts` | `windowOf` | arguments | 5 | K-test: its test hands it the arguments by place (#180) |

## The linters

Read on 2026-12-05 for the versions the repository pins: `clippy` 0.1.100 of Rust 1.100.0 through `cargo clippy --explain <lint>`, and `oxlint` 1.95.0 through `npx oxlint --rules` and the pages of oxc.rs. This is what #185 builds on.

| Tool | Lint | Holds | Set by | Default | State |
|---|---|---|---|---|---|
| clippy | `too_many_lines` | lines of a function | `too-many-lines-threshold` in `clippy.toml` | 100 | off today: `links::find` passes the check |
| clippy | `too_many_arguments` | arguments | `too-many-arguments-threshold` | 7 | on today: the two helpers with eight arguments carry an `allow` |
| clippy | `excessive_nesting` | depth of blocks | `excessive-nesting-threshold` | none | warns by default, but only once the threshold is set |
| clippy | `fn_params_excessive_bools` | F4 | `max-fn-params-bools`, 0 names every flag | 3 | pedantic, off |
| clippy | `cognitive_complexity` | nothing | | 25 | its own text says it is no measure and names the two lints above instead |
| oxlint | `max-lines-per-function` | lines of a function | `max`, `skipComments`, `skipBlankLines` | 50, both off | pedantic, off |
| oxlint | `max-params` | arguments | options not read | | style, off |
| oxlint | `max-depth` | depth | options not read | | pedantic, off |
| oxlint | `max-lines` | lines of a file | options not read | | pedantic, off |
| oxlint | `no-warning-comments` | a TODO | `terms`, `location` | "todo", "fixme", "xxx" | pedantic, off |

- A rule of oxlint with options is set in `.oxlintrc.json` as `"rule": ["error", { .. }]`, and `overrides` with `files` gives test files their own numbers. The repository has no `.oxlintrc.json` today, `npm run lint` runs the defaults.
- **Not confirmed:** the groups of `too_many_lines` and `too_many_arguments`, since `--explain` does not print a group and the page of the lints could not be read to its end. What is observed is in the table. Whether `too_many_lines` leaves out comments and empty lines as the count command does is not confirmed either. The options of `max-params`, `max-depth` and `max-lines` were not read.
- **No lint counts as the count command counts.** `excessive_nesting` counts every block, a closure and a `match` arm too, where the count command counts branches and loops. `clippy.toml` has one number per lint, with no second one for tests. Which holds each threshold stands below.
- No lint tells a needed comment from a needless one. The kinds are held by the reading and by the checklist.

**How the thresholds are held (#185, decided on the owner's behalf on 2026-12-07).** Each lint above was switched on once at the thresholds over the whole code and its findings held against those of the count command:

- `clippy` `too_many_lines` at 60 names 88 functions, 87 of them tests: `clippy.toml` has one number, so 62 tests under their threshold of 100 are named, and it counts from the body, not from the head (`builder` 159 where the count has 161).
- `clippy` `too_many_arguments` at 4 names 64 functions: it counts `self` (`depot.rs` `move_by`, `statements/mod.rs` `insert`) and holds the helpers of the tests to the number of the code.
- `clippy` `excessive_nesting` at 3 names 249 blocks: it counts every block, a closure and an arm too.
- `oxlint` `max-params` at 4, `max-lines-per-function` at 60 with `skipComments` and `skipBlankLines`, and `max-lines` at 600, with 5, 100 and 1 000 for `*.test.*` by `overrides`, name in the window and the scripts what the count names. `max-depth` at 3 names two functions the count holds at 3 (`checkPrivacy` of `scripts/check.mjs`, `checkViews` of `scripts/check-views.mjs`), since it counts an `if` without braces as a step.
- A lint is passed by an attribute or a comment beside the function, a second way past beside the list of this decision.

So the count command holds all four thresholds in both languages, by the step "thresholds" of the check, and "What stays over a threshold" is the one way past it. No lint was switched on for them: `clippy.toml` and the defaults of `oxlint` stay, and `too_many_arguments` stays on at its default of 7. The step is `scripts/check-thresholds.mjs`, its probe in `CODE_STEPS` of `scripts/check.mjs` plants a function of five arguments.

## Checklist for every change

Mandatory (`conventions.md`, "Code"). It is the self-review of every change to code, for the lines the change adds or touches.

- [ ] `node scripts/check-thresholds.mjs`, a step of the check, passes: nothing over a threshold that "What stays over a threshold" does not keep (a function of 60 lines, 4 arguments or depth 3, a file of 600 lines, for tests 100, 5, 3 and 1 000). What stays over gets its row there with its reason, and the reason in the commit message too.
- [ ] Every new comment is a why, a warning, a rule from outside, a contract or a note for a tool. None says what the code says.
- [ ] No history in a comment: no number of an issue, no date, no "since", "before" or "no longer", no who decided. A decision stands in `knowledge/`.
- [ ] A doc comment adds what the name and the types do not say, on a command too.
- [ ] A lint is switched off only with its reason where the tool reads it.
- [ ] Names say what they mean, and one word means one thing (N1 to N4).
- [ ] No flag argument, no sentinel for "none", no text for a closed set (F4, D1, D2).
- [ ] No error dropped without its why (E1).
- [ ] Nothing twice, no bare number with a meaning, nothing dead or commented out (S1 to S3).
- [ ] A new test proves one thing and its name says which (T1).
