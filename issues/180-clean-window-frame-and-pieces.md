# #180 The frame and the pieces of the window are clean

**Goal:** Every file of the frame of the window and the pieces every view is drawn with keeps the rules of `knowledge/decision-clean-code.md`, holds no comment but the needed ones, and does exactly what it did before.
**Requirements**: FA-99, FA-100 · **Depends on**: #173

At the owner's word on 2026-12-05: "Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg." This is one of the sections.

## The section

`src/ui/`, `src/showcase/`, `src/dev/`, `src/intake/` and the files directly in `src/` (never `src/bindings.ts`, which is generated).

Counted on 2026-12-05: 7 902 lines, 679 of them comment lines (lines that begin with `//`, `/*` or `*`). The tests of the section belong to it and keep the same rules (FA-99).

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

Read on 2026-12-07 at the commit `8cacb32`. The findings were written into this issue and committed before a line of code was changed, and corrected afterwards where the work showed a finding could not be settled as planned. Four subagents read the files whole, each the files of one group of at most 3 000 lines (the charts and the tokens, the other pieces of `src/ui/`, `src/showcase/` with `src/dev/`, `src/intake/` with the files directly in `src/`), and the session opened the places they named. What could not be seen at its place was dropped: two invented IBANs of `src/dev/mock.ts` with a real code of a bank (their check sums are wrong, so they are no account and `knowledge/decision-public-repository.md` allows them), `droppedLine` as dead (`DropMark` calls it), a fault in the note of a part of a stack whose column sums to 0 (a part is drawn only where it holds more than 0, so its column never sums to 0), and `focusFirst`, `percentOf`, `MENU_KEYS`, `BACK_LIMIT`, `LIST_MOST` and `PathItems` as exported for a test alone (each is used by its own file, and a test reads it).

**Counted before** with `node scripts/count-code.mjs` on the section: 77 files, 7 902 lines (1 334 in tests), 681 comment lines (306 of them doc comments), 658 functions, 146 of them in tests. Over a threshold: 10 functions by lines, 11 by arguments, none by depth, 1 file.

**How a finding is settled.** Each line ends with what was done with it: fixed, kept with its reason, or dropped. K-test and K-does mean what they meant in #174 to #179. K-shape and K-reach of #179 hold from the other side of the border. Two are new, decided on the owner's behalf for the window:

- **K-test**: requirement 4. A test changes only where a name it uses changed, so a test that proves several things (T1) is not cut in two, a helper several tests copy (T2) is not moved, and a function a test calls keeps the arguments the test hands it.
- **K-does**: settling it would change what the app does, shows or logs (requirement 4).
- **K-shape**: the shape of what the window sends to the core and reads from it stays as `src/bindings.ts` gives it.
- **K-core**: a sum, a share, a change in percent or a judgement of better or worse that the window reckons from figures the core hands it (F7). Moving it into the core changes commands and their types, so it is K-shape from this side, and named for #185.
- **K-look**: settling it would change a class, an element, an attribute of the page or the order of elements, which the window shows and `npm run check:views` reads: a class of Tailwind written twice, a size in pixels inside a class, a key of a tip in `data-tip`, the kind of a chart in `data-chart`. The look cannot be looked at in this container, so nothing that reaches it is changed.
- **K-prop**: a `boolean` prop of a component that sets how one of its elements is drawn (`rail`, `hideLabel`, `legend`, `amount`, `clearable`, `column`, `holdsParts`). A prop is how React hands a choice to a component, and two components would write the markup they share twice (S1). A flag of a plain function stays a finding.
- **K-dev**: `src/dev/mock.ts` stands in for the core in the dev server. That it reckons sums and shares is its job (F7), its numbers are its invented archive, and its texts are the spellings the core answers with (D2).

### The whole section

