# #196 The window and the commands are read together

**Goal:** What the sections of the block "Clean code" kept at the border between the window and the core, because each could change only its own side, is settled from both sides at once: the core reckons and judges, the window shows, and what crosses the border is a type.
**Requirements**: FA-99 · **Depends on**: #185

Named by the sections #177 to #183 for #185, the issue "that reads the window and the commands together". #185 holds the thresholds and the kinds of comments and changes no code of a section (its "Out of scope"), so it gathered them here on 2026-12-07, on the owner's behalf. Each stands in the issue of its section under "Named for #185" or in "Found" with the reason K-shape, K-core or K-reach, with its places.

## Required

1. **The window holds no business rule (F7).** What the window reckons or judges from the figures of the core moves into the core, and the window shows its answer:
   - the sums, shares, changes in percent and judgements of better or worse of the charts and their tips, of Umsätze and of Auswertungen (#180, #182);
   - the count that waits in Prüfen summed from the groups, and what counts as being read in the intake (#180);
   - the tone and the word of a row and an order, what goes when a document is deleted, when a payment by another person is offered, the order of "Der Reihe nach prüfen" and the question that comes next (#181);
   - the sums and the states of the recurring payments, the state of a month of a payment, the balance at the end of a month and a week, the accounts that agree and the months that lack, when a booking is spending, the lowest balance of the line of Start beside `lowestDay` of the core, the counts of Start, and what an account by hand expects (#182);
   - when a lump sum, a reduction and a part of the bar of Steuern show, the words of the Pauschbetrag, when "Beleg zuordnen" is offered and which value of a document is its amount (#183).
2. **A closed set that crosses the border is a type (D2).** The kind, the state, the payment and the type of file of a document, the key of a question, the status of an export, the stage of a job, the direction of a booking and the fields of a payslip are text in the commands and in `src/bindings.ts` today (#179 to #182).
3. **"None" is no number (D1) and a choice is no flag (F4).** The 0 of "not linked" and of "without a party", in the commands and in a jump to Umsätze, and the flags of the commands (#179, #180).
4. **What the commands read by place and write themselves.** The tuples of the core the commands read by position (N3), the queries that stand in `commands/` and not in the core (F6), and "Art ändern …" of several documents as one call per document (#179, #181).
5. **Nothing twice (S1).** A day in German (`strftime("%d.%m.%Y")`) written in some twenty places of the core (#177, #178), and `id32`, `cents` and `database` written once per file of `commands/` (#179).
6. **The arguments that stay over the threshold for this border.** `ask_chat`, `create_hand_account`, `list_booking_months` and `not_recurring` (K-shape) and `tax_year_into` (K-reach) of `commands/`, and the functions of the core kept by K-reach in "What stays over a threshold" of `knowledge/decision-clean-code.md`. Where one comes under its threshold its row there goes, which the check asks for.
7. **Nothing the app does changes**, but where the issue names it: the same numbers and words in every view, the same files written.

## Done when

- [x] Each item of "Required" is settled or kept with its reason in this issue: parts 1 to 4, and "Kept for this border" in part 4 gathers what stays.
- [x] `src/bindings.ts` after `npm run bindings` carries the types of 2 and 3, and the window reads them (part 3; part 4 added the rows of point 6 the window sends).
- [x] `npm run check:views` gives no finding the commit before it does not give: 0 findings at each part, as on `main`.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message of each part.

## Part 1

The steering session cut this issue into four parts on 2026-12-07, each a session and a pull request of its own, merged before the next begins. Part 1 is point 1 of "Required" for what #180 and #181 named: the charts and their tips in the shared pieces of the window (`src/` outside `money/`, `evaluations/` and `taxes/`), the count that waits in Prüfen, what is being read in the intake, and Dokumente and Prüfen. Part 2 is point 1 for Konten, Umsätze, Auswertungen, Start, Steuern, the chat and Einstellungen, part 3 points 2 and 3, part 4 points 4 to 6 and the close of the issue.

Each place settled moved into the core with a test that holds the number or word the window showed, and the window shows a field of a typed row of `src/bindings.ts`. The dev answers (`src/dev/`) carry the new fields and reckon them as the core does (K-dev of #180).

### Settled

- **What is being read in the intake** (`src/intake/describe.ts` `footLine`, `src/intake/IntakeLine.tsx` `FootButton`): the open jobs less those waiting for the model. → `IntakeOverview.reading` from `jobs::count_busy`, which is that count. Test: `intake::jobs::tests::the_jobs_being_read_are_the_open_ones_but_those_waiting_for_the_model`.
- **The count that waits in Prüfen** (`src/frameHooks.ts` `useWaitingCount`, `src/review/Review.tsx` the overview, and the same sum in `src/start/Start.tsx`, which the new shape reached): the counts of the groups summed. → `review::questions_waiting`, handed as `ReviewGroups.waiting` by `review_groups`. The tray summed the same in the core (`background::waiting`) and uses it too. Test: `the_questions_waiting_count_a_document_asked_for_two_reasons_in_each`.
- **The order of "Der Reihe nach prüfen"** (`inSequence` of `src/review/keys.ts`, `everyQuestion` of `src/review/useReview.ts`): every group asked for its questions, each document once where it is asked first. → `review::sequence` and the command `review_sequence`. The window's test moved into the core: `the_sequence_goes_through_the_groups_in_their_order_and_asks_each_document_once`.
- **The tone and the word of a row** (`rowState`, `rowMark` of `src/documents/describe.ts`), and with them the filter "Zustand" (`hasState`) and the count line (`countsLine`). → `marks::of_document` and `marks::of_state` of the core, handed as `DocumentRow.mark` and `DocumentRow.stateMark` with `Tone` and `Mark` as types. The filter reads both marks: for its five choices that is what the window reckoned. The export wrote the same words with a `match` of its own and takes `marks::of_document` now. Tests: `the_state_of_a_document_is_said_in_the_words_of_rule_11`, `a_filed_invoice_is_marked_by_its_payment`, `a_document_without_a_payment_to_show_is_marked_by_its_state`.
- **The tone and the word of an order** (`orderState`, and `orderCountsLine` by it). → `marks::of_order`, handed as `OrderRow.mark`. Test: `an_order_is_complete_with_an_invoice_or_when_it_needs_none`.
- **When "Von jemand anderem bezahlt …" is offered** (`menuOf` of `src/documents/Values.tsx`), and "Bezahlt über ein Konto ohne Auszüge" with it: a filed invoice open or overdue. → `marks::asks_how_paid` with `Payment::is_unpaid`, handed as `DocumentRow.asksHowPaid`. Test: `only_a_filed_invoice_not_paid_yet_asks_how_it_was_paid`.
- **What goes when a document is deleted** (`deleteConsequences` of `src/documents/describe.ts` with `statementsAmong` of `Documents.tsx` for the chosen documents, and the lists of `DeleteDocumentDialog` of `ValueDialogs.tsx` for the one shown). → `documents::deleting` of the core: `of_chosen` by the command `delete_consequences`, which the dialog asks each time it opens, and `of_one` as `DocumentDetail.deleting`. The window's test moved into the core: `the_bookings_of_a_chosen_statement_go_with_it`, beside `the_bookings_stay_when_no_statement_is_chosen`, `the_statements_among_the_chosen_are_counted_by_their_kind` and `a_statement_shown_goes_with_its_bookings_and_a_paid_document_leaves_its_booking`.

### Kept

- **The sums, shares and changes of the chart pieces and their tips** (`src/ui/Charts.tsx` `StackedBars` its totals, `Bridge` its spans, `MonthDots` its counts of the states, `src/ui/tipLogic.ts` `percentOf`, `changeOf`, `stackColumnTip`, `stackPartTip`, `pairedTip`, `pointTip`, `cellTip`, `bridgeTip`, `dayTip`, `src/ui/chartGeometry.ts` `stack`, `bridge`, `extremes`, `columnsSentence`, `courseSentence`, `pairedSentence`, `gridSentence`). → kept, K-draw (new, on the owner's behalf): a piece of `src/ui/` reckons only from the figures its view hands it and from what it draws. The total of a stack is the height it draws, the share of a part is the part of that height, the difference of a pair, of a point or a cell to the one before is the distance between two marks it draws, the running balance of the bridge is where its columns stand, and the sentence for a screen reader names the highest, the lowest and the sum of what is drawn. None judges better or worse (the tone of a `Change` comes from its caller), none reads a rule of the archive, and the core could reckon them only by knowing how each view hands its figures to a piece: the words of a tip for every mark would stand in every command that feeds a chart. F7 leaves this to the window: "What a view derives for its layout is its own". What a view reckons before it hands a figure to a piece (the change and its tone in `src/evaluations/Overview.tsx`, the sums of Umsätze, the state of a month of a payment) is part 2.
- **The question that comes next** (`questionView` of `src/review/Review.tsx`, "Überspringen" and "Als Nächstes", and `settle` of `src/review/useReview.ts`). → kept: after the order of the sequence moved, both lists the window walks come ordered from the core with each document once, and the next question is the next row of that list, a step through it as J and K are. That a document just answered is not asked again at once is where the walk goes on, no figure and no rule of the archive.
- **The words of a row under its name and of a state** (`rowDetail`, `filingLine`, `stateLabel`, `textStateLabel`, `kindLabel` of `src/documents/describe.ts`): a word per spelling of a closed set the core hands as text. → kept for part 3 (D2): once the set is a type, its word goes with it.

### Decided on the owner's behalf

- K-draw, above: the chart pieces of `src/ui/` keep what they reckon from the marks they draw.
- The marks of a row cross the border as a type, `Mark { tone, label }` with `Tone` of four cases, the vocabulary of rule 11 of `knowledge/decision-views.md` written once in the core (`marks.rs`).
- The dialog of deleting several documents opens once the core answered what goes, so it never shows an empty list first. A failure to ask stands in the dialog.

### Changed on a failure only

Point 7 holds for every answer the core gives. Two places say less when a read fails: a group whose questions cannot be read no longer leaves the others of "Der Reihe nach", the sequence fails whole and says so (D1), and while the detail of a document failed to load its dialog of deleting names nothing that goes or stays.

### What ran

- The one run of the tests was `node scripts/check.mjs` on `684ab5a`, as uid 65534 (`setpriv --reuid=65534 --regid=65534 --clear-groups`) on a clone of the tree owned by that uid, with copies of `CARGO_HOME` and `RUSTUP_HOME` and a `HOME` and `TMPDIR` it can write, as #185 and #195 did. Every step passed, 987 files checked, 0 errors: the core 711 tests passed, 5 ignored (696 in the library, 7 and 8 in the examples), the window and the scripts 407 tests in 57 files. The clone was clean afterwards. The commit after it changes only this file.
- Before it: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run bindings`, `node scripts/check-thresholds.mjs` (0 errors), `node scripts/check-errors.mjs` after each item, and `npm run check:views` on `684ab5a`: 0 findings, as on `main`.
- Playwright screenshots of the dev window at `main` and at this part, compared pixel by pixel: Start, Dokumente (wide, narrow, a document, the orders, the menu of a paid and of an overdue invoice, the filter "Zustand" open and set, deleting one and several), Prüfen, a group, "Der Reihe nach prüfen" and "Überspringen". The same pixels but the turning sign of the intake and a few pixels of anti-aliasing in the first thumbnail of three shots. UNVERIFIED: the dark theme and the other sizes by picture (the check of the views covers them by its rules), the Tauri window itself, Windows and macOS.

### Found

- `ordersLine` of `src/documents/describe.ts` is called only by its test (S3): it judges when an order waits for its invoice, and no view calls it. Left for part 4 or an issue of its own: it is dead, and removing it moves nothing.

## Part 2

Point 1 of "Required" for what #182 and #183 named of Start, Konten, Umsätze, Auswertungen and Steuern (the list stands in the task of part 2: the places of "Named for #185" and of "Found" with K-core, K-shape and K-reach that point 1 names). Each place settled moved into the core with a test of the core that holds the number or word the window showed, written from the window's own code and, where the window had one, its test, which moved with it. The window shows a field of a typed row of `src/bindings.ts`, and the dev answers carry the new fields reckoned as the core does.

### Settled

- **The lowest balance of the line of Start** (`wordsOf` of `src/start/Timeline.tsx`, beside `lowestDay` of the core, which is until the salary). → `StartDaysRow.lowestAheadDay` from `StartDays::lowest_ahead`: the first of the lowest expected balances among the days ahead shown. Test: `days::tests::the_lowest_day_ahead_is_the_first_of_the_lowest_balances_after_today`.
- **The orders without an invoice that Start counts** (`useStartFacts` of `src/start/Start.tsx`). → `OrderRow.lacksInvoice` from `ListedOrder::lacks_invoice`, which `marks::of_order` takes too. Test: `marks::tests::an_order_lacks_its_invoice_until_one_is_linked_or_the_owner_needs_none`.
- **How an account stands against its bank** (`accountState` of `src/money/describe.ts`, read in `Accounts.tsx` for the dot, the word and "N von M stimmen mit der Bank"). → `AccountRow.mark` from `marks::of_account`. The window's test moved: `marks::tests::an_account_agrees_with_its_bank_without_findings_and_with_a_balance_the_bank_printed`.
- **The months that lack** ("Was den Konten fehlt" of `Accounts.tsx`: missing or differing from the bank). → `AccountMonthRow.lacks` from `MonthState::lacks`. Test: `account_months::tests::a_month_lacks_when_its_statement_is_missing_or_differs_from_the_bank`.
- **What an account by hand expects** (`KindDialog.tsx`: the rhythm of a kind was not taken for an account by hand). → `kinds::set` keeps the expectation of an account by hand whatever is sent; the dialog takes the rhythm of the kind for every account and still hides the field of an account by hand. Test: `hand::tests::an_account_by_hand_keeps_its_expectation_whatever_kind_it_is_given`.
- **The state of a recurring payment** (`recurringState` of `src/money/recurrence.ts`, with the hints of two running payments the page loaded itself). → `RecurringRow.mark` from `marks::of_recurring` with `hints::doubled_bookings`; the page asks for the hints no longer. The window's test moved: `marks::tests::a_recurring_payment_says_beendet_doppelt_gestiegen_or_laeuft`.
- **The sums of the recurring payments** (`recurringSums`, read by Wiederkehrend and by Konten). → `list_recurring` answers with `RecurringList`: the payments, `monthCents`, `yearCents` and `running` from `recurring::sums`. The window's test moved: `recurring::tests::the_running_payments_out_are_summed_by_month_and_year`. `src/money/recurrence.ts` and its test went. "Im Jahr" of a payment cut the minus off `perYearText` (`.replace("-", "")`), which the core now hands without its sign. Test: `commands::recurring::tests::a_payment_says_what_it_comes_to_in_a_year_without_its_sign`.
- **The shares of a month of Umsätze** (the line of the shares in `BookingMonths.tsx`, read to a screen reader). → `MonthShare.percent` from `shares::percent`. Test: `shares::tests::a_share_is_rounded_to_whole_percent_as_the_window_rounded_it`.
- **When a booking is spending, and when "Umbuchung nach …" is offered** (`BookingDetail.tsx`). → `BookingDetail.spending` and `BookingDetail.offersMove`; the window still asks that an account by hand exists to move into. Tests: `commands::money::detail::tests::a_booking_is_spending_when_money_goes_out_and_it_is_no_move`, `..::a_move_is_offered_for_a_booking_of_a_statement_whose_other_side_is_not_booked`.
- **The change in percent and which way is better** (`change` of `src/evaluations/Overview.tsx`, for six key figures and for each row of "Wofür"). → `FigureRow.change` and `CategoryShareRow.change` from `shares::change` with `BetterWhen`. Tests: `shares::tests::a_change_says_its_percent_in_tenths_and_whether_it_is_better`, `..::a_change_that_rounds_to_nothing_from_below_keeps_its_minus`, `commands::evaluations::tests::a_key_figure_is_better_up_for_money_in_and_a_balance_and_down_for_money_out`.
- **"Wofür"** (`categoryRows` joined the grid of the steps with the categories of the period, `wofuerBlock` reckoned the share of each and of the recurring payments). → `StepsRow.wofuer` from `evaluations::wofuer` and `StepsRow.fixedPercent`. Test: `evaluations::wofuer::tests::a_category_of_wofuer_has_its_sum_its_share_and_its_change`.
- **The balance at the end of a month, a week and an account** (`figureList` and `balanceBlock` of `Overview.tsx`, `isWeekEnd` also for the five years at XL). → `StepsRow.ends` from `evaluations::ends`, and `BalanceDaysRow.weeks` from `ends::week_ends`. Tests: `evaluations::ends::tests::the_ends_are_the_last_balances_by_month_week_and_account_up_to_the_end_of_the_period`, `..::the_last_day_of_the_days_ends_a_week_when_it_is_not_after_the_end`.
- **The running payments of Auswertungen and the state of each month** (`recurringBlock` filtered and sorted `list_recurring`, `statesOf` marked each month). → `StepsRow.running` with `recurring::months::states`; Auswertungen asks for `list_recurring` no longer. Test: `recurring::months::tests::a_month_is_paid_changed_open_or_nothing`.
- **When a lump sum, a reduction and a part of the bar of Steuern show, and the words of the Pauschbetrag** (`TaxSections.tsx`, `TaxYear.tsx`: by the name of a group and by an amount above nothing). → `TaxGroupRow.lumpSums` and `TaxGroupRow.reduction`, `TaxYearRow.barParts` and `TaxYearRow.pausch` from `taxes::shown`. The Entfernungspauschale of the year and the result of its parts are one reckoning, so the list and the year read one rule. Tests: the four of `taxes::shown::tests`.
- **Which value of a document is its amount** (`MarkedPage` of `src/taxes/TaxEntry.tsx`). → `DocumentValue.theAmount`: the gross amount on a page, else the first amount on one. Test: `commands::document_view::detail::tests::the_amount_of_a_document_is_its_gross_amount_on_a_page_else_its_first_amount_on_one`.

### Kept

- **The counts of Start and of Konten** (the folders and mailboxes with a problem, the accounts with a gap and the orders without an invoice in "Als Nächstes", the accounts that agree, and per account the months missing and differing). → kept, K-count (new, on the owner's behalf): the core judges each row (`problem`, `missingStatement`, `lacksInvoice`, `mark`, `state`) and the window counts the rows of a list it was handed by that judgement, as it shows each. The count is the length of what the core judged, no rule. Moving the counts would merge lookups whose failures Start names one by one.
- **The spending of a day in the lane of Start** (`spendingOf` of `Timeline.tsx`) and its scale. → kept, K-draw: the total is the height of the stack the lane draws, and its tip names that height.
- **The bookings of the chosen party "in diesen Monaten"** (`BookingSide.tsx`). → kept: it counts the rows the window has loaded, which only the window knows. The core would count others, so moving it would change what is shown.
- **"Beleg zuordnen …" below four entries** (`TaxYear.tsx`). → kept: where an action stands is the view's own (`knowledge/decision-views.md`). The count is the length of the list the core handed.
- **The daily balance of Auswertungen cut at the end of the period** (`days.total.filter(until)`). → kept: a cut of the series the core handed at the day the core named. The week ends, which carry a rule, moved.
- **The value of a proof in "Aufstellung" of the chat** (`Breakdown.tsx`). → kept: it matches the amounts of the answer against the text of the values, the place #183 names apart ("the amounts matched to the proofs", `panes.ts`, `Breakdown.tsx`). Taking `theAmount` there would change what is marked where no value matches.
- **A missing balance shown as 0** (`monthEnds`, the balance of an account) and the words of a set the window spells (the names of a lump sum and of a state). → kept for part 3 (D1, D2): the core hands `null` and the type, the window keeps writing what it wrote.

### Decided on the owner's behalf

- K-count, above.
- A share and a change in percent are reckoned in the core in floating point by the steps the window took, so every rounded figure reads as before (`knowledge/decision-evaluations.md`, "A share and a change in percent are reckoned by the core as the window wrote them"). Money stays `Cents`.
- `list_recurring` answers with a list and its sums (`RecurringList`), and what Auswertungen needs of the recurring payments comes with its steps, so the page and the block ask the core once.

### Changed on a failure only

Point 7 holds for every answer. Where the window asked for two things and showed one when the other failed, the core now answers both or fails: Wiederkehrend fails when the hints fail (before it stood without "doppelt?"), and the steps of Auswertungen fail when the balance or the recurring payments cannot be read (before the courses, the week line and the block "Wiederkehrend" stood empty).

### What ran

- The one run of the tests was `node scripts/check.mjs` on `d888c9b`, as uid 65534 (`setpriv --reuid=65534 --regid=65534 --clear-groups`) on a clone of the tree owned by that uid, with copies of `CARGO_HOME` and `RUSTUP_HOME` and a `HOME` and `TMPDIR` it can write, as part 1 did. Every step passed, 991 files checked, 0 errors: the core 734 tests passed, 0 failed, 5 ignored (719 in the library, 7 and 8 in the examples), the window and the scripts 404 tests in 56 files. Part 1 counted 696 in the library and 407 in the window: 23 tests of the core are new, and the three tests of the window that held a rule (`recurrence.test.ts` and the state of an account in `describe.test.ts`) moved into the core. The clone was clean afterwards. The commit after it changes only this file.
- `npm run check:views` on the code as it stands: 0 findings, 687 s, as on `main`.
- Before the one run: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run typecheck`, `npm run lint`, `npm run bindings`, `node scripts/check-errors.mjs` and `node scripts/check-thresholds.mjs` (0 errors) after each item.
- Playwright screenshots of the dev window at `main` and at this part, compared pixel by pixel, at 1440 × 900 and 960 × 600: Start, Konten, Wiederkehrend with and without a payment chosen, Umsätze with and without a booking chosen (one out, one in), Auswertungen, Steuern with and without an entry chosen; and at 2560 × 1440 Start, Auswertungen, Umsätze with a booking, and Steuern 2026 with and without an entry and 2025. All 26 pairs are the same to the pixel. UNVERIFIED: the dark theme and other sizes by picture, Auswertungen at XL (the five years), "Kontoart …" opened, the Tauri window itself, Windows and macOS.

### Found

- A change that rounds to nothing from below reads "-0 %", and a share is the share of a float, so 2 900 of 20 000 reads 14 %. Both are what the window showed and stay so (point 7); the owner may want them otherwise.
- `Orders.tsx` still colours the dot of an order by its invoice and the owner's word beside `OrderRow.mark` (Dokumente, part 1's view). Left for part 3 or an issue of its own.

### Left for the parts after

- Of #183, point 1 named only Steuern for part 2. What #183 named as K-core of the chat and of Einstellungen (the seconds of the lookups, the share in tenths, the amounts matched to the proofs, the newest snapshot, the groups and states of Kategorien, who chose a category, the default of a model, the counts of workers) and the reckoning of `src/taxes/steuern.ts` (one rate or two, the parts of a lump sum, a minus refused) are not in point 1 and wait for the steering session to place.
- Parts 3 and 4 as cut.

## Part 3

Points 2 and 3 of "Required", and what part 2 handed over (the dot of an order). The list of the sets, the "none"s and the flags was made from #179 (D2, D1, F4 and F3 at the border, K-shape), #180 (`describe.ts`, `navigation.ts` of the intake and the jump), #181 (the kind, the state, the payment and the type of a file, the key of a question, the status of an export), #182 (the type of a file, the field of a payslip, the direction of a category, "a missing amount read as 0") and #183 (the direction of a category, the chooser of it), and from the words part 1 and part 2 kept for this part. Each set settled is an enum of the core with `specta::Type`, whose serde names are the spellings the archive stores and the commands sent before, so the archive and its migrations do not change: a value stored as text is still read and written as that text, through the enum. Each has a test of the core that holds every case against its text, and says what a value this version does not know does.

### Settled

- **The kind of a document** (`DocumentRow`, `DocumentCard`, `SenderDocument`, `KindCount`, `NameTemplate`, `set_name_template`, `change_kind`, the answer "Art" of Prüfen). → `DocumentKind`, the core's `kinds::Kind`. Unknown: read as `unknown` (`Kind::from_code`), which the window shows as "Art offen" and files under "Art offen", as it did every text it did not know. Words: the window keeps one exhaustive map (`KIND_WORDS` of `src/documents/describe.ts`), since the core's `Kind::label` is the word in a name ("Dokument" for the unknown kind), not the word of a row and a filter ("Art offen"). Tests: `kinds::border::the_kind_crosses_the_border_as_the_code_it_is_stored_as`, `a_kind_this_version_does_not_know_is_read_as_unknown` (the window's `kindLabel("something new")` moved here).
- **The state of a document** (`DocumentRow`, `DocumentChecks`, `CameInRow`, and `marks::of_state`, `of_document`, `asks_how_paid`, which matched text). → `DocumentState` (`documents::state`): open, filed, waiting, held. Unknown: read as `open`, which the marks and the words said for any other text ("läuft", "noch nicht geprüft"); the CHECK of `documents.state` allows only open, filed and waiting. Words: one exhaustive map in the window (`STATE_WORDS`), the marks in the core as before. Tests: `documents::state::tests` (four).
- **The state of the text of a document** (`DocumentRow.textState`). → `TextState`. Unknown: none, which the window says as "noch nicht gelesen", as before. Words: `textStateLabel`, one exhaustive map.
- **The payment of a document** (`DocumentRow.payment`). → `PaymentState` from `Payment::state`, in place of `Payment::code`. Reckoned each time, never stored, so nothing unknown can arrive. Words: one exhaustive map in the window (`PAYMENT_WORDS`, the words before a day), since the core's `Payment::word` is the word of a mark. Test: `invoices::tests::a_payment_crosses_the_border_as_the_text_the_window_knew`.
- **The type of the file of a document** (`DocumentRow`, `DocumentCard`, `StatementRef`, `LinkedDocument`, `DocumentDetail`). → `FileType` of the core, as #187 reads it from the archive. Unknown: null (`FileType::from_code`), as is the type of a document that is gone and of a statement that names none, which were ""; the window asks for the page of a null as `PageOrMail` already did. No words. Tests: `documents::tests::the_type_of_a_file_crosses_the_border_as_the_code_it_is_stored_as`, `a_type_of_a_file_this_version_does_not_know_is_none`.
- **The key of a question** (`answerKind` of `src/review/keys.ts` read the key for its spellings). → the key is the check and the field of a group (`check:agree gross`): the field makes it no closed set, so it stays text, and the window hands it back as it came and reads it no longer. What the window read from it is `AnswerKind`, handed as `ReviewQuestion.answer` by `review::answer_kind` with the window's rules. Unknown: answered yes, or no and the value, as before. Tests: `review::tests::a_question_is_answered_by_the_kind_its_key_names_as_the_window_read_it`, `a_key_this_version_does_not_know_is_answered_yes_or_no`.
- **The status of an export** (`ExportOutcome.status`, with a `line` none but for "written"). → `ExportOutcome` is an enum tagged by `status`: `Written { line }`, `NotEmpty`, `Cancelled` (D1 of the line too). Never stored. Test: `commands::export::tests::an_outcome_crosses_the_border_with_the_status_the_window_knew`.
- **The stage of a job** (`JobRow.stage`). → `JobStage`, the core's `intake::jobs::Stage`. Unknown: read as `queued` by the jobs, as before ("wartet"). Words: one exhaustive map (`STAGE_WORDS` of `src/intake/describe.ts`). Tests: `intake::jobs::tests::a_stage_crosses_the_border_as_the_code_it_is_stored_as`, `a_stage_this_version_does_not_know_is_none`.
- **The direction of a booking**: two sets. The direction of a category (`CategoryRow`, `add_category`, `Breakdown`, `BreakdownJump`) → `Direction` (in, out); unknown is money out, as `add_category` stores and Einstellungen groups anything but "in". The direction the filter of Umsätze leaves (`BookingFilter`, `BookingJump`) → `BookingDirection` (in, out, moves); the query reads its code. Words: one exhaustive map each in the window, `DIRECTION_WORDS` of `src/settings/steps.ts` (which "Kategorie hinzufügen" now reads too) and `DIRECTIONS` of `src/money/describe.ts`. Tests: `directions::tests` (three).
- **The fields of a payslip** (`SalaryAmount.field`). → `PayslipField`, which `salary::FIELDS` pairs with its German name. Only these nine fields are read, so nothing unknown arrives. Words: the core hands them (`SalaryAmount.label`), as `Mark` does: the name of a column, a line of the chat and a measured line read the same. Test: `salary::tests::a_field_of_a_payslip_crosses_the_border_as_the_code_it_is_stored_under`.
- **The rhythm of "Ist keine"** (the window sent "monatlich", which `Rhythm::from_name` read). → `Rhythm` crosses with the codes `recurring_none` stores; `RecurringRow` carries it and its word (`rhythmName`), and `not_recurring` takes the type. `from_name` and its refusal went. Words: the core hands them (`Rhythm::name`), as Auswertungen and Konten show the same words. Test: `recurring::tests::a_rhythm_crosses_the_border_as_the_code_it_is_stored_as_and_keeps_its_word`.
- **"Not linked"** (`DocumentCard.link` 0 for a candidate). → `Option`, null for a candidate. The test that held the 0 holds the null.
- **"Without a party"** (`BookingFilter.party` and `BookingJump.party` 0 for "Ohne Partei"). → `BookingParty`: `{ of: id }` or `"without"`. Tests: `commands::money::tests::the_party_of_the_filter_is_one_party_or_none_never_the_id_0`, and the test of the parties of Auswertungen hands `Without` where it handed 0.
- **The flags of the commands** (F4): `party` of `set_needs_no_document` and `for_party` of `choose_category` → `Scope` (booking, party); `always` of `move_to_hand_account` → `Moving` (once, always). Tests: `commands::money::scope::tests::a_scope_is_sent_as_booking_or_party`, `commands::hand::tests::a_move_is_sent_as_once_or_always`.
- **The dot of an order** (handed over by part 2: `OrderDetail` coloured it by the invoice and the owner's word). → the tone of `OrderRow.mark`, through `toneDot` of `src/ui/List.tsx`.

### Kept

- **A missing balance drawn as 0** (`monthEnds` of `src/evaluations/Overview.tsx` and the balance of an account there). → kept, K-does: the core hands null already (`StepsRow.ends`), so D1 holds at the border; the course of the key figure and the line of an account draw a figure in every place, and a gap would change the view (point 7).
- **`needs`** of `set_needs_no_document` and of `set_order_needs_invoice`. → kept: it is the value set (a document is needed or not), no choice between two behaviours.
- **`into_non_empty`** of `tax_year_into`. → kept: no argument of a command (the window calls `export_tax_year_anyway`); `tax_year_into` is point 6, part 4's. **The flag of `parties::choose_category`** of the core → kept, K-reach (its row in "What stays over a threshold"); the command hands it `Scope::Party`.
- **Open sets**: the kind of a booking ("Buchungstext", free text of a bank), the source and the reader of a value (a name of a reader or a model), a category and a party (the owner's), the key of a hint (a kind and its subject), the role of a message and the tool of a lookup of the chat (part 4's), the group, the kind and the key of Steuern (`TaxCategoryRow`, `TaxBesideLineRow`, `TaxReckoningRow`, `valuesSource`, part 4's `steuern.ts` and the open categories of the owner) → kept: not named by point 2, or truly open, or part 4's.
- **Closed sets not named by point 2**: the state of a month of an account (`AccountMonthRow.state`), the kind and the expectation of an account by hand (`AccountRow.kind`, `expects`), the kind of a hint (`HintRow.kind`), the kind of a step of the bridge (`BridgeStep.kind`), the kind of a card of "Zusammen" (`JoinedCard.kind`), the check of a row of "Warum?" (`CheckRow.check`). → kept: each is text in `src/bindings.ts` as #182 and #181 named, and point 2 names the sets of a document, a question, an export, a job, a booking and a payslip. Left for part 4 or an issue of their own, in the shape of the sets above.

### Decided on the owner's behalf

- Per set, who says the word: the core where it has the word and more than the window shows it (the fields of a payslip, the rhythm, the marks), the window with one exhaustive map over the union where only the window says it or its word differs from the core's (kind, state, text state, payment, stage, the directions).
- The key of a question stays an opaque text the window hands back; the closed set it carried is `AnswerKind`.
- An "Aufstellung" of the chat says in or out; a move counts as out, as the sum of its months already counted it ("moves" was never set by a lookup).
- A value of a type the bindings refuse before a command runs: `not_recurring` no longer answers "Diesen Rhythmus gibt es nicht."

### Changed on purpose

- An order the owner said needs no invoice has a green dot in its detail, as its row in the list already had ("vollständig"), where the detail drew it gray. The dev answers hold no such order.

### Found

- `stateLabel` and `textStateLabel` of `src/documents/describe.ts` are called only by their tests (S3), like `ordersLine` (part 1). Typed by the unions here, left for part 4 or an issue of its own.
- The arm "failed" of `what_was_done` (the line of a document that came, Start) could never match, the CHECK of `documents.state` allows open, filed and waiting. It went with the type.

### What ran

- The one run of the tests was `node scripts/check.mjs` on `0c822ad`, as uid 65534 (`setpriv --reuid=65534 --regid=65534 --clear-groups`) on a clone of the tree owned by that uid, with copies of `CARGO_HOME` and `RUSTUP_HOME` and a `HOME` and `TMPDIR` it can write, as parts 1 and 2 did. Every step passed, 995 files checked, 0 errors: the core 756 tests passed, 0 failed, 5 ignored (741 in the library, 7 and 8 in the examples), the window and the scripts 404 tests in 56 files. Part 2 counted 719 in the library and 404 in the window: 22 tests of the core are new, and the window lost none (two assertions of a text no type admits moved into the core, `describe.test.ts` hands the kind `unknown` as the core sends it). The clone was clean afterwards. The commit after it changes only this file. A first start of the run stopped before the check began (a `git log` as root in the clone met git's guard of ownership); nothing of the suite ran then.
- `npm run check:views` on `0c822ad`: 0 findings, 681 s, as on `main`.
- Before the one run, after each item: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `npm run bindings`, `npm run typecheck`, `npm run lint`, `node scripts/check-thresholds.mjs` (0 errors), and `node scripts/check-errors.mjs` after the first.
- Playwright screenshots of the dev window at `main` and at `0c822ad`, light, reduced motion, 1440 × 900 and 960 × 600: every view of `VIEWS` of the check of the views (Dokumente with the drop, three documents chosen and a CSV statement, the orders, Prüfen, Konten with a booking and all bookings, Wiederkehrend, Auswertungen with Gehalt and Spartipps, Start and Start crowded, Steuern 2026 and 2024, the chat and a chat, the ten pages of Einstellungen), a group of Prüfen opened and an order chosen. All 66 pairs are the same byte for byte. UNVERIFIED: the dark theme and the other sizes by picture, the dialogs whose commands changed ("Ist keine", "Kategorie hinzufügen", "Umbuchung nach …" with "Künftig immer", "Braucht keinen Beleg", "Für alle von …", "Art ändern …", an export), the changed dot of an order that needs no invoice (none in the dev answers), the Tauri window itself, Windows and macOS.

### Left for part 4

- Points 4, 5 and 6 and the close of the issue, as cut. The closed sets of "Kept" not named by point 2 wait for the steering session to place.

## Part 4

Points 4 to 6 of "Required", what #183 named of the chat, Einstellungen and `src/taxes/steuern.ts` that part 2 did not place, the dead code parts 1 and 3 found, and the close. The places stand in "Named for #185" and "Found" of #177 to #183 (K-shape, K-core, K-reach) and in the parts above. Each query that moved is the same query, each rule that moved has its test in the core, and the window shows what it showed: the dev window was compared to `main` by picture, below.

### Settled

**Point 4, the tuples the commands read by position (N3).** Each became a row of named fields in the core: the value of a depot (`depot::Valued`), the balance a bank printed (`accounts::Printed`), the invoice of an order (`orders::OrderInvoice`), the kind of an account (`kinds::AccountKind`), the balance check of a statement (`statements::BalanceCheck`), the rows of a CSV statement (`layout_b::TableRow`), the balances of all accounts (`balances::Balances`, `DayTotal`), the days of Auswertungen (`steps::Days`, `AccountDays`, `DayBalance`), the spending of the bridge (`steps::CategorySpent`), the weeks of a period (`Period`), the groups of Prüfen (`review::WaitingGroup`), the files a folder left out and its count (`folders::LeftOut`, `FileCount`), the counts of the downloads and of a mailbox (`downloads::Counts`, `mail::reader::Totals`), the checks shown (`checks::StoredOutcome`), the pair of a document (`payments::DocumentPair`), its payer (`invoices::Payer`), the fields of a payslip (`PayslipField::ALL` with `label`), the placeholders of a name (`naming::Placeholder`), the sources of a proof (`chat::Source`, kept in the archive as the pair it was kept as) and the history of the chat (`chat::Turn`). The sum of all accounts on a day, written in `days.rs` and in the figures of Auswertungen, is `balances::total_on` once. Test: `chat::tests::a_proof_is_kept_with_each_source_as_its_kind_and_its_id`, `a_proof_kept_with_a_source_of_no_kind_is_not_read`; the others are held by the tests that read them.

**Point 4, the queries in `commands/` (F6).** None stands in `commands/` outside its tests. The queries of Umsätze, the detail of a booking, the months, the filter, the categories and the lines of a booking or a document moved to `bookings` (new: `bookings/page.rs`, `months.rs`, `detail.rs`, `filter.rs`, `lines.rs`) and `parties::list_categories`; those of the detail, the sender, the list and the twins of a document to `documents/detail.rs`, `sender.rs`, `facts.rs`, `twins.rs`; the table of a CSV statement to `statements/csv_table.rs`; the Aufstellung to `chat/breakdown.rs`; the payments of a recurring payment to `recurring/row.rs`; the documents a template names again to `naming::filed_by_template`; the counts of "Archiv" to `archive/counts.rs`. Each has its test in the core (`bookings::tests` sixteen, `documents::sender::tests` and `documents::detail::tests` four each, `documents::facts`, `twins`, `statements::csv_table`, `chat::breakdown`, `recurring::row`, `naming::tests`, `archive::counts`, `parties::categories::tests`). The SQL of the category that counts for a booking stood twice and is `evaluations::CATEGORY` once.

**Point 4, "Art ändern …" of several.** → `corrections::change_kinds`, one transaction, and the command `change_kinds`; a document refused (a statement with bookings) keeps its kind and the others change, and `kinds_unchanged` writes the line the window wrote (nothing, the reason, or "N von M blieben, wie sie waren."). Tests: `corrections::tests::several_kinds_change_in_one_call_and_a_document_refused_keeps_its_own`, `the_window_is_told_nothing_the_one_reason_or_how_many_stayed_as_it_told_before`.

**Point 5, nothing twice (S1).** A day in German is `days::german`, with `german_or_stored` for a stored text that may be no day and `german_with_time` for the date of a mail; the owner's day of a stored moment is `days::local_day`, which `dates.rs`, `paid_by::owners_day_of` and the detail of a document (`german_day_of`) take. No `strftime` of a German day stands outside `days.rs`. `id32`, `cents32` and a fault of a command (`OrInternal::or_internal`) stand once in `commands/error.rs`; each is `track_caller`, so the log names the line of the command that met it. Tests: the four of `days::tests` on the German day (a day, a day with a time, an empty or broken text, a moment and no moment).

**Point 6, the arguments over the threshold (F3).** Brought under by a row that is a true shape, and their rows in "What stays over a threshold" went: `depot::set_value` (`Valued`), `depot::always` (`OwnersMove`), `export::tax_year` and `tax_year_into` (`export::Target`, which also ends the flag `into_non_empty`), `hand::create_account` and `create_hand_account` (`NewAccount`, `HandAccount`), `recurring::reject` and `not_recurring` (`RecurringKey`, `NotRecurring`), `paid_by::mark` (`WhoPaid`), `parties::choose_category` (`Choice` of a category and a `Scope`, which moved into the core and ends the flag `for_party`), `chat::answer`, `answer_in` and `answer_watched` (`chat::Asking`; `answer_in` went into `answer`) and `ask_chat` (`ChatQuestion`), `chat::kept::add` (only the owner's question was kept through it: `add_question`), `review::store_owner` (`OwnersValue`). The rows of two tests went with them, which the shorter calls brought under 100 lines. The window sends `createHandAccount`, `notRecurring` and `askChat` one object each.

**What #183 named (item 4).** One rate or two, whether the year has one rate, the employer's support and the cap of the Homeoffice-Pauschale (`steuern.ts`) → `Commute.one_rate`, `rates_alike`, `Homeoffice.capped` of `taxes::parts`, and `TaxCommuteRow.employer` none when nothing was paid. Tests: `taxes::tests::a_way_is_reckoned_at_one_rate_within_the_first_kilometres_or_when_the_year_has_one`, `the_homeoffice_pauschale_is_capped_only_above_the_highest_of_the_year`. The counts of workers (`ModelPage.tsx`) → `ModelStatus.mostWorkers` from `MOST_WORKERS`. Test: `intake::jobs::tests::the_owner_sets_from_one_worker_up_to_the_most_and_no_more`. A missing direction read as money out and the groups and words of a direction were settled by the type `Direction` of part 3; the share in tenths is the core's figure written with its comma.

**Dead code (S3).** `ordersLine`, `stateLabel` and `textStateLabel` of `src/documents/describe.ts` and the map `STATE_WORDS` only `stateLabel` read went with the tests that alone called them.

### Kept

- **Four argument lists**, their rows said anew: `categorize::rules::rule_of` (no command calls it any more; its tests hand the party, its name, its side and the categories #177 kept, K-test), `corrections::correct` and `review::answer` (the document with the field or the key names a value or a question of Prüfen, the text or the answer is the owner's; a row of the two alone would be a bag, and 12 and 28 calls of the tests hand them by place), `list_booking_months` (two of its five are the `State`s Tauri hands a command; the window sends the filter, the month to begin at and how many, no part of one another).
- **The seconds of the lookups** (`Answer.tsx`): the sum of the times of the steps the line lists, as the window counts the rows it was handed (K-count). **The newest snapshot** (`lastSnapshot` of `src/settings/steps.ts`): the latest of the list the core handed, no rule of the archive (K-count). **The amounts matched to the proofs** (`panes.ts`): where a mark stands in the text of the answer is the layout of the text, the core hands each proof with its amount; part 2 kept the value of a proof for the same reason.
- **The states of a row of Einstellungen** (`folderState`, `mailboxState`, `modelState`, `pdfState`): the core judges the problem and says it, the window gives the row the word of "a problem or none" (K-count). **The default of a model not listed** (`ModelPage.tsx`): the core says the chosen model is not installed and which is the default, the window places the missing one in its list.
- **A minus refused** (`readProfile`, `assignmentAmounts` of `steuern.ts`): it is part of reading what the owner typed into an amount, as `typedCents` refuses letters; the core takes cents and no other caller hands a negative.
- **Who chose a category** (`categoryMark` of `partyRows.ts`) reads `by` as the text "model": a closed set as text, of the kind part 3 left for an issue of its own (below).

### Decided on the owner's behalf

- A shared helper of the commands is `track_caller` and is called, never passed by its name: passed so, the log would name a line of the standard library. The log of a fault now names the line of the command, where it named the helper of its file.
- `chat::kept::add` became `add_question`: the app kept nothing else through it, and the role is no text handed in.
- The kind of an account by hand still crosses as text in `HandAccount`, as part 3 left it (below).

### Changed on a failure only

- "Art ändern …" of several: a fault of the archive now leaves every kind as it was, where the documents before it had changed.
- A proof kept with a source of a kind this version does not know is not read, so its message shows no marks; only "document" and "booking" were ever kept.
- The date of a mail that is no day of the calendar (a 31st of February) is written as none, where its numbers stood.

### Found

- The line of the Homeoffice-Pauschale in the profile of Steuern (`ProfileForm.tsx`) adds ", höchstens … im Jahr" after `homeofficeLine`, which already says "· höchstens … im Jahr" when the days are capped: the words stand twice then. Not fixed (outside the issue, point 7).
- `pdfState` of `src/settings/steps.ts` compares the core's text with "bereit" to tell a problem: "none" as a word (D1), for an issue of its own.

### Kept for this border

What the four parts kept, each with its reason in its part:

- **K-draw** (part 1): the chart pieces of `src/ui/` reckon only from the figures they draw. **K-count** (part 2): the window counts the rows of a list the core judged. The question that comes next in Prüfen (part 1), the bookings of a party "in diesen Monaten" (part 2, only the window knows what it loaded), "Beleg zuordnen …" below four entries and the daily balance cut at the end of a period (part 2), the value of a proof and the amounts matched to it (parts 2 and 4).
- **A missing balance drawn as 0** (part 3, K-does: the core hands null, a gap would change the view). `needs` of the commands of "Braucht keinen Beleg" and of an order (part 3, a value, no flag).
- **Open sets** that stay text (part 3): the kind of a booking, the source and reader of a value, a category and a party, the key of a hint, the tool of a lookup, the group, kind and key of Steuern.
- **Closed sets not named by point 2**, which stay text and are named for a later issue: the state of a month of an account, the kind and the expectation of an account by hand, the kind of a hint, of a step of the bridge and of a card of "Zusammen", the check of a row of "Warum?" (part 3), the role of a message of the chat, who chose a category, and "bereit" of PDFium (part 4).
- **Four argument lists** with their reasons (part 4, above), and the arguments the tests hand by place (K-test, #185).
- The seconds of the lookups, the newest snapshot, the states of a row of Einstellungen, the default of a model not listed and a minus refused (part 4, above).

### What ran

(The one run of the tests and its counts follow in the commit after it.)

## Out of scope

- The faults the sections found: #186 to #195.
- The thresholds and the kinds of comments: #173, #185.
