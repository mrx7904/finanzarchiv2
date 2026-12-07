# #181 Dokumente and Prüfen are clean

**Goal:** Every file of the views Dokumente and Prüfen keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173, #180

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src/documents/`, `src/review/`, `src/joined/`, `src/export/`.

Counted on 2026-12-05: 4 958 lines, 339 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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

Read on 2026-12-07 at the commit `5fea238`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Three subagents read the files whole, each the files of one group of at most 3 000 lines (`Documents.tsx` with the page, its tools and the blocks beside it; the other files of `src/documents/`; `src/review/`, `src/joined/` and `src/export/`), and the session opened the places they named. What could not be seen at its place was dropped: a nested ternary of `toQuestion` that "could set no failure" (both answers are read before it, one of them failed), "the date flip of `Picture.tsx` belongs into `decision-search.md`" (that decision names the date a list writes, `civilDay` already does it), and the calls without `// failure:` in `Together.tsx`, `Review.tsx` and `useExport.tsx` (each reads its failure, `node scripts/check-errors.mjs` passes on them).

**Counted before** with `node scripts/count-code.mjs` on the section: 35 files, 4 995 lines (636 in tests), 347 comment lines (182 of them doc comments), 401 functions, 70 of them in tests. Over a threshold: 18 functions by lines, 1 by arguments, none by depth, 1 file.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped. K-test, K-does, K-shape, K-core, K-look and K-prop mean what #180 says they mean, K-reach what #179 says (settling it changes files of another section beyond a rename). Two are new, decided on the owner's behalf:

- **K-id**: a prop or a parameter `document` that holds the number of a document hides the global `document` (N4). The core names that number `document` in every type the window reads (`SearchHit.document`, `ReviewQuestion.document`, `joinedOf(document, ..)`), so another name in the window alone would give one thing two words (N2). Where a file of the section reads the global, it writes `window.document`.
- **K-field**: the value of a `SelectField` or a `TextField` is text, and "" is the value of its first option ("Jede Art", "Jeder Zustand", "Jede Zeit", "Feld wählen", "Person wählen") or of an empty field (D1). The field of the design system takes and gives text.

### The whole section