- Comments, in every file: the number of an issue ("(#84)", "#102:", test names with "(#74)"), a date and the owner's word, a doc comment that repeats the name, a what above the line that says it, a marker of a step, the note of an idea a piece was drawn after when it copied nothing, and in tests the steps of a test. → fixed: each goes or is cut to the part that stays. Kept: the head that names source and licence of code adapted from Beautiful UI and Magic UI (MIT), which `knowledge/decision-ui-libraries.md` asks for and the licence needs. The note of an idea only (Aceternity UI, RareUI, 21st.dev, the Tauri guide) goes, since the table of that decision holds every one of them. Decisions that stood in comments alone are listed below.
- F7: the window reckons sums, shares, a change in percent, the difference of a pair and which way is better in `Charts.tsx` (155, 442, 509, 550), `chartGeometry.ts` (124, 140), `tipLogic.ts` (62, 70, 101, 121, 133, 143), the count that waits in Prüfen (`App.tsx` 86) and what is being read (`intake/describe.ts` 44, `IntakeLine.tsx` 34). → kept: K-core, named for #185. The heads of `chartGeometry.ts` and `tipLogic.ts` said "nothing is summed" and now say what they reckon.
- S1: the arrow keys over a list (`Toggle.tsx` 52, `Choose.tsx` 110, `List.tsx` 34, `Menu.tsx` 57, `Charts.tsx` 39 and 285), the open and close of a native dialog (`Dialog.tsx` 72, `QuickSearch.tsx` 61), the toggle of a popover (`Choose.tsx` 40, `Menu.tsx` 27), the frame of a field (`Field.tsx` 18, `Choose.tsx` 134), the bar of a chosen row (`List.tsx` 82, 133, `Sidebar.tsx` 28), `text-[11px] leading-[14px]` seven times in `Charts.tsx`, the swatch of a chart (`Charts.tsx` 137, `ChartTip.tsx` 161). → kept: each copy differs in its keys, its elements or its classes, so one shared piece would change one of them, K-look and K-does.
- S1 and N2: `isMac` (`QuickSearch.tsx` 40) and `onMac` (`keys.ts` 46) are one value under two names. → fixed: `isMac` in `keys.ts`, the one place, and `src/documents/PageView.tsx` of #181 renamed with it (requirement 6)
- S1: the fold of a typed text in `chooseLogic.ts` 30 beside `search.ts` 5. → kept: K-does, the first folds no ß, as a native field does not, and `knowledge/decision-search.md` keeps the folds in step by hand
- S1: an amount written as euros in `showcase/sample.ts` 41 beside `amount.ts` 4. → kept: K-look, the showcase writes the minus as "−"
- S3: `settleAfter` (`answers.ts` 31) is called by nothing. → fixed: gone. Exported and read by nothing outside their file: `LOADING_DELAY_MS`, `TIP_DELAY_MS`, `TipControl`, `TipRow`, `TIP_GAP`, `TIP_MARGIN`, `extremes`, `REDUCED_MOTION_QUERY`, `Placement`, `Mover`, `StatusLine`, `inTextField`, `GRAPHIT`. → fixed: no longer exported. Re-exported by `src/ui/index.ts` and imported from there by nobody: `TopBar`, `ButtonKind`, `focusFirst`, `LOADING_DELAY_MS`, `RowActions`, `collapsePath`, `PathNav`, `PathItem`, `PathSegment`, `fold`, `matchScore`, the four window calls, `ChartLegend`, `StackColumn`, `windowOf`. → fixed: gone from `index.ts`, each file of the section imports them from their own file
- S3: called only by tests: `intakeLine` (`intake/describe.ts` 22), `dataOr` (`answers.ts` 8), the state "ready" and `tone` of `archive-status.ts`, `contrast.ts` whole. → kept: K-test. `contrast.ts` is the seam of `tokens.test.ts` and now says so in its head.
- T1 and T2 in the tests of the section: `path.test.tsx` 40, 50, 63, `pieces.test.tsx` 14, 57, 103, 131, 145, `tipLogic.test.ts` 20, 26, 46, 99, 108, `charts.test.tsx` 15, 28, 45, 73, 117, `tokens.test.ts` 55, `layout.test.ts` 28, `describe.test.ts` 44, 56, `archive-status.test.ts` 11, 24, `frame.test.tsx` 11, 31, `keys.test.ts` 37, `menu.test.ts` 19, `navigation.test.ts` 13, 40, 72, 81, `shell.test.ts` 19, `window.test.ts` 45, 63 (its name says more than it proves). → kept: K-test. The number of an issue in a test name goes, which is a rename.
- V1: helpers above the function that calls them in most files. → fixed in the files this issue reshapes (`App.tsx`, `keys.ts`, `navigation.ts`, `archive-status.ts`, `step.ts`, the files of `src/dev/`), kept elsewhere: a `const` arrow cannot be read before its line, and the order of the others reads well as it is.

### `src/App.tsx`

