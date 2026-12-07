# #182 Konten, Umsätze, Auswertungen and Start are clean

**Goal:** Every file of the views Konten, Umsätze, Auswertungen and Start keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173, #180

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src/money/`, `src/evaluations/`, `src/start/`.

Counted on 2026-12-05: 4 943 lines, 343 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

## Required

1. **Read first.** Every file of the section is read against every rule of `knowledge/decision-clean-code.md`. The findings are written into this issue under "Found" before a line is changed: the file, the rule, the place, in the words of the rule.
2. **Every finding is settled.** It is fixed, or it stays with its reason beside it in "Found". "Too much work" is no reason.
3. **Comments.** Every comment of the section is held against the kinds that stay. What a name can say moves into the name. A decision that stands only in a comment and in no `knowledge/decision-*.md` moves there before the comment goes. Code that is commented out goes.
4. **Nothing the app does changes.** No user-facing string, no query result, no stored value and no log line changes. A test changes only where a name it uses changed. No test is removed and no assertion is weakened.
5. **A fault is not fixed on the way.** Wrong behaviour found while reading becomes an issue of its own, cut by the `issue-writing` skill, and is named in "Found".
6. **A name that reaches out.** A rename that reaches into another section is made there too in the same change, and only the rename.

## How it is worked

- **One session of its own.** This issue is worked in a fresh session that holds nothing of another issue, on the model **Opus 5.5** (`claude-opus-5-5`). The rules are fixed by then, the files are smaller and the window holds no business rule (`knowledge/conventions.md`, "TypeScript"), so the strongest model is not needed.
- **Reading by subagents.** Step 1 of "Required" is done by subagents that only read (type `general-purpose`, model `sonnet`, since `Explore` reads excerpts and a file is to be read whole), run beside each other, each with the files of one module or folder of the section and at most about 3 000 lines. The brief of each holds the path of `knowledge/decision-clean-code.md`, its files, and the form of the answer: per finding the file, the line, the rule in the words of the decision and one sentence of what breaks it, and per comment that seems of a kind that goes its file and line. It says that nothing is to be changed.
- **The tests run once.** The owner on 2026-12-05: "Pro Session nur max. 1 mal die Tests laufen". The session runs the whole suite (`node scripts/check.mjs`, and with it `cargo test` and `npm test`) at most once, at the end, when the work is finished and read through. Before that it uses only the steps that run no tests: `cargo fmt --check`, `cargo clippy`, `npm run typecheck`, `npm run lint` and the checks of links, traceability and privacy. Where that one run is red, the session fixes what it names and confirms with the failing tests by name, never with the whole suite again, and the commit message says what ran. No subagent runs tests. The self-test of the check (`--self-test`) runs the steps many times, so only an issue that changes a step of the check runs it, and there it is that one run. This narrows the standing approval of `knowledge/conventions.md`, "Commits", for the issues of this block.
- **One writer.** Only the session itself changes files. No subagent edits, and no two subagents are given the same file.
- **A report is no proof.** The session opens the place of every finding a subagent names before it writes the finding into this issue, and drops what it cannot see there.
- **A second pair of eyes before the commit.** One subagent with a fresh context on the model of the session (`opus`) reads the finished `git diff` with one question: does anything the app does change, a string, a query, a stored value, a log line or an assertion. It gets the diff and requirement 4, not the story of the work. What it finds is settled before the check runs.

The models are an estimate of 2026-12-05 from the kind of the work, not a measurement. Where a newer model of the same tier exists, it takes the place.

## Found

Read on 2026-12-07 at the commit `f524690`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Four subagents read the files whole, each the files of one group of at most 3 000 lines (`Bookings.tsx` with the detail, the dialogs and `describe.ts`; the other files of `src/money/`; `src/evaluations/`; `src/start/`), and the session opened the places they named. What could not be seen at its place, or is no finding, was dropped: `evaluations/charts.tsx` as dead code (the showcase of #180 draws its charts from it), `ROW` and the 30 and 90 of `konten.ts` "said twice in a comment" (the comment is the contract of the constant), the `// failure:` notes on the line above their call (`scripts/check-errors.mjs` reads the lines above a call, `src/taxes/Taxes.tsx` does the same), `selected.category ?? null` as needless (`BookingRow.category` may be `undefined`), and the order of `nextSteps` as a rule that lives only in a comment (`steps.ts` is it, and its test holds it).

**Counted before** with `node scripts/count-code.mjs src/money src/evaluations src/start`: 31 files, 4 948 lines (396 in tests), 347 comment lines (178 of them doc comments), 261 comments, 406 functions, 49 of them in tests. Over a threshold: 14 functions by lines, 1 by arguments, none by depth, 1 file.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped. K-test, K-does, K-shape, K-core, K-look and K-prop mean what #180 says they mean, K-id and K-field what #181 says, K-reach what #179 says (settling it changes files of another section beyond a rename). Decided on the owner's behalf for this section: a big component is cut into hooks that its view calls in the order the hooks stood, and into pieces; a piece that stands in a branch beside another piece of the same element (a `Block` of Auswertungen at one place of the grid, a view of Start at one step) is called as a function, so React keeps the element as it did, and every effect that calls the core stays in a hook of the view it stood in, so the core is asked in the same order.