- Comments, in every file: the number of an issue in a comment and in a test name, history ("since #165", "no longer counted", "it stood set and opened by itself", "as in 0.7.0"), the owner's word and a date, a doc comment that repeats its name, a what above the line that says it, a doc comment on the wrong item (`RowsProps` for `DocumentRows`, the prop `onQuestion` above `Filing`, a second doc stacked on `PageImage`), where a design came from (`docs/entwurf-layout/Dok*.dc.html`, "the drafts Dok1440, Dok4K and Dok5K"), "(rule 13)" without its file, where test data come from (`csvTable.test.ts` 5), and in tests the steps of a test. → each goes or is cut to the part that stays: a why, a warning, a rule from outside (the gesture events of WebKit), a contract, a `// failure:` note. Decisions that stood in comments alone are listed below.
- N4, K-id: the prop or parameter `document` in `Documents.tsx`, `PageView.tsx`, `PageImage.tsx`, `Beside.tsx`, `MailText.tsx`, `pageCache.ts`, `StatementTable.tsx`, `Filing.tsx`, `PaidByDialog.tsx`, `Several.tsx`, `Orders.tsx`, `Together.tsx`, `keys.ts` (`reviewPath`). → kept: K-id
- F7: the window judges the tone and the word of a row and an order (`rowState`, `rowMark`, `hasState`, `countsLine`, `orderState`, `orderCountsLine`, `ordersLine` of `describe.ts`), what goes and stays when a document is deleted (`deleteConsequences`, `Values` in `Documents.tsx` 1048), when "Von jemand anderem bezahlt …" is offered (`Documents.tsx` 841), the order of "Der Reihe nach prüfen" (`inSequence`, `keys.ts` 43) and the question that comes next (`Review.tsx` 154, 208). → kept: K-core, named for #185
- D2: the kind, the state, the payment and the type of a file of a document as text (`describe.ts`, `Documents.tsx` 226, 346, 841, `MailText.tsx` 44), the key of a question in Prüfen (`Review.tsx` 169, 194 to 206), the status of an export (`useExport.tsx` 22), `value.source as ValueSource` (`Documents.tsx` 864). → kept: K-shape, each is text in `src/bindings.ts`. Fixed where the window reads the spellings in more than one place: the key of a question is read once, by `answerKind` in `src/review/keys.ts`, into a closed type
- S1, K-reach: a civil day as "dd.mm.yyyy" both by `civilDay` here and by `formatIsoDay` of `src/money/describe.ts`, the names of the months (`Beside.tsx` 9 beside `chat/Breakdown.tsx`, `evaluations/Overview.tsx`, `evaluations/period.ts`), `addButton`, the loading of a list and "Entfernen" of `Folders.tsx` and `Mailboxes.tsx` beside `money/Categories.tsx`. → kept: K-reach. Fixed inside the section: `day.split("-").reverse().join(".")` (`Documents.tsx` 923, `Picture.tsx` 31) is `civilDay`
- S1: the fold of a search in `marked` (`describe.ts` 350) beside `ui/search.ts`. → kept: K-does, as #180 kept the fold of `chooseLogic.ts`
- S1: a size measured by a `ResizeObserver` (`Documents.tsx` 135, `PageView.tsx` 34, `PageImage.tsx` 29), the answer of a command loaded with a flag `current` (`Documents.tsx` 771, `Beside.tsx` 46 and 142, `MailText.tsx` 12, `Together.tsx` 30, `PaidByDialog.tsx` 32, `StatementTable.tsx` 149, `Filing.tsx` 14). → kept where they differ: one measures the box with its padding and two without it, rounded, and each loading resets other state of its own (the failure, "Warum?", the person and the ticks, a retry). Fixed where two are the same: `SenderBlock` and `TextBlock` of `Beside.tsx` load by one hook
- S3, K-test: called only by tests: `ordersLine`, `stateLabel`, `textStateLabel` (`describe.ts`), `markRect` (`pages.ts` 61), `nothingPicked` (`pick.ts` 6), `lineWords` (`layout.ts` 44), `forgetPages` and `source` (`pageCache.ts`). → kept: K-test. Exported and read by nothing outside their file: `ZOOMS`, `PINCH_STEP`, `WheelState`, `PageTools`, `tickedFirst`, `Paid`, `NAME_LEAST`, `FOLD`, `ReviewPlace`, `ReviewAction`, `PictureProps`, `TogetherShape`. → fixed: no longer exported, but for `WheelState`, which `useReader.ts` reads now
- T1 and T2 in the tests of the section: `describe.test.ts` 33, 56, 77, 83, 104, 152, 192, `pick.test.ts` 10, `pages.test.ts` 12, `scroll.test.ts` 16, 24, 52, `stands-still.test.ts` 44 (a real second), 57, 79, `PageOrMail.test.tsx` 9, 18, `keys.test.ts` 7, 17, 26, `picture.test.tsx` 14, 21, the helpers `card` and `line` of `layout.test.ts` and `picture.test.tsx`, `requestWidth` asserted in two files. → kept: K-test. The number of an issue in a test name goes, which is a rename
- V1: helpers above the function that calls them (`PageView.tsx` `useReader`, `PaidByDialog.tsx` `tickedFirst`, `Picture.tsx` `CardBox` and `Why`, `Review.tsx` `markStyle`, `describe.ts`). → fixed in the files this issue reshapes, kept in `describe.ts`: its functions are a list of answers of one kind, read by name

### `src/documents/Documents.tsx`