- F1, M1: `App` (63) 303 lines: the status of the archive, the navigation with the focus of Prüfen, the rail, the count that waits, the menu and its keys, the quick search, the jumps, the path in the top bar, the sidebar and the view shown. → fixed: `useLoadedStatus`, `useRail`, `useWaitingCount`, `useMenuActions`, `useKeysOfMenu` and `useQuickSearchAnswers` in `src/frameHooks.ts`, the jumps in `src/jumps.ts`, the path in `src/pathOf.ts`, the sidebar in `src/AppSidebar.tsx`, the view shown in `src/ViewShown.tsx`, the groups of the sidebar and the pages of Auswertungen in `src/views.ts`. `App` has 57 lines
- S1: the jump to "Umsätze" with a filter written five times (217, 317, 324, 343, 348), to "Wiederkehrend" twice (325, 344), the overview of Konten as a place four times (237, 240, 332, 379). → fixed: one function each
- S1: `asked` and `mine` (156) are `newest()` of `answers.ts` written again. → fixed: `newest()`
- S2: the 150 ms of the quick search (174). → fixed: `QUICK_SEARCH_REST_MS`
- N2: `Findings` (58) is a second name of `QuickHits`. → fixed: `QuickHits`
- N4: the parameter `document` hides the global `document` (198, 425), `openJoined` beside `OpenJoined`. → fixed where the code moved, `OpenJoined` kept: it is the context other sections read
- S3: `openParty?` and `openEvaluations?` of `searchEntries` are optional for the tests alone (409). → kept: K-test, `frame.test.tsx` and `settings/settings.test.ts` call it without them
- S1: `togglePause` (440) beside the pause in `IntakeLine.tsx` 59. → kept: K-does, the key of the quick search reads the state first, the button knows it
- Comments: "(#07)" 26, 39, "(#80)" 56 and 57 (two doc comments on one type), the head with "(#44)" 60, "(#51)" 66, "(#54)" 70, "(#59)" 72, "(#53)" 76, "(#72)" 98, 132, "(#75)" 101, "(#141)" 107, 177, "(#80)" 154, 424, "(#58)" 199, "(#73)" 201, "(#65)" 212, 397, 400, 405, "(rule 22)" 408 without its file. → fixed

### `src/intake/`

- F1, M1: `IntakeLine` (11) 110 lines: loading the state, the button in the sidebar, the pause, the jobs read now, the note of the model, the refused files. → fixed: named components in the same file
- S2: 4 000 ms of the line after a drop (`DropMark.tsx` 18), 150 ms in `useIntakeChanged.ts` 18. → fixed: named with their unit
- N1: `useModelMissing` gives the reason, not a yes or no. → kept: its callers in `Chat.tsx` and `Settings.tsx` of #183 read it as "the model is missing, and why", a name that reads well at the call
- D2: the stage of a job is text (`describe.ts` 4, `IntakeLine.tsx` 70). → kept: K-shape, `IntakeJob.stage` is text in `src/bindings.ts`
- S1: "Datei" or "Dateien" (`describe.ts` 24, 37, 45, 46, `DropMark.tsx` 32). → kept: each sentence bends another word with its number ("Datei", "ist", "wird", "wartet"), so one function would hold four
- Comments: "(#72)" `DropMark.tsx` 5, `DropMark.test.ts` 4, "(#76)" `useModelMissing.ts` 4, `describe.ts` 43, `IntakeLine.tsx` 11, 33, "(#82)" `describe.ts` 27, "(#44)" 40, `IntakeLine.tsx` 1, the doc comments that repeat the name `describe.ts` 3, 21, history "It replaces the box" `IntakeLine.tsx` 3, test names with "(#76)", "(#82)". → fixed

### The other files directly in `src/`

- `answers.ts`: S3 `settleAfter`, see above. Comments "(#59)" 1, `answers.test.ts` 1, 7. → fixed
- `archive-status.ts`: V1 `snapshotsSentence` above its caller, the doc 10 repeats the name. → fixed. S1 `LoadedStatus` is `Answer<AppStatus>` written again. → fixed: `Answer<AppStatus>`
- `keys.ts`: S1 `onMac`, see above. V1 `inTextField` and `NAMES` above their callers. → fixed. F4 `isKey(.., mac)` and `keyLabel(.., mac)`. → kept: K-test, `keys.test.ts` hands both systems. S2 `keys.length > 4` (92). → fixed: `MOST_KEYS_SHOWN`. "Klick" among the keys of `several` (29). → kept: K-does, Einstellungen › Über lists it so, and `isKey` is never asked for it. Comments "(#72)" 1, `keys.test.ts` 12, "(#75)" 10, 12, `keys.test.ts` 37, doc comments that repeat the name 10, 14, 45, 50, where test data come from `keys.test.ts` 42. → fixed
- `menu.ts`: comments "(#75, ..)" 4, "(#72)" 7, `menu.test.ts` 6. → fixed. S1 `keyof typeof KEYS` beside `KeyId` (`menu.test.ts` 12). → kept: K-test
- `navigation.ts`: D1 `party` 0 for "Ohne Partei" (9), D1 and D2 `bookingsOf` with `null` for all and `undefined` for none (20), D2 `state?: string` (18). → kept: K-shape for `party` (the filter goes to the core so), K-reach for the others: every view of #181 to #183 sets these places. M1 `navFromUrl` beside the state. → kept: it reads the same places, and it is the one door of `npm run check:views` into them. S1 the list of views (104). → fixed: read from the keys of `initialNav.places`. V1 `here`, `put`. → fixed. Comments "(#44)" 1, "(#38)" 8, "(#65)" 9, 11, 21, "(#86)" 9, "(#63)" 17, history 14, "(#58)" 72, `navigation.test.ts` 12, "(#51)" 97, `navigation.test.ts` 80, the step of a test `navigation.test.ts` 50. → fixed
- `main.tsx`: comments "(#49)" 8, "(#53)" 14. → fixed
- `frame.test.tsx`, `window.test.ts`: "#44" 1, "(#80)" 31, "(#58)" 60, "#04" and "#53" in a test name 45, "(#53)" 57. → fixed