### The whole section

- Comments, in every file: the number of an issue in a comment and in a test name, history ("since #160", "as before", "they stopped where the line ended", "it reloaded the whole window"), the owner's word with its date and who decided (`Bookings.tsx` 652, `BookingDetail.tsx` 13), where a design came from (`docs/entwurf-layout/*.dc.html`, "as in the drafts", "the draft of M"), "(rule 1)", "(rule 9)", "(rule 13)" and the like without their file, a doc comment that repeats its name, a what above the line that says it, a doc comment on the wrong item (`describe.ts` 124 and 125, `konten.ts` 15, `Bookings.tsx` 127, two docs stacked on `History` of `Recurring.tsx` and on `bookingFilter`), the heads of `konten.ts`, `line.ts` and `recurrence.ts` that name their test or their caller, and in tests the steps of a test. → each goes or is cut to the part that stays: a why, a warning, a rule from outside, a contract, a `// failure:` note, the head of a file. Every decision that stood in a comment stands in a decision already, see "Decisions that stood in comments".
- Lint switched off with the reason on the line above (`HandDialogs.tsx` 100, 152, 283, 352, `KindDialog.tsx` 28). → fixed: the reason stands on the line after `--`
- N4, K-id: the prop or parameter `document` (`Bookings.tsx` 635, `BookingDetail.tsx` 89, `describe.ts` 22, `Timeline.tsx` 28, `Start.tsx` 198). → kept: K-id
- F7: the window reckons a share in percent (`Bookings.tsx` 597, `Overview.tsx` 159, 246), the change in percent and which way is better (`change`, `Overview.tsx` 48), the bookings of the chosen party among those loaded (`Bookings.tsx` 310), the sums of the running payments (`recurringSums`, `recurrence.ts` 17), the state of a payment from its text (`recurringState`, `recurrence.ts` 9), the state of a month of a payment (`statesOf`, `Overview.tsx` 165), the order of the running payments (161), the balance at the end of a month and of a week (137, 176), the accounts that agree and the months that lack (`Accounts.tsx` 184, 187, 217), when a booking is spending and a move is offered (`BookingDetail.tsx` 92, 164), the lowest balance ahead (`Timeline.tsx` 111, beside `StartDaysRow.lowestDay` the window never reads), the sum of a day's spending (218, 260), the waiting count, the problems and the orders without an invoice of Start (`Start.tsx` 70 to 78), and what an account by hand expects (`KindDialog.tsx` 65). → kept: K-core, named for #185
- D2: the state of a month (`Accounts.tsx` 20, 187, 494), `accountState(..).label === "stimmt"` (184, 238, 240, 244), the kind of a hint (`Recurring.tsx` 21), the direction of a category (`HandDialogs.tsx` 376, 400), the kind of an account (`HandDialogs.tsx` 15, `KindDialog.tsx` 8), the type of a file (`BookingDetail.tsx` 295, 326), the field of a payslip (`Pages.tsx` 72, `Overview.tsx` 348), the kind of a step of the bridge (`Overview.tsx` 290), the state of a document that came (`Start.tsx` 134, 213, `Timeline.tsx` 92), the key of a step read for its color (`Start.tsx` 134). → kept: K-shape, each is text in `src/bindings.ts` or a label `npm run check:views` reads (rule 11 of `knowledge/decision-views.md`)
- D1, K-field: "" for any period, direction, document, category and for "Wählen" (`Bookings.tsx` 44 to 78, `describe.ts` 22, 100), "none" for "Ohne Kategorie". → kept: K-field
- D1: a missing amount read as 0 (`Overview.tsx` 137, 140, 216, 331, 348, 464, `Timeline.tsx` 111, 135), "–" for a figure not loaded (`Start.tsx` 119 to 123). → kept: K-does, each shows so
- S1, K-reach: the names of the months beside those of `taxes/steuern.ts`, `documents/describe.ts`, `documents/Beside.tsx` and `chat/Breakdown.tsx`, a day as "dd.mm.yyyy" beside `civilDay` and `taxes/steuern.ts`. → kept: K-reach. Fixed inside the section: `day()` of `Accounts.tsx` and `Overview.tsx`, `split("-").reverse().join(".")` of `HandDialogs.tsx` 184 and `Start.tsx` 199, 200, 238 are `formatIsoDay`; the month lists of `Accounts.tsx`, `Timeline.tsx`, `Overview.tsx` and `derive.ts` are `monthName` and `monthsOf` of `period.ts` and the one list of `describe.ts`
- S1: a size measured by a `ResizeObserver` (`Bookings.tsx` 117, `Accounts.tsx` 35, `Overview.tsx` 60, `Start.tsx` 32). → fixed: `Accounts.tsx` and `Start.tsx` follow an element by one hook, `useBox` in `src/money/useBox.ts`. Kept in `Bookings.tsx` (now `useWidth` of `useBookings.ts`) and in `Fill` of `Overview.tsx`: each measures one value of a ref of its own, the width or the height, and an element followed by `useBox` would be measured one render later
- S1: the answer of a command loaded with a flag `current` (`Accounts.tsx` 97, 111, `BookingDetail.tsx` 54, `HandDialogs.tsx` 223, `KindDialog.tsx` 13, `Evaluations.tsx` 79, 115, `Pages.tsx` 18, `Start.tsx` 93). → kept: each resets other state of its own before or after, and `Accounts.tsx` 97 and 111 differ in their condition and their failure; one hook would take a flag (F4)
- S1: save, close and say on refusal, and the frame of a dialog with "Abbrechen" and a form (`HandDialogs.tsx` five times, `KindDialog.tsx`, `RenameAccount`). → fixed where alike: `FormDialog` (`src/money/FormDialog.tsx`) draws the frame of the five dialogs of `HandDialogs.tsx` with a form, `RenameAccount` and `AccountKind`; kept for `RemoveAccount`, which has no form and a button of its own kind (K-look). The answer of each save is still read in its own function, as `scripts/check-errors.mjs` reads it
- S1: a typed amount with its sign (`HandDialogs.tsx` 39, 160, 291) and the cents back into the field with their sign (148, 279). → fixed: `typedSignedCents` and `signedCentsText` in `hand.ts`, where `typedCents` and `centsText` stay as the tests and `taxes/` call them
- S1: the options of the categories (`Bookings.tsx` 401, 493, `BookingDetail.tsx` 149, `HandDialogs.tsx` 413). → fixed: `categoryOptions`
- S1: `${incoming ? "+" : ""}${amount}` (`Bookings.tsx` 329, `BookingDetail.tsx` 136, 279). → fixed: `signedAmount` in `describe.ts`
- S1: "Monat fehlt" or "Monate fehlen" (`Pages.tsx` 95, `Overview.tsx` 344), "Buchung" or "Buchungen" of a count (`Bookings.tsx` 501, 614). → fixed: `missingMonths`, `bookingsWord`
- S3, K-test: called only by tests: `bankLine` (`describe.ts` 10), `monthCount` and `lastMonths` of `period.ts` (`lastMonths` also by `keptMonths`), the field `day` of `reach` (`line.ts` 19), `CategoriesView` with its prop `step` (`settings/pages.test.tsx`). → kept: K-test; `CategoriesView` says it is the seam of that test
- S3: exported and read by nothing outside its file: `MONTH_COLUMN`, `FIELD_LEAST`, `ROW`, `HandBookingStart`, `DAY_LEAST`, `Placed`, `StartFacts`, `TimelineProps`, `MonthOf`, `PeriodWords`, `MONTH_LETTERS`, `Legend` and `Series` of `charts.tsx`. → fixed: no longer exported, but for `HandBookingStart`, which `BookingDetail.tsx` reads now for the literal it builds. The field `most` of `MONTH_COLUMN` is read by nothing and goes, its 760 px stands in `Bookings.tsx` 377, K-look. `removalGoes` exported for `hand.test.ts`. → kept: K-test
- T1 in the tests of the section: `describe.test.ts` 5, 17, 24, 36, 78, `hand.test.ts` 19, `konten.test.ts` 5, `loaded.test.ts` 7, `recurrence.test.ts` 7, `period.test.ts` 5, 16, 35, 46, `line.test.ts` 26, 53, 65, 80, `steps.test.ts` 7, 22, 40, 47. → kept: K-test. The number of an issue in a test name goes, which is a rename
- V1: helpers above the function that calls them (`Accounts.tsx` 19 to 47, `Overview.tsx` 48 to 105, `Evaluations.tsx` 18, 24, `Timeline.tsx` 36 to 57, constants below their caller in `Bookings.tsx` 580). → fixed in the files this issue reshapes; kept in `period.ts` and `line.ts`: their small helpers stand above a list of answers read by name