- M1: 1 101 lines of four reasons: the list with its filters, the rows of the list and the table, the values of a document with five dialogs, and the dialog of a name. → fixed: `Documents.tsx` keeps the view, `useDocuments.ts` the state of the list, the filters, the choice and the search, `DocumentsBar.tsx` the bar and the states without rows, `Filters.tsx` the fields of the list, `DocumentRows.tsx` the rows and the table, `PageColumn.tsx` the page and the two pages of XL, `Values.tsx` the values, `ValueDialogs.tsx` the dialogs of a document, and the blocks of M on stand in `Beside.tsx` with the others
- F1: `Documents` (52) 374 lines, `DocumentRows` (540) 83, `Values` (689) 351. → fixed: named hooks and components, each under 60 lines. The effects keep their order, and every effect that calls the core stays in the component that called it, so the core is asked in the same order
- F4: `markOutside(on: boolean)` (809). → fixed: `markPaidOutside` and `undoPaidOutside`. `edit(field, name, amount, value)` with a flag among four. → fixed: the field is one object. `states`, `right` of `DocumentRows`, `TableRow` and `HeadCell`. → kept: K-prop
- S1: `setRevision` with `onChanged` six times (731, 741, 751, 803, 817, 1003), `setChosen(null)` with `reload` three times (374, 388, 452), `onJump ? onJump(..) : setChosen(..)` three times (392, 398, 430), `setChosen` and `choose` near copies (156, 163), the two blocks "Bezahlt von" and "Bezahlt über ein Konto ohne Auszüge" (932, 951), the close of the dialog of deleting three times (1011, 1019, 1035), the type of a marked place six times (129, 131, 480, 487, 679, 681). → fixed: one function, component or type each
- S1: `["invoice", "receipt", "statement", "payslip", "other"]` (266) beside `KINDS` of `Beside.tsx` 10. → kept: the list of 266 is the fault named in #192, and the strip of `Beside.tsx` stacks the five kinds the core counts per month
- S1: two `openFile` (172, 791). → kept: K-does, the one of a row shows its failure in the line of counts, the one of the values in the values
- S2: the 200 ms of the search (103), 24 px of the padding of the list (333). → fixed: named. `?? 96` (567). → kept: `find` cannot know that every key of `DocumentColumn` is found, the fallback is never reached. Sizes in classes, `rows={8}`, `width={160}`, `1300px`. → kept: K-look
- N2, N4: `pick` the import of files beside `pickRows` the choice of rows (191), `chosen` in `setOrder` hides the state (72), `at` of the rows hides `at` of the window (605), the constant `states` beside the prop `states` (50, 526), `ORDERS` and `Order` the sort beside the orders of Amazon. → fixed: `importChosen`, `next`, `part`, `known`, `place`, `STATE_FILTERS` (with the prop `statesShown`), `SORT_ORDERS`, `SortOrder` and `SORT_LABELS` (the key `documents.order` of the stored layout stays)
- D1: `listRoom` 0 until measured (134), -1 for no row chosen (549). → fixed: `null`. "" and "hide" and "unknown" in the filters (58, 266, 306). → kept: K-field, and "unknown" is a kind the core never gives, the option "Art offen"
- N3: `box: (number | null)[]` read by place (482). → kept: K-shape, `mark` is a list of four in `src/bindings.ts`; its order is said once, at `markOn`
- F5: refs written while rendering (54, 267). → kept: a listener registered once reads the newest value, written in an effect it would be one render late
- Comments: the head 22 to 30 (#46, #88, the drafts, #72), the docs of the props 33 to 46, "(#62)" 64, "(#141)" 76, 83, the what with 200 ms 86, "(#53)" 116, "(#72)" 123, "(#88)" 126, 132, history 223, 263, "(rule 25)" 262, "(#119)" 405, the source of `LAYOUT` 461, docs that repeat the name 469, 479, 486, 629, 639, 754, the doc on `RowsProps` 518, "(#88)" 529, 678, "(#72)" 589, "(#62)" 603, "(#166)" 694, 795, "(#167)" 697, 807, "(#61)" 701, "(#138)" 708, "(#59)" 772, "(#120)" 829, the what 179. → fixed

### `src/documents/PageView.tsx`, `PageImage.tsx`, `pages.ts`, `pageCache.ts`, `MailText.tsx`

- F1, V1: `useReader` (`PageView.tsx` 21) 150 lines: the width, the scroll that waits, the count that follows, the wheel, the pinch and the drag; it stands above its callers. → fixed: `useReader.ts` with named hooks, the effects in their order
- F1: `PageImage` (21) 67 lines. → fixed: named hooks
- S1: the zoom around the pointer twice (`PageView.tsx` 99, 128), `requestWidth` reckons `zoomWidth` again (`pages.ts` 40), `zoom === 300` the last of `ZOOMS` (`PageView.tsx` 270), the ratio of the screen twice (`PageImage.tsx` 40, `PageView.tsx` 215). → fixed
- S2: 4 px of a drag (`PageView.tsx` 152), 50 and 250 of the wheel (`pages.ts` 93, 94), `1e-9` (17). → fixed: named. 1.414 and "100% 0px" in `PageImage.tsx`. → kept: K-look, and the margin is the one height its comment names
- F3: `wheelTurn` (`pages.ts` 92) 5 arguments. → kept: K-test, `scroll.test.ts` hands them by place
- F4: `fit` and `near` of `PageImage`, `large` of `PageOrMail`. → kept: K-prop
- D1: `WHEEL_START` of `-Infinity` (`pages.ts` 85), "long ago", so the first turn is always quiet without a case. → kept: no value is read as "none", the reckoning holds for it. 0 for an unmeasured box (`PageImage.tsx` 24). → kept: K-test, `containedRect` and `mark.test.ts` take a box of 0 as not measured
- E1: the failure of a page dropped (`pageCache.ts` 24, 25). → fixed: one line says why
- N1, N2, N4: `state` the newest values (`PageView.tsx` 31), `key` a class (247), `column: wide` a width (93, 122), `source` hidden by a parameter (`pageCache.ts` 28), `scrollTick` after `goTo` that sets it (53). → fixed
- Comments: the head of `PageView.tsx` 7 to 15 (#54 to #57), "(#75)" 110, "(#56)" 289, "(#138)" 295, "(#151)" 298, docs that repeat the name 20, 212, the heads of `PageImage.tsx` 7 to 20 (#55, #56, #57, two docs), `pages.ts` "(#54)" 1, "(#75)" 9, "(#55)" 37, "(#57)" 50, "(#56)" 67, 88, 102, 109, docs that repeat the name 20, 26, 31, `pageCache.ts` "(#55)" 1, "(#60)" 41, `MailText.tsx` "(#31)" 6, "(#158)" 40, the doc 50, the tests `pages.test.ts` 4, 28, `scroll.test.ts` 1, 7, 23, 45, `stands-still.test.ts` 1 ("as it was in 0.7.0"), 35, 41, 75, `mark.test.ts` 1, 8, 20, `PageOrMail.test.tsx` 1. → fixed

### `src/documents/Beside.tsx`

- F1: `SenderBlock` (43) 92 lines. → fixed: the statement, the summary of S, the course and the table of invoices as components
- S2: 24 months (18), 12 labels (30), 112 and 140 px (29, 101), 12 amounts and 10 invoices (90, 91). → fixed: named
- D1: -1 for no month chosen (24). → fixed: `null`
- Comments: the head with #88 and the drafts 1, "(#59)" 47, docs that say what the block is 12, 42, 138. → fixed

### The pages of Einstellungen in `src/documents/`

- F1, M1: `FoldersPage` (`Folders.tsx` 13) 194 lines, `MailboxesPage` (`Mailboxes.tsx` 12) 151, `TemplatesPage` (`Names.tsx` 12) 91, `OrdersPage` (`Orders.tsx` 12) 109. → fixed: named hooks and components
- N1, N4: `shownOut` and `showOut`, `outOf` (`Folders.tsx` 25, 36, 90), `open` and `close` hide `window.open` and `window.close` (`Folders.tsx` 66, `Mailboxes.tsx` 46), `test` (`Mailboxes.tsx` 67), `wrong` (`Folders.tsx` 89, `Mailboxes.tsx` 68), `needs` (`Orders.tsx` 39). → fixed. `templates.templates` (`Names.tsx`). → kept: K-shape
- D1: `selected.invoice ?? 0` (`Orders.tsx` 83). → fixed. `candidate.gross ?? ""`. → kept: the empty figure of a row that has none
- D2, N1: `busy` of `Mailboxes.tsx` a text or the number of a mailbox (23). → kept: the button that turns busy is named by its action or by its mailbox, and `run` reads it once to place a failure
- S1: the day and the total of an order twice (`Orders.tsx` 63, 79). → fixed. The color of the state of an order beside `orderState` (81). → kept: K-look, the gray of "Braucht keine Rechnung" is no tone of `orderState`
- Comments: the heads with #27, #49, #78, #165, #164 (`Folders.tsx`), #29, #31, #165, #164 (`Mailboxes.tsx`), #32, #46 and "decided by Fable 5.2 for the owner on 2026-11-27" (`Orders.tsx` 8), #18, #49, #46, #165 (`Names.tsx` 7, 11), history "(#141)" `Names.tsx` 45, "(#59)" `Orders.tsx` 28, docs that say what a state is (`Folders.tsx` 16 to 24, `Mailboxes.tsx` 19, 21, `Names.tsx` 17, `Orders.tsx` 126). → fixed

### The other files of `src/documents/`

- F1: `PaidByDialog` (25) 100 lines, `SeveralPanel` (`Several.tsx` 12) 62, `StatementTable` (14) 122, `Filing` (8) 71. → fixed: named hooks and components
- S1: `persons.find` twice (`PaidByDialog.tsx` 13, 77), the two lists of checks (`Filing.tsx` 48, 75). → fixed
- F7, K-shape: "Art ändern …" of several calls `change_kind` once per document and counts the refusals (`Several.tsx` 20). → kept: one call for several would be a new command
- N1, N2: `Paid` holds the payment (`describe.ts` 108). → fixed: `Payment`. The tone and label of a mark written twice, `{ day?, importedAt }` four times, `{ invoice, noInvoice }` twice (`describe.ts`). → fixed: named types
- S2: the gap of 12 px of `documentColumns` (`describe.ts` 264). → fixed: `COLUMN_GAP_PX`. Positions in a day `YYYY-MM-DD` (`describe.ts` 122, 187). → kept: the format the contract of `civilDay` names
- D1: "" for no person (`PaidByDialog.tsx` 58, 99), "" for open ends of a range (`describe.ts` 201). → kept: K-field
- F4: `mods: { toggle, range }` (`pick.ts` 8), `euros(.., true)` (`csvTable.ts` 24). → kept: K-test for `pick`, whose test hands the mods, and `euros` is a piece of #180
- Comments: `describe.ts` "(#10)" 2, "(#99)" 19, "(#140)" 24, 179, "#16" 48, "(#31)" 73, "(#32)" 85, "(#46)" 94, 165, "(#63)" 107, "(#167)" 113, 131, "(#120)" 125, "(#166)" 129, "(#62)" 177, 197, "(#88)" 250, "(#129)" 275, docs that repeat the name 29, 62, 147, 154, 170, 223, 263; `Several.tsx` "(#72)" 7; `PaidByDialog.tsx` "(#166)" 1, the note of how the rows are drawn 5, "(#59)" 34, docs 11, 21; `StatementTable.tsx` "(#102)" 6, the what 10, 34, the doc of `COLUMNS` 11; `Filing.tsx` "#16" 6, the doc on the wrong item 7, "(#138)" 26; `csvTable.ts` "(#102)" 1, "(rule 13)" 18 without its file, the doc 6; `csvTable.test.ts` where its data come from 5, "(#102)" 19; `pick.ts` "(#72)" 1; `pick.test.ts` "(#72)" 9; `describe.test.ts` the test names with "(#46)" and the others. → fixed

### `src/review/`

- F1: `Review` (`Review.tsx` 36) 391 lines: the loading, the answering, the keys and three views. → fixed: `useReviewLists`, `useAnswering` and `useReviewKeys` in `useReview.ts`, the views `questionView` and `groupsOverview` and the dialog `DeleteDouble`, the answers by their kind in `Answers.tsx`; the list of one reason stays in `Review`. The hooks keep their order, every effect that calls the core stays in `Review`, and `useColumn` is called by `Review` as before
- S1: the form of a typed value twice (300, 357), the buttons of the readings twice (293, 350). → fixed: `ReadingButtons` and `TypedValue`. The pairs "Ja" and "Nein" (272, 321, 330, 339). → fixed where two are drawn alike: `YesNo` for the pair of a receipt and the undone filing; kept for "Ja, eigenes Dokument" and the first "Ja" and "Nein", whose buttons differ in kind and in being busy (K-look)
- D2: the key of a question read in seven flags and in the keys (169, 194 to 206). → fixed: `answerKind` in `keys.ts`, one closed type
- N1, N4: `at_` beside the prop `at` (207), `open` hides `window.open` (130), `marked` and `markedPage` beside `point` and `pointed` (190). → fixed: `position`, `openQuestion`, `shownReading`. `error` beside `loadFailure`. → fixed: `answerFailure`
- S2: the highest digit key 9 (`keys.ts` 12). → fixed: `MOST_DIGIT`
- D1, F5: `loadQuestions` answers `[]` for a failure and both sets the state and answers (64). → kept: K-does, `settle` leaves the group when nothing is left, and the failure stands above the overview it leads to
- D1, D2: `SEQUENCE = "*"` a group that is all groups (`keys.ts` 37). → kept: the path in the top bar and `navigation.ts` of #180 hold the group of the sequence as a `ReviewGroup`
- Comments: the head on `ReviewProps` 24 (#17, #47, history), "(#54)" 31, "(#166)" 49, "(#57)" 51, "(#59)" 55, 63, 164, "(#139)" 84, 113, 117, 162, "(#169)" 167, "(#144)" 196, "(#163)" 199, 201, "(#166)" 205, the whats 37, 67, 139, `keys.ts` "(#17)" 7, "(#47)" 36, docs that repeat the name 2, 56, `keys.test.ts` "(#47)" in a test name. → fixed

### `src/joined/` and `src/export/`

- F1: `ColumnsPicture` (`Picture.tsx` 57) 98 lines, `Together` (`Together.tsx` 22) 94, `useExport` (`useExport.tsx` 10) 65. → fixed: named hooks and components
- S1: the two curves of a line (`Picture.tsx` 86, 89). → fixed: `curve`. The two arms of `undo` (`Together.tsx` 46, 52). → fixed: `undoJoin`, where each arm still reads the answer of its own command, as `scripts/check-errors.mjs` reads it. `joinedOf` loaded twice (35, 59). → kept: K-does, the load of the effect drops the picture of a thing chosen before and the one after "Rückgängig" keeps it until the new one comes
- S2: 4 px of one column and 22 px of the bow (`Picture.tsx` 83, 86). → fixed: named. The widths of a stroke (107). → kept: K-look
- N1, N4: `all` (`Picture.tsx` 58), `own` (101), `open` hides `window.open` (`Together.tsx` 23), `take` (`useExport.tsx` 16), `anyway` both a parameter and a local (62). → fixed: `unfolded`, `linesOfChosen`, `openCard`, `show`, `writeAnyway`. `element` of `useExport`. → kept: it is the React element the view places, read by views of #182 and #183
- F4: `folded(items, open)` (`layout.ts` 23). → kept: K-test. `first` of `CardBox`. → kept: K-prop
- D1: `Of` with one of two numbers (`Together.tsx` 14). → kept: K-shape, `joinedOf` takes both
- Comments: `Picture.tsx` "(#73)", the owner's pick of 2026-11-30 5; `Together.tsx` "(#73)" 1, "(#58)" 4, "(#88)" 18, "(#59)" 31; `layout.ts` "(#73)" 1, the doc of `lineWords` 43 (it names a screen reader that does not read it); `layout.test.ts` "(#73)" 10; `picture.test.tsx` 1; `useExport.tsx` "(#69)" 5, the doc 25. → fixed

### Counted after

With `node scripts/count-code.mjs` on the section, on 2026-12-07: 45 files, 5 444 lines (630 in tests), 371 comment lines (263 of them doc comments), 232 comments, 498 functions, 70 of them in tests. Before: 35 files, 4 995 lines, 347 comment lines, 230 comments, 401 functions.

Over a threshold is 1 function and no file, listed above as kept: `wheelTurn` (5 arguments), whose test hands its arguments by place (K-test). No function is over 60 lines and none is deeper than 3. `Documents` (374 lines), `Values` (351), `Review` (391) and `useReader` (150) are each split into pieces under 60 lines, and `Documents.tsx` went from 1 101 lines to 236 with seven new files beside it.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them. Those of the code rose from 331 to 363, those of the tests fell from 14 to 8. The comments themselves stayed about as many (230 before, 232 after), each now of a kind that stays, but three things gave them more lines: the ten new files each carry a head or the contract of their props; line comments that stood in the middle of `Documents`, `Values` and `Review` became doc comments on the pieces they describe; and `answerKind` carries in 11 lines the list of the nine ways a question is answered, which stood before as nine comments beside nine flags. A comment that only named a new piece was taken out again before the count.

| Place | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `src/documents/` | 270 | 279 | 12 | 7 | 3 440 | 3 744 |
| `src/review/` | 35 | 52 | 0 | 0 | 514 | 618 |
| `src/joined/` | 23 | 26 | 2 | 1 | 328 | 359 |
| `src/export/` | 3 | 6 | 0 | 0 | 77 | 93 |

**The sample.** `node scripts/count-code.mjs <the section> --sample 30 --seed 181` drew 30 of the comments that stayed. Each was read: 17 say a contract (what `null` means, a unit, the order of a mark, where a failure stands, what a prop does), 9 a why (a page asked again, an answer overtaken, the keys registered anew, a document chosen before), 1 a rule from outside the code (rule 13 of `knowledge/decision-views.md`), and 3 head a file. None carries a number of an issue, a date or history, and none says only what its line says.

**The tests.** 59 tests and 83 names of `describe` and `it` before and after, compared by a script: 25 names lost the number of an issue ("(#56)", "of #16", ", #31"), the others are the same. 222 calls of `expect` before and after. The test files changed only in those names and in their comments: the heads that named an issue, where test data come from, a step and "as in 0.7.0".

**The strings.** Every text between quotation marks of the section outside its tests was compared before and after by a script, white space folded. No German text a view shows changed. What differs: words quoted inside comments that went, the paths of imports, the spellings of a question's key, which stood in `Review.tsx` and now stand once in `answerKind`, the names of the kinds of an answer and of a dialog, the names of locals inside a template (`name` for `row.name`, `page` for the page of the mark), `BOW_PX` for 22, and copies drawn once now: "Angaben ausblenden" and "Angaben einblenden" once each as the label and title of the hill, the classes of the two payment notes in `PaymentNote`, of the two forms of a typed value in `TypedValue`, of the two lists of checks in `CheckList`, and `" · "` of an order in `dayAndTotal`.

**`src/bindings.ts`** is unchanged.

**The second reader** (one subagent on Opus 5.5 with a fresh context, the diff, the old files from git and requirement 4) compared every old function and component with its new place: texts, classes, markup and its order, props, state kept or reset, effects and their dependencies, the order of the calls of the core, the keys of the stored layout and the tests. It found two differences, settled before the check ran: the states of Dokumente (failed, empty, the list) and the views of Prüfen (a question, the overview) had become components of their own, so React built the bar of the top anew when the state changed, where before it kept it with its focus and an open menu. They are called as functions now, so the tree is the one it was. It named a third, the dialog "Rechnung zuordnen …" whose state lives in the detail of an order: before, the dialog stood inside the branch of a chosen order too, so it lived exactly as long, and nothing changed. It named the test names that lost their number as more than a rename; `knowledge/decision-clean-code.md`, question 3, makes the number of an issue in a test name a rename, as #180 did. Everything else it found the same.

**The check of the views** (`npm run check:views`, which runs no test, here with the Chromium of the container and `--no-sandbox`, since the container runs as root, each run on a clean worktree of its commit): on `main` 4 findings, on the branch the same 4 and no more: Konten and the page "Gehalt" of Auswertungen run out sideways at 960 × 600 by 34 and 20 px, in light and dark. Neither view belongs to this section. Every probe of Dokumente and Prüfen passed as on `main` (the pages asked while standing still and scrolling, 5 000 rows, two pages at XL, the choice kept while the window is dragged). **The look itself is UNVERIFIED**: no picture of the window was looked at.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-07, as root in a container, on the commit with the code as it stands): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, a test of #175's section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container. Before that run only the steps without tests ran: `npm run typecheck`, `npm run lint`, `node scripts/check-errors.mjs`, the checks of links, traceability and privacy, the count command, `cargo clippy` and `npm run check:views`.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says: `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read and held against the decision `CLAUDE.md` routes its topic to. One stood in a comment alone and is moved before the comment goes:

- The rows to tick of "Von jemand anderem bezahlt …" are drawn for this app in the tokens of Graphit after the row of `List`, no piece of a UI library (`PaidByDialog.tsx` 5). → `knowledge/decision-ui-libraries.md`, a row of its table

The others stand in a decision already: "Braucht keine Rechnung" and its "Rückgängig" (`Orders.tsx` 10, decided on 2026-11-27) in `knowledge/decision-views.md` under "Drawn but not asked of the core", the picture "Spalten" (`Picture.tsx` 5) in `knowledge/decision-views.md`, "What belongs together", "Zustand ausblenden" (`Documents.tsx` 262) in rule 25 there, the steps of Dokumente (`Documents.tsx` 22) under "Dokumente in four steps", one short input (`PaidByDialog.tsx` 3) in rule 18, money in with "+" (`csvTable.ts` 18) in rule 13, the states of a row (`describe.ts` 94) in rule 11, the 1 000 files of a folder in `knowledge/decision-folders.md`, the 15 minutes of a mailbox in `knowledge/decision-mail.md`.

### Faults named, not fixed

- The filter "Art offen" of Dokumente shows every document whose kind is not one of five (`Documents.tsx` 266), so a "Bescheid", a "Vertrag oder Versicherung", a "Lieferschein oder Bestellung" or a "Lohnunterlage" stands under "Art offen" and under its own kind, which the same field lists (`kindsOf`). → #192

### Named for #185

Kept here by K-core and K-shape, for the issue that reads the window and the commands together: the tone and the word of a row and an order, what goes when a document is deleted, when a payment by another person is offered, the order of "Der Reihe nach prüfen" and the question that comes next, the kind, state, payment and file type of a document and the key of a question as text, the status of an export as text, and "Art ändern …" of several as one call per document.

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` is unchanged.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Here it passed but for the one test root cannot pass, which passed by its name as another user ("Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #182 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #182 in a fresh session on the model that issue names.
4. **Where the chain stops.** #182 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #182 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #177, #178, #179, #180, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