### `src/ui/`, the pieces

- F1, M1: `ChooseField` (`Choose.tsx` 27) 129 lines: open and place the list, the row tinted, the letters typed, the keys, the markup. `QuickSearch` (52) 100 lines: the dialog, the groups, the rows, the foot. `Menu` (20) 94 lines: the place, the glide, the keys, the entries. → fixed: named hooks and components
- M1: `Kbd` and `useQuickSearchKey` in `QuickSearch.tsx`. → fixed: `Kbd.tsx`; the key stays with the search it opens
- N4: `Choice.tsx` beside `Choose.tsx`, and the type `Choice` lives in `chooseLogic.ts`. → fixed: `Choice.tsx` is `Toggle.tsx`. `show` and `shown` (`Choose.tsx` 75, 132), `moves` and `move` (110, 118), `edge` and `EDGE` (`chooseLogic.ts` 25, 59), `open` and `isOpen` (`Menu.tsx` 24, 31), `setWidthHere` and `setWidth` (`Columns.tsx` 22). → fixed. The parameter `window` (`chooseLogic.ts` 65). → kept: K-test, `pieces.test.tsx` hands it by place, and inside the function the global is never read
- N2: `chosen` an index and a yes or no, `active` a number and a yes or no (`Choose.tsx` 35, 191). → fixed: `chosenAt`, `activeAt` where they are numbers
- D1: -1 for "no row" (`Choose.tsx` 162, 170, `chooseLogic.ts` 27, 98). → kept: K-test, `pieces.test.tsx` hands `{ at: -1 }`
- S2: half a second of letters typed (`Choose.tsx` 96), eight rows of a page (115), 4 and 8 px of the menu (`Menu.tsx` 39, 42), 68, 13 and 30 of the gray rows (`Loading.tsx` 49). → fixed: named. The sizes of icons and the pixels in classes. → kept: K-look
- F4: `SelectField` only hands its props to `ChooseField` (`Field.tsx` 104). → kept: it is the field of a form that 35 calls of #181 to #183 use, and the doc comment that said why goes
- E1: `.catch(() => false)` (`window.ts` 32), `catch {}` (`size.ts` 13). → fixed: one line each
- Comments: `AppShell.tsx` the owner's word 2, the note of the Tauri guide 7, docs that repeat the name 24, 28, 100, "(#44)" 32, "(#53)" 34, "(#119)" 36, "(#141)" 40; `Button.tsx` the notes of ideas 4, "(#45)" 29, the doc 58; `Toggle.tsx` "(#45)" 2, the notes 4, "(#114)" 15; `Choose.tsx` "(#74)" 1, the owner's pick 5, "(#112, #114)" 21, "(#96)" 48, the what 69; `chooseLogic.ts` "(#74)" 1, a doc that is wrong 13 (it gives no place) and one that names the argument `step` 18, the docs 24, 56, 79, "(#96)" 93; `Dialog.tsx` the note 4, "(#45)" 19, "(rule 18)" 29 without its file; `EmptyState.tsx` "since #165" 2, the note of Aceternity UI 6; `Failure.tsx` "(#59)" 3; `Field.tsx` the doc 47, "(#114)" 51, 96, history 100; `List.tsx` the owner's word 4, what was left out 7, the docs 31, 55, 101, 113, 145, 154, 164; `Loading.tsx` "(#45)" 1, the note 4, the docs 9, 27, 35; `Menu.tsx` the what 41; `Path.tsx` the owner's word 2, "as before" 4, the note 5, the doc 85; `path.test.tsx` 8; `QuickSearch.tsx` "the pick of the skill" 3, the note 6, two docs on one type 14, 15, "(#80)" 46, the docs 26, 48; `Sidebar.tsx` 4; `Values.tsx` "(#45)" 1, "Drawn for this app" 2, "(#61)" 22, "(#88)" 24, 26, "(#94)" 32; `day.ts` "(#130, #140)" 1, `day.test.ts` 4; `icons.tsx` 2, "(#165)" 89; `index.ts` "#07" 1; `pieces.test.tsx` "#45" 1, the steps 24, 44, 119, 152, 154, the test names with "(#74)" and "(#96)". → fixed