### `src/money/Bookings.tsx`

- M1: 694 lines of five reasons: the filters, the loading of the months, the choice, the list of months and the detail beside it, and the dialog of a name. → fixed: `Bookings.tsx` keeps the view, `useBookings.ts` the filters, the choice and the loading of the months, `BookingFilters.tsx` the head of the list, `BookingMonths.tsx` the months, `BookingSide.tsx` the detail and the several chosen, `RenameAccount.tsx` the dialog
- F1: `Bookings` (42) 487 lines. → fixed: named hooks and components, each under 60 lines
- F3: `bookingFilter` (`describe.ts` 22) 9 arguments. → kept: K-test, `describe.test.ts` hands them by place
- F4: `choose(row, value, forParty)` and `onCategory(value, forParty)` (213, `BookingDetail.tsx` 31). → fixed: the props `onCategory` and `onCategoryForParty`; one function inside `categoryActions` hands the flag on to `chooseCategory`, whose argument it is (K-shape). `large` of `PageOrMail`. → kept: K-prop
- N1, N2, N4: `setChosenHere` beside `setChosen` (65, 72), `anchor` a month beside `anchorRow` a booking (63, 68), `around` (100), `reveal` (101), `many` (78), `mods` (69), `shown` the months (61), `end` and `list` refs (52, 98). → fixed: `setChosenOnly`, `chooseOnly`, `newestMonth`, `pickAnchor`, `standAround`, `revealChosen`, `forSeveral`, `pickKeys`, `loaded`, `listEnd`, `listBox`
- S2: 200 ms of the search (110), 16 px of the gap (126), "400px 0px" (262), 64 px of the strip (429). → fixed: named. 340, 280 and 520 of `useColumn`. → kept: they are named by the keys of the call. `"760px"`, `5*16px`, `rows={12}`, `width={96}`, `DETAIL_WITH_PAGE - 32`. → kept: K-look
- S3: `filterNow(offset, limit?)` takes a `limit` no caller hands (131). → fixed: gone
- Comments: the head 18 to 23 (#48, #87, the drafts, "as before"), the docs of the props 28 to 39, "(#64)" 43, "(#59)" 54, the whats 60, 79, 81, "(#72)" 66, "(#130)" 70, "(#68)" 85, the what 106, 114, the comment on the wrong item 127, the doc 130, "(#131)" 133, 153, 175, 209, "(#59)" and "(#58)" 143, the what 193, the doc 220, "(#64)" 233, 249, 477, "(#87)" and "(#72)" 268, "(#151)" 284, 517, 547, the whats 292, 304, "(#107)" 378, the what 388, "(rule 14)" 444, "(#119, #124)" 555, the whats 579, 581, docs that repeat the name 594, 607, 634, the owner's word 652. → fixed

### `src/money/BookingDetail.tsx`

- F1: `BookingDetail` (16) 281 lines. → fixed: the head, the category, the actions, the booking by hand, the documents, the move, the year of the party and the statement as components, the calls of the core in `useBookingDetail`
- S1: four answers read alike: the command, its failure, then the detail again (`undoLink`, `takeBack`, `undoMove`, `afterMove`). → fixed: `reloadDetail` asks for the detail once, in `detailActions`; each of the three still reads the failure of its own command, as `scripts/check-errors.mjs` reads it (a helper that takes the call would hide the reading from it)
- F4: `needsNone(party, needs)` (91). → fixed: `needsNoDocument(needs)` and `partyNeedsNoDocument(needs)`
- D1: `detail.movement?.pair ?? 0` and `detail.statement?.document ?? 0` inside a branch where both are set (262, 301). → fixed: read from the narrowed value
- N1, N2: `page` a flag (40), `reload` that reloads nothing (70), the type `BookingDetail as Detail` beside the component of the same name, `Card`. → fixed: `pageShown`, `showDetail`. Kept: the type is the one of `src/bindings.ts` (K-shape), `Card` is the card of a document, local to the file
- Comments: the head 13 (#26 and the owner's word), "(#130)" 34, "(#59)" 36, 55, "(#68)" 43, the doc 74, "(#63)" 90, "(#107)" 123, the what 157, "(#171)" 163, "(#160)" 169, "(#102)" 308. → fixed

### `src/money/HandDialogs.tsx` and `KindDialog.tsx`

- F1: `CreateAccount` (19) 68 lines, `DepotValue` (142) 66, `HandBooking` (333) 82, `AccountKind` (8) 66. → fixed: `FormDialog` and named pieces
- F4: `byHand` of `OpeningBalance` (273). → kept: K-prop
- N2: `start` an opening and a booking to change, `shown` the categories of a direction. → fixed: `opening`, `ofDirection`. `removal` here an `AccountRemoval`, in `Bookings.tsx` a booking removed. → fixed: `undoRemoval` there
- Comments: the head 7 (#68, "since #160"), "(#130)" 11, "(#160)" 17, 140, "(#68, #160)" 88, "(#123)" 211, 219, "(#127)" 271, "(#130)" 350, 403, the doc 332, `KindDialog.tsx` "(#159)" 5. → fixed

### `src/money/describe.ts`, `hand.ts`, `loaded.ts`, `konten.ts`, `recurrence.ts`

- F4: `amountText(cents, incoming = cents > 0)` called with `false` (`Accounts.tsx` 260, `Recurring.tsx` 46, 48). → kept: K-test, `describe.test.ts` hands it. `moneyPath(.., bookings, ..)`. → kept: K-reach, `src/pathOf.ts` of #180 calls it
- N2: `MONTHS` the names of months (`Accounts.tsx` 19) and the months of a step (`konten.ts` 6). → fixed: `MONTHS_OF_STEP`
- Comments: `describe.ts` docs that repeat the name 9, 15, 37, 53, 103, 132, "(rule 13)" 58, "(#64)" 21, 77, "(#63)" 110, the two on the wrong item 124, 125; `hand.ts` "(#68)" 1; `loaded.ts` "(#87)" 1 and the what; `konten.ts` "(#91)" 1, 5, the doc on the wrong item 15, the doc 7; `recurrence.ts` "(#52, Recurring.tsx)" 1, "rule 11 with #52" and "(#39)" 6. → fixed

### `src/money/Accounts.tsx`

- F1: `Accounts` (49) 401 lines. → fixed: `useAccounts` with the calls of the core in their order, the bar, the empty state and the five blocks (the accounts, the statements, what is missing, why, the moves) as components
- S1: the class of the columns of the table twice (325, 340), "Auszug fehlt" or "weicht von der Bank ab" three times (372 to 376). → fixed: `TABLE_COLUMNS`, `lackWords`. `HAIRLINE` written out again (258). → kept: K-look, the button writes `relative` first and its classes in another order, which the change of strings would show. The failure of three answers chained (91). → kept: `scripts/check-errors.mjs` reads each answer by its `.error`, and `firstFailure` would hide them from it
- S2: 420 and 300 px beside the fields (74), 32 px of the head of the table (189). → fixed: named. `min-h-[37.5px]`, `text-[30px]`. → kept: K-look
- N1, N4: `day()` hides the field `day` (25), `useHeight` gives the width too (35), `rows` the geometry of the table beside `row` the months of an account (189, 215). → fixed: `formatIsoDay`, `useBox`, `tableFit`. `y` of the fine line (472). → kept: the height of a point in the box of the line, a coordinate
- D1: `STATE_WORDS.none` "" and `||` (20, 489). → kept: K-does, "kein Auszug" stands for "none" and for a state unknown alike
- Comments: the head 12 (#48, #91, the drafts), "(#107)" 29, the doc 34, "(#132)" and "(#151)" 65, "(rule 19)" 132, "as before" 222, the what 237, "(#159)" 273, "(#123)" 279, "(#160)" 300, "(#91, rule 1)" 437, the doc 466. → fixed

### `src/money/Recurring.tsx` and `Categories.tsx`

- F1: `RecurringPage` (10) 121 lines, `CategoriesPage` (14) 63. → fixed: the sum, the list, the payment and the hill of `Recurring.tsx` as components; `useCategories` holds the list and what the core refused
- N1: `key` an identity of a payment (28). → fixed: `paymentKey`. `failure`, `error` and `unread` of `Categories.tsx`. → kept: three things, the refusal of an action (`error` of type `Refusal`, handed on as `failure` of one editor) and the list not read
- D1: `writeLayout(.., null)` for the default (`Recurring.tsx` 129, `Bookings.tsx` 565). → kept: the contract of `writeLayout` of #180
- D2, F7: `selected.perYearText.replace("-", "")` (93). → kept: K-core, the core gives the sum of a year with its sign
- Comments: the head 7 (#52, #34), "(#101)" 38, the what 44, "(#124)" 120, the two docs on `History` 146; `Categories.tsx` the head 7 (#25, #49, #165, #164), the docs 19, 21, 95, 149, the what 47, 195, "(rule 18)" 190. → fixed

### `src/evaluations/`

- F1: `Overview` (`Overview.tsx` 107) 356 lines, `Evaluations` (`Evaluations.tsx` 28) 166, `SalaryPage` (`Pages.tsx` 13) 88. → fixed: the reckoning of the figures, of "Wofür", of the recurring payments and of the lines of the balance as named functions, every block as a function the grid calls in its order; `useYears`, `useSpan` and `useOverviewData` (with the balance of five years) in `Evaluations.tsx`, the bar as `PeriodBar`; the row of a month of `SalaryPage` as `SalaryMonth`, its loading as `useSalary`
- F3: `openCategory` 5 arguments (`Overview.tsx` 128). → fixed: the two days are one range
- F4: `change(now, before, upIsGood)` (48). → kept: K-core. `toggle` of `HintsPage` dismisses and undoes by a flag (`Pages.tsx` 115). → fixed: `dismiss` and `undismiss`. `turn` and `choose` keep the choice and store it (`Evaluations.tsx` 68, 72). → fixed: `keepSpanOn`, `keepMonths`
- S1: `today()` (`Evaluations.tsx` 18) a copy of `localDay`, `lastDayOf` (24) beside the end of a month in `monthsOf`, the Sundays of a line twice (`Overview.tsx` 176, 477), the points of a line of the balance twice (327, 337), "a label under every n-th" four times (132, 327, 337, 478), the class of a row of a list twice (243, 310), the head of a table twice (230, 450), `salaryMonthLabel` beside `monthName`. → fixed: `localDay`, `lastDay` of `period.ts`, `isWeekEnd`, `balancePoints`, `everyNth`, `ROW_BUTTON`, `TABLE_HEAD`; `salaryMonthLabel` gives `monthName` and keeps its name for `derive.test.ts` (K-test)
- S2: the room of a chart under its title and legend (`height - 52`, `- 34`, `- 60`, `- 30`), `height > 60`, the last 12 months of a payment (164), 12, 8 and 4 parties (179, 180), 5 payments and 3 hints at S (162, 181), 4 years (452). → fixed: named. Sizes in classes, `width={72}`. → kept: K-look
- N1, N2, N4: `months` the places of the months (135), `f` (138), the parameter `words` hides the words of the period (123), `parts` of `period.ts` beside the parts of a stack, `hintBookings` (`Evaluations.tsx` 168), `failed` and `failure` of `HintsPage`, `bar`. → fixed: `monthPlaces`, `figureRow`, `label`, `yearAndMonth`, `openHint`, `loadFailure` and `dismissFailure`, `PeriodBar`. `row` the period beside `row` of a salary. → kept: each is the row of its command in `src/bindings.ts`, one per file
- D1: `party: part.id ?? 0` after a filter on `id !== null` (310). → kept: K-shape, the filter does not narrow the type `PeriodRow` gives. `SalaryPage` `undefined` while loading, `null` from the core for no payslip. → kept: K-shape
- D2: the names of the grid areas as text in `LAYOUT` and in `Block` (100). → kept: K-look, they are `grid-template-areas` of CSS
- S3: `export { euros }` of `charts.tsx`. → kept: K-reach, the showcase of #180 imports it there
- Comments: `Evaluations.tsx` "(#38)", "(#112)", "(#86, ..)", "(#65)" 10, "(#59)" 14, the docs 17, 23, "(#135)", "(#151)" and history 50, "(#62)" 58, "(#106)" 127; `Overview.tsx` the head 1 to 6 (#86, the drafts, "since #112", #84), "(#112)" 26, the doc on `LAYOUT` 99, the doc on the wrong item 112, the what 131, 134, 148; `Pages.tsx` "(#65)", "(#112)" 7, "(FA-42)" and "once" 10 (the text stands in three places); `charts.tsx` "(#37, #38)" 1, the docs 22, 103, 135; `period.ts` "(#112)" 1, the docs that repeat the name 24, 29, 91, 103, the where 55; `derive.ts` "(#65)" 1; `period.test.ts` "(#112)" 4; `derive.test.ts` "(#65)" 4. → fixed. `period.test.ts` 11, 21 and 50. → kept: each is the reckoning behind the expected value, which question 5 of the decision keeps

### `src/start/`

- F1: `Start` (`Start.tsx` 20) 255 lines, `Timeline` (`Timeline.tsx` 59) 208. → fixed: `useStartFacts` and `useStartDays` with the calls of the core in their order and `useBox`, "Als Nächstes" at S and from M on, the band of today, the line and the list of the days at S as functions the three layouts call, the groups of what is expected as `expectedGroups`; the days of the line (`daysOfLine`), its paths (`LinePaths`), its words (`wordsOf`), a lane (`Lane`), the lane of spending (`SpendingLane`) and the band of the months (`MonthBand`) of `Timeline.tsx`
- S1: the dot of an entry without a row twice (`Timeline.tsx` 186, 190), `row === null || row === undefined` three times (171, 181, 188), the sum of a day's spending twice (218, 260), the height of a row of a lane twice (163, 202), the 64 px beside the chart three times (`Timeline.tsx` 222, 254, `Start.tsx` 40), the button of a step twice (`Start.tsx` 138, 155), the shape of a row of the list without a name (`Start.tsx` 225). → fixed: `entryDot`, `spendingOf`, `ROW_PX`, `CHART_GUTTER_PX`, `StepButton`, `DayRow`
- N4: `dayWidth` in px and `dayW` a share (`Timeline.tsx` 106, 154), `expected` a day and a path (83, 126), `booked` a path beside `data.booked`, `today` a place beside `data.today`, `ahead` days beside `Day.ahead`, `span` a function beside `Day.span`. → fixed: `dayPx` (the share stands in its one place), `expectedPath`, `bookedPath`, `todayAt`, `daysAhead`, `spanOf`. `weekend` → `isWeekend`. `old` (`Start.tsx` 117) → `balanceIsOld`
- F4: `reach(.., wide, ..)` (`line.ts` 8), `onDocument(.., waiting)`, `onMore(.., expected)`, `strong` of `Mark`. → kept: K-test for `reach`, K-prop for `Mark`; the two of the props say what a document and a day are, which Start reads to lead on (K-shape of `CameInRow` and of a day ahead)
- S2: the 7 days of "Abgelegt in 7 Tagen" (`Start.tsx` 81), `86_400_000` (`Timeline.tsx` 56), 6 days and 6.6 px a letter (161), 16 and 6 labels (274), 0.15 and 0.75 (286), 108, 84, 8, 26 and 24 (36 to 39). → fixed: named. 260, 420 and 1100 px in classes. → kept: K-look
- D2: the lanes as text in `lanesAt` (`Timeline.tsx` 36). → fixed: `LaneName` is a type
- S3: `lanesAt` asked twice. → fixed: once
- Comments: `Start.tsx` the head 10 (#40, FA-43, #89, the drafts, #172), "(#95)" 17, "(#89)" 28, the draft of M 41, "(#59)" 56, "(#133)" 107, the what and history 113 to 116, "(#95)" 175, the whats 208, 217; `Timeline.tsx` the head 1 (#89, the drafts, #172), the docs 14, 26, 283, "(#95)" 30, 41, 167, "(#141)" and history 116, the whats 101, 121, 160, 164, 189, 204, 232, 246; `line.ts` "(#89)" and its test 1, "(#95)" 43, "(#172)" 56, 74, the doc 22, 51; `steps.ts` "(#40, FA-43)" 1, "(#76)" 19, "(#63)" 26, "(#59)" 29, the doc 52; the test names of `line.test.ts` and `steps.test.ts` with their numbers. → fixed. `line.test.ts` 43. → kept: the reckoning behind the expected value

### Counted after

With `node scripts/count-code.mjs src/money src/evaluations src/start`, on 2026-12-07: 38 files, 5 397 lines (396 in tests), 364 comment lines (254 of them doc comments), 267 comments, 502 functions, 49 of them in tests. Before: 31 files, 4 948 lines, 347 comment lines, 261 comments, 406 functions.

Over a threshold is 1 function and no file, listed above as kept: `bookingFilter` (9 arguments), whose test hands its arguments by place (K-test). No function is over 60 lines and none is deeper than 3. `Bookings` (487 lines), `Accounts` (401), `Overview` (356), `BookingDetail` (281), `Start` (255) and `Timeline` (208) are each cut into pieces under 60 lines, and `Bookings.tsx` went from 694 lines to 242 with six new files beside it (`useBookings.ts`, `BookingFilters.tsx`, `BookingMonths.tsx`, `BookingSide.tsx`, `RenameAccount.tsx`, `FormDialog.tsx`) and `useBox.ts` for Konten and Start.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them: 343 before, 363 after. Those of the code rose from 338 to 358, those of the tests stayed 5. The comments that went are the numbers of issues, history, the owner's word, the drafts, what a line says and the docs that repeated a name; what rose are the heads and contracts of the eight new files and of the hooks and pieces, the constants that carry a number with its unit, and the line comments of the long components that became doc comments on the pieces they describe. A comment that only named a new piece was taken out again before the count.

| Place | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `src/money/` | 179 | 184 | 1 | 1 | 2 677 | 2 931 |
| `src/evaluations/` | 78 | 86 | 3 | 3 | 1 151 | 1 259 |
| `src/start/` | 81 | 88 | 1 | 1 | 724 | 811 |

**The sample.** `node scripts/count-code.mjs src/money src/evaluations src/start --sample 30 --seed 182` drew 30 of the comments that stayed. Each was read: 21 say a contract (a unit, a format, what `null` means, what a prop holds, what stands at which step), 7 a why (a detail chosen before, a filter that loads, the days back that give way, the time zone, the fold of the filters), 1 heads a file and 1 is a `// failure:` note. None carries a number of an issue, a date or history, and none says only what its line says.

**The tests.** 43 tests and 17 groups, 60 names of `describe` and `it` before and after, compared by a script: 19 names lost the number of an issue, the others are the same. 154 calls of `expect` before and after. The test files changed only in those names.

**The strings.** Every text between quotation marks of the section outside its tests was compared before and after by a script, white space folded. No German text a view shows changed. What differs: the paths of imports; the names of the months, written once now (`MONTH_NAMES` of `money/describe.ts`, `monthName`, `monthsOf` and `shortMonth` of `period.ts`); a day as `formatIsoDay` where it was `split("-").reverse().join(".")`; texts drawn once now: "Buchung" and "Buchungen" in `bookingsWord`, "Monat fehlt" and "Monate fehlen" in `missingMonths`, "Abbrechen", `"primary"` and the form of five dialogs in `FormDialog` (whose buttons "Anlegen", "Sichern", "Umbenennen" and "Umbuchen" stand as props now, no longer as children), the sign of an amount in `signedAmount`, `signedCentsText` and `typedSignedCents`, the button of a step in `StepButton`, the mark of an entry in `entryDot`; the classes `ROW_BUTTON`, `TABLE_HEAD` and `TABLE_COLUMNS` drawn once, the last one joined by `cn` into the same string as before; and the names of locals inside a template.

**`src/bindings.ts`** is unchanged.

**The second reader** (one subagent on Opus 5.5 with a fresh context, the diff, the old files from git and requirement 4) compared every old function and component with its new place: texts, classes, markup and its order, props, state kept or reset, effects, their dependencies and their order across the new hooks, the order of the calls of the core and their arguments, the keys of the stored layout and the tests. It found nothing the app does changed, and named five deviations no use can reach, settled as kept: the flags of open dialogs (`removing`, `kindOpen`, `valuing`, `taxing`, `moving`, `editing`) and the shown page of a statement live in the piece that holds their button now, so they would reset where that piece goes, but each flag is set back by its dialog before it closes, and a booking keeps its statement while its detail stands; a day, a month of a payslip and the months of the five years are named by the functions of `period.ts` and `formatIsoDay`, which give the same for every day and month the core hands; and the amount of a booking is one text node where it was two, with the same text.

**The check of the views** (`npm run check:views`, which runs no test, here with the Chromium of the container and `--no-sandbox`, since the container runs as root, each run on a clean worktree of its commit): on `main` (`f524690`) 4 findings, on the branch (`5fa8abf`, the code as it stands; the commits after it change comments and issues only) the same 4 and no more: Konten and the page "Gehalt" of Auswertungen run out sideways at 960 × 600 by 34 and 20 px, in light and dark (#193). Every other probe passed as on `main`: the months of Umsätze side by side and the 306 bookings at the end of the list, a month of 400 bookings, the 19 marks of the charts of Auswertungen with their tips, the lanes of Start, and the choice kept in Umsätze, Wiederkehrend and Auswertungen while the window is dragged. **The look itself is UNVERIFIED**: no picture of the window was looked at.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-07, as root in a container, on the commit with the code and the issues as they stand): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, a test of #175's section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container. Before that run only the steps without tests ran: `npm run typecheck`, `npm run lint`, `node scripts/check-errors.mjs`, `node scripts/check-readme.mjs`, the count command, `cargo clippy`, `cargo test --no-run` (it builds and runs nothing) and `npm run check:views`.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says: `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read and held against the decision `CLAUDE.md` routes its topic to. Each stands in a decision already, so the comments lose their history and keep at most their why:

- "Konto umbenennen …" the name only (`Bookings.tsx` 652, decided by Fable 5.2 for the owner): `knowledge/decision-statements.md`, "Konto umbenennen …", and `knowledge/decision-views.md`
- What an opened booking shows (`BookingDetail.tsx` 13, the owner's word of 2026-11-26): `knowledge/decision-views.md`, "What a booking shows when it is opened"
- A choice of the owner wins over the jump's (`Bookings.tsx` 133): `knowledge/decision-views.md`, "Umsätze keeps its months and filters together"
- Umsätze, Konten, Start and Auswertungen in four steps (the heads of `Bookings.tsx`, `Accounts.tsx`, `Start.tsx`, `Timeline.tsx`, `Overview.tsx`): `knowledge/decision-views.md` and `knowledge/decision-evaluations.md`, "The four steps of Auswertungen"
- Kategorien a list with its editor, no figure beside it (`Categories.tsx` 7, "as the owner chose in #164"): `knowledge/decision-views.md`, "Einstellungen in four steps"
- "Ist keine" stays (`Recurring.tsx` 9): `knowledge/decision-recurring.md`
- The choice of the period stays on the computer, the year while the app runs (`Evaluations.tsx` 58): `knowledge/decision-evaluations.md`, "Years and periods"
- An account by hand expects no statement (`KindDialog.tsx` 65), an opening of an account by hand at the start of its day (`HandDialogs.tsx` 271), a depot (`Accounts.tsx` 300), "Konto entfernen …" (279): `knowledge/decision-statements.md`
- The hill of a detail (`Bookings.tsx` 555, `Recurring.tsx` 120): rule 25 of `knowledge/decision-views.md`; money in with "+" (rule 13), the state words (rule 11), the empty state (rule 14), the answer where it was asked (rule 19), one short input (rule 18): the rules of `knowledge/decision-views.md`
- Start reckons to the salary, expects in spans and reloads on an intake event (`Start.tsx` 107, 113): `knowledge/decision-views.md`, "Start reckons to the salary from what is known" and "Start expects in spans"
- "Keine Finanz- oder Anlageberatung" (`Pages.tsx` 10, FA-42): `knowledge/decision-hints.md`

### Faults named, not fixed

- Konten and the page "Gehalt" run out sideways at 960 × 600 by 34 and 20 px, in light and dark, as `npm run check:views` names them on `main` and on this branch alike. → #193

None other was found that the app does wrong. The lowest balance ahead reckoned by the window beside the one of the core (`Timeline.tsx` 111) shows the same day, since both take the lowest expected balance of the days the line shows; it is named for #185.

### Named for #185

Kept here by K-core and K-shape, for the issue that reads the window and the commands together: the shares and changes in percent of Umsätze and Auswertungen and which way is better, the sums and the states of the recurring payments, the state of a month of a payment, the balance at the end of a month and a week, the accounts that agree and the months that lack, when a booking is spending, the lowest balance of the line of Start beside `lowestDay` of the core, the counts of Start, what an account by hand expects, and the states, kinds, directions, types of file and fields of a payslip as text.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` is unchanged.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Here it passed but for the one test root cannot pass, which passed by its name as another user ("Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #183 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #183 in a fresh session on the model that issue names.
4. **Where the chain stops.** #183 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #183 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #177, #178, #179, #180, #181, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
