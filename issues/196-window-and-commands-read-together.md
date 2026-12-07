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

- [ ] Each item of "Required" is settled or kept with its reason in this issue.
- [ ] `src/bindings.ts` after `npm run bindings` carries the types of 2 and 3, and the window reads them.
- [ ] `npm run check:views` gives no finding the commit before it does not give.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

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

## Out of scope

- The faults the sections found: #186 to #195.
- The thresholds and the kinds of comments: #173, #185.