### `src/ui/`, the charts and the tokens

- F1: `useChartTip` (`ChartTip.tsx` 35) 85 lines: the tip that stands in the window, the wait, what closes it, the handlers, Escape. → fixed: named steps
- F3: `placeTip` (`tipLogic.ts` 34) 6 arguments, the last two handed by no caller. → fixed: 4, the two are its constants. `stackColumnTip` and `stackPartTip` (6), `cellTip` and `bridgeTip` (5), `windowOf` (`virtual.ts` 6, 5). → kept: K-test, `tipLogic.test.ts` and `virtual.test.ts` hand them by place
- F4: `bridgeTip(.., step: boolean, ..)` (138). → kept: K-test
- F5: `outs++` inside `steps.map` while the bridge is drawn (`Charts.tsx` 442). → fixed: the colors are reckoned before
- N4: the local `euros` of `StackedBars` hides the import, the alias `eurosOf` dodges it (`Charts.tsx` 11, 153). → fixed: `amountText`. `columns` a flag of `Chart` and a list elsewhere (80). → fixed: `besideColumns`. `step`, `span`, `high`, `low` and `ends` with other meanings in other files. → kept: each is said with its type in its file
- D1: a missing income as `undefined` and as `null` (`Charts.tsx` 146, 508), "" for no percent (`tipLogic.ts` 63, 71), `row` 0 for "not measured" (`virtual.ts` 7). → kept: K-shape for what comes from the core, K-test for the others
- D2: the kind of a chart (`Charts.tsx` 80) and the keys of a tip (160, 389) as text. → kept: K-look, `data-chart` and `data-tip` are attributes of the page that `npm run check:views` reads
- S2: 1000 and 300 of the box of a course (`Charts.tsx` 244, 251), the order of the ramp `[6, 5, 4, 3, 2, 1]` (429), 0.005 (`tipLogic.ts` 65), the constants of WCAG (`contrast.ts`), 4.5, 1.5 and 1.4 (`tokens.test.ts`), 16 (`Columns.tsx` 47), 40 and 800 (`virtual.ts` 7, 15). → fixed in the code: named. Kept in `tokens.test.ts`: K-test. Kept in `contrast.ts`: the head names the formula of WCAG they belong to, and a name for each of its eight numbers would say no more than the formula
- S1: the timings of `motion.tsx` (0.16 s, 0.28 s) beside the tokens of CSS (140 ms, 240 ms) and their curve. → kept: K-does, changing either changes a motion
- V1: the head of `step.ts` stands below its import. → fixed
- M1: `Charts.tsx` 586 lines, the band of key figures beside the charts. → kept: under its threshold, and the band draws the small course of the charts
- Comments: `Charts.tsx` the head with "#84" and "(#104)" 1, the marker 38, the docs that repeat the name 51, 79, 100, 118, 131, 148, 202, 239, 267, 324, 339, 351, 379, 438, 507, 542, 547, "(#135)" 255, 349; `ChartTip.tsx` "(#104)" 1, the doc 20; `tipLogic.ts` "(#104)" and "tested in" 1, the docs 9, 17, 55, 78, 87, 99, 113, 137, 150, 155; `tipLogic.test.ts` 1; `chartGeometry.ts` "of #84" and the wrong name of the test 1, the marker 89, the docs 104, 112, 121, 129, 135; `charts.test.tsx` 1; `tokens.css` "(#07, FA-11)" 2, the owner's pick 4, history 67, "(#84, rule 4)" 97, "(#45, rule 7)" 101, "(#84)" 148; `tokens.test.ts` "(#84)" 52, the whats 60, 65; `components.css` the note 6, "(#104)" 21; `Columns.tsx` "(#53, rule 23)" 1, the note 4, "(#101)" 29, the doc 76; `layout.ts` "(#53)" 1, the docs 7, 38, "(#101)" 43, "(#62)" 59, `layout.test.ts` "(#53)" 9, "(#101)" 18, the step 14, "as every column did before" 23; `step.ts` "(#84)", "(#53)" 3, open work 9, the docs 41, 44, `step.test.ts` 4; `motion.tsx` the pick 3, the docs 15, 26, `motion.test.ts` 7, 17; `EdgeHill.tsx` the owner's word 1, the doc 11; `size.ts` "(#53, rule 27)" 1; `virtual.ts` "(#60)" 1, the doc 13, "(#53)" 30, `virtual.test.ts` 1, 5. → fixed

### `src/showcase/`

- F1, M1: `Showcase` (`Showcase.tsx` 63) 201 lines: the frame, the sidebar, the page of documents with its list, page and form, the dialog, the search. `Pieces` (56) 113 lines. `ChartPieces` (`Charts.tsx` 34) 85 lines. → fixed: named components in their files
- F3: `card` and `line` of `Joined.tsx` (9, 10) take 5. → fixed: one object each
- S1: the local `Segments` and `SidebarRow` (`Showcase.tsx` 392, 282) beside `Segmented` and `SidebarRow` of the design system, the dialog "Dokument löschen?" in `Showcase.tsx` and `Pieces.tsx`, the invoice paid through PayPal in `Joined.tsx` and `src/dev/mock.ts`. → kept: K-look, each draws other classes, and the showcase draws without the stand-in of the core
- N4: the parameter `card` hides the function `card` (`Joined.tsx` 70), `document` hides the global (`Showcase.tsx` 301, 357). → fixed
- S3: `GRAPHIT` exported and read nowhere else. → fixed. The variants B and C of `Evaluations.tsx` after the pick. → kept: the showcase shows them beside the pick, as `knowledge/decision-evaluations.md` says
- F7 and S2: sums and invented figures. → kept: K-dev, the showcase holds its own invented figures
- Comments: `sample.ts` "#07" and where its data come from 1; `Joined.tsx` "(#73)", the pick and its date, "invented" 1; `Charts.tsx` "#84", "(#86 to #92)", "invented" 1, the what 29; `Pieces.tsx` "#45", "(#74)", "invented", "before a view uses it" 1; `Showcase.tsx` "#07", the owner's pick 1, "so the owner sees" 37, "until #06 renders real pages" 353; `Evaluations.tsx` "(#37)", "(#38)", who decided 1, the pick of 2026-11-27 31, the whats 74, 138. → fixed

### `src/dev/mock.ts`

- M1: 841 lines of four things: how the stand-in is put in place of the core and what the address sets (730 to 841), the invented days and their helpers (8 to 48), the invented archive (50 to 156), and the answers of 130 commands in one table of 570 lines (158 to 728). → fixed: `src/dev/mock.ts` puts it in place (66 lines), `src/dev/mockArchive.ts` holds the archive and the days (165), the answers stand in `src/dev/answers/` by the part of the core they stand in for: `documents.ts`, `money.ts`, `evaluations.ts`, `taxes.ts`, `chat.ts`, `settings.ts`. Who paid an invoice, the one state the answers change, is one object `paid` there
- F1: the answer of `tax_year` (563) 71 lines. → fixed: named steps
- F3: `booking` (101) 6 arguments, `card` (343) 6, `row` (476) 5. → fixed: one object each
- N4: `documents` (436) hides the invented documents, `booking` (336) the function, `back` a function and a count (29, 416), `euro` written in four scopes. → fixed where the code moved
- S1: an amount as euros written four times (305, 420, 543, 565), the cents of a text three times (124, 176, 297), the filter of the bookings twice (287, 298). → fixed: `euroText`, `centsOf` and `bookingsFound`. `csvAmount` writes an amount of a CSV without "€" and stays. `name_templates` answered in both tables (712, 775). → kept: K-dev, Einstellungen reads the second and the dialog of a name in Dokumente the first
- S2: the milliseconds of a day (14, 69, 115, 419, 511). → fixed: `DAY_MS` and `HOUR_MS`. The invented amounts. → kept: K-dev
- F7, D1, D2: → kept: K-dev
- Comments: the head says where its data come from 3, "(#86)" 8, the doc 12, "(#112)" 17, "#102" 64, 120, 337, "#166" 66, 72, 171, "#60" 68, "#63" 72, "#167" 74, the doc 80, the what 86, "#87" 111, 294, "(#58)" 113, "#94" and "as the owner's archive had them" 239, "#88" 250, "#159" 280, "#160" 282, "#71" 323, "#68" 327, "#73" 341, "#86, #112" 376, "#89", "(#172)" 413, the what 422, "#95" 434, "#91" 471 (it counts four accounts, the answer has six), "#92" 562, the legend of a tuple 576, "#90" 650, "(#96)" and "as the owner has" 709, "(#51)", "(#55)" 730, "(#165)" 734, 739, 749, "(#114)" 736, 809, "(#55)" 791, 802, "#56" 793, "(#53)", "(#51)" 829. → fixed

### Counted after

With `node scripts/count-code.mjs` on the section, on 2026-12-07: 91 files, 8 199 lines (1 317 in tests), 575 comment lines (289 of them doc comments), 706 functions, 146 of them in tests. Before: 77 files, 7 902 lines, 681 comment lines, 658 functions.

Over a threshold are 5 functions and no file, each listed above as kept: `stackColumnTip` and `stackPartTip` (6 arguments), `cellTip`, `bridgeTip` and `windowOf` (5), whose tests hand them their arguments by place (K-test). No function is over 60 lines and none is deeper than 3. `App` went from 303 lines to 57, `ChooseField` from 129 to 52, `IntakeLine` from 110 to 22, `src/dev/mock.ts` from 841 lines to 66 with seven files beside it.

**The comment lines by place**, lines that begin with `//`, `/*` or `*`, as the head of this issue counted them (679 before). They fell from 679 to 573: those of the code from 645 to 556, those of the tests from 34 to 17. The lines of the code grew by 314, from 6 568 to 6 882: ten functions over 60 lines became named hooks and components, and the stand-in of the core became eight files.

| Place | Code before | Code after | Tests before | Tests after | Lines of code before | Lines of code after |
|---|---|---|---|---|---|---|
| `src/ui/` | 439 | 378 | 23 | 10 | 3 650 | 3 678 |
| `src/showcase/` | 34 | 23 | 0 | 0 | 1 003 | 1 092 |
| `src/dev/` | 61 | 55 | 0 | 0 | 841 | 896 |
| `src/intake/` | 24 | 20 | 0 | 0 | 263 | 291 |
| the files directly in `src/` | 87 | 80 | 11 | 7 | 811 | 925 |

**The sample.** `node scripts/count-code.mjs <the section> --sample 30 --seed 180` drew 30 of the comments that stayed. Each was read: 19 say a contract (a unit, a format, what `null` or a key means, what a constant counts), 8 a why or the reckoning behind a test, 1 a rule from outside (the red of the close button of Windows), 1 points to a rule of `knowledge/decision-views.md` and 1 heads a group of tokens. None carries a number of an issue, a date or history, and none says only what its line says.

**The tests.** 126 tests by name before and after, and 170 names of `describe` and `it` together, compared by a script: 21 names lost the number of an issue they carried ("(#84)", "of #04 and the zoom of #53"), the others are the same. 380 calls of `expect` before and after. The test files changed in those names, in their comments and in one import, `./Choice`, which is `./Toggle` now.

**The strings.** Every text between quotation marks of the section outside its tests was compared before and after by a script, white space folded. No German text a view shows changed. What differs: the paths of imports, the names of the views and of the actions of the navigation, which stood in `App.tsx` once per jump and now stand once in `src/jumps.ts`, `src/pathOf.ts` and `src/ViewShown.tsx`, the names of locals inside a template (`amountText` for `euros`, `activeAt` for `active`, `sender` for `chosen?.sender`), the numbers that are constants now (`BUTTON_GAP`, `WINDOW_MARGIN`, `COURSE_BOX`), and in `src/dev/` the texts of an amount written once in `euroText` and `centsOf`. The sentence of the dialog "Dokument löschen?" of the showcase is the same, its sender comes as a prop.

**`src/bindings.ts`** is unchanged.

**The second reader** (one subagent on Opus 5.5 with a fresh context, the diff, the old files from git and requirement 4) compared every old function and component with its new place: the actions of the navigation and their places, the effects and their dependencies, the markup, keys and classes, the state that a view keeps, the stand-in of the core and its amounts, and the tests. It found one difference: the window asked the core for its status before it asked for the count of Prüfen, where before it asked the other way round. Nothing showed it, and it was settled before the check ran: the hooks of `App` stand in the old order again. Everything else it found the same.

**The check of the views** (`npm run check:views`, which runs no test, here with the Chromium of the container and `--no-sandbox`, since the container runs as root) on the branch: every probe of the window as on `main`, 3 findings, each also found on `main` in the same container (4 there): Konten and the page "Gehalt" of Auswertungen run out sideways at 960 × 600 by 34 and 20 px. Neither view belongs to this section, and the frame around them is drawn as before. Whether a font of the container that the owner's machines do not have is the cause is not known. **The look itself is UNVERIFIED**: no picture of the window was looked at.

**The one run of the check** (`node scripts/check.mjs`, 2026-12-07, as root in a container, on the commit with the code as it stands): links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors and readme ok, `npm test` 371 passed in 49 files, `cargo test` 579 passed, 1 failed, 5 ignored. The one that failed is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, a test of #175's section: root is refused no folder. Run by its name as a user who is not root it passed (1 passed, 584 filtered out). `main` shows the same 579, 1 and 5 in such a container. Before that run only the steps without tests ran: `npm run typecheck`, `npm run lint`, `node scripts/check-errors.mjs`, the count command and `npm run check:views`.

### Decisions that stood in comments

Searched as `knowledge/decision-clean-code.md` says ("A decision that lives only in a comment"): `owner`, `decided`, `chose`, `lesson of`, `rule \d`, a date and the number of an issue, every hit read and held against the decision `CLAUDE.md` routes its topic to. One stood in a comment alone and was moved before the comment went:

- The hill that folds a column: "wie so ein hügel aufbauen, kein kreis" (the owner on 2026-12-01), its shoulders leave the edge line tangentially and it is filled with the color of its column, so it reads as the column bulging out and not as a button laid on it (`EdgeHill.tsx` 1). → `knowledge/decision-views.md`, rule 24

The others stand in a decision already: the top bar as the title bar and the path in it in `knowledge/decision-app-shell.md`, the capsule of one width, the look "Menü", Graphit and the sources in `knowledge/decision-ui-libraries.md`, the pick of the evaluations in `knowledge/decision-evaluations.md`, the picture "Zusammenhang" in its dialog in `knowledge/decision-views.md`. Where a comment held a rule that stays in the code as a why (only the keys scroll an opened list, letters typed within half a second are one word, a job that waits for the model turns no sign, the cause of refused PDFs said in one place), the why stays at its line without its number.

### Faults named, not fixed

None. Nothing read in the section was seen to do wrong. What looks like one was held against its callers and dropped above.

### Named for #185

Kept here by K-core and K-shape, for the issue that reads the window and the commands together: the sums, shares, changes in percent and judgements of better or worse that the charts and their tips reckon from the figures of the core, the count that waits in Prüfen summed from the groups, what counts as being read in the intake, the stage of a job as text, and the 0 of "Ohne Partei" in a jump to "Umsätze".

## Done when

- [x] "Found" lists the findings per file with the rule each breaks, and every one is marked fixed or kept with its reason.
- [x] The count command of #173 run on the section reports no function, file or argument list over a threshold of `knowledge/decision-clean-code.md` that is not listed as kept.
- [x] The comment lines of the section before and after stand in this issue, and a sample of 30 comments that stayed, drawn by the count command, holds none of a kind that goes.
- [x] The tests of the section before and after: the same names or renamed ones, none fewer, the counts in this issue.
- [x] `git diff` of the change shows no changed string between quotation marks in a file outside tests, apart from names of code. `src/bindings.ts` is unchanged.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message. Here it passed but for the one test root cannot pass, which passed by its name as another user ("Counted after").

## When it is done

The issues #173 to #185 run as a chain, and one steering session starts each of them. The owner on 2026-12-05, after #173 had started #174 by itself: "starte bitte du die neuen Sessions, statt jedes mal die Subsession".

1. **This session starts no session.** It does not start #181 and does not work on it.
2. **It ends with a report.** When every item of "Done when" is ticked or marked with what is open, the check passed, the pull request is merged into `main` and the status of this issue stands in `issues/README.md`, the session ends its turn with a few lines: the pull request, what ran and what did not, and what stayed open.
3. **The steering session goes on.** It reads the result on `main` and then starts #181 in a fresh session on the model that issue names.
4. **Where the chain stops.** #181 is not to be started when the check fails and cannot be made to pass, when a rule of #173 turns out to be wrong for this code, or when a branch of other work is open on the files #181 covers. Then the session says so in its report and writes into `issues/README.md` at this issue why the chain stands.

## Out of scope

- The rules themselves and the kinds of comments that stay: #173.
- The other sections: #174, #175, #176, #177, #178, #179, #181, #182, #183, #184.
- Thresholds enforced by the check for good: #185.
- A fault in what the app does: an issue of its own.
- `src/bindings.ts`, `src-tauri/gen/` and the files of `src-tauri/migrations/`: generated or never edited after they were committed (`knowledge/conventions.md`, "Database").
