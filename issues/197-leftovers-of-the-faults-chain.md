# #197 What the faults chain named outside its issues is settled

**Goal:** Every place the sessions of #186 to #196 named under "Found outside the issue, not fixed" is either proved right by a test or fixed, so that nothing they found is kept only in a pull request.
**Requirements**: FA-09, FA-13, FA-35, FA-44, FA-59, FA-99 · **Depends on**: #196

Gathered by the steering session on 2026-12-08 from the pull requests #251 to #264. Each session of the chain changed only what its issue named and wrote down what it saw beside it. Each place was seen in the code or in the dev window. None was run against real data, so each of groups 1 to 5 begins with a test that shows whether it is a fault.

## Required

1. **The mail round hands a failure on.**
   - `mail::reader::ArchiveLedger::paid_before` reads a query that failed as `false`, and `orders_read` reads it as `true`. Neither is a default (D1, as #186 settled for the model).
   - `mail::reader::Reader::round` drops the failure of `tidy`, of the list of mailboxes and of writing the problem of a mailbox. Each is told in the log and, where the owner sees the mailbox, there.
   - The round takes the day of UTC as `since`. It is the owner's day (`days::local_day`), so a mail of the evening is not asked for a day late.
2. **What is caught up at the start does not stop at the first error.**
   - `catch_up_payments` chains `merge_twins`, `recheck`, `pair` and `orders::match_invoices` with `||`, so an error of one skips the rest at every start. Each runs, and each failure is told.
   - `name_by_use` skips `name_chains` and `merge_alike` the same way.
   - `checks::requeue_unchecked` reads its documents outside its transaction, and its comment names a case the foreign key refuses. The read stands inside, the comment says what holds.
3. **The intake and the categories.**
   - `enqueue` in `commands/documents/intake.rs` answers a failed write of the queue as "Das Archiv ist nicht bereit." without a line of the log. The sentence names what failed and the log holds the cause.
   - `categorize::waiting` orders the parties by the count of every booking, also the replaced ones. It counts the bookings that count.
4. **Figures and words in the window.**
   - A share in percent: 2 900 of 20 000 reads 14 %, and a change that rounds to nothing from below reads "-0 %". One rounding, stated in `knowledge/decision-evaluations.md`, and no signed zero.
   - The profile of Steuern writes ", höchstens … im Jahr" after `homeofficeLine`, which says it already when the Homeoffice-Pauschale is capped. The words stand once.
   - Dokumente with no document chosen shows an empty right panel without a word. It is held against `knowledge/decision-views.md` and gets the empty state the map asks for, or the decision says why it stays empty.
5. **Closed sets that still cross the border as text** (point 2 of #196 did not name them): the state of a month of an account, the kind and the expectation of an account by hand, the kind of a hint, of a step of the bridge and of a card of "Zusammen", the check of a row of "Warum?", the role of a message of the chat, who chose a category. Each is a type of the core with the spelling stored and sent before, no migration. `pdfState` reads "bereit" as "no problem": none is none, no word.
6. **The tests.** Many test files write their own `with_ready` (T2). One helper, and the files use it.
7. **The dev answers** hold an order that needs no invoice, so its green dot can be seen in the dev window.
8. **The corpus and the measure command.**
   - A scan of the corpus is drawn by PDFium of the machine that writes it, so the same seed gives the same bytes on one machine only. Either the scan is drawn without PDFium, or `knowledge/decision-corpus.md` says that the bytes hold per machine and the check does not compare them.
   - `--archive` with a path that does not exist creates an empty archive and measures nothing. The path is named and the command ends with an error.
   - The measurements of the model and of the page images are taken again on the corpus of #195 and written into `knowledge/decision-corpus.md`. They need Ollama, so they are taken on the owner's machine.

## Done when

- [x] Each place of groups 1 to 5 has a test that fails on the commit before its fix, or a test that proves it was no fault, with the reason in this issue ("Settled" below). The role of a message of the chat was settled by #205, see group 5.
- [x] No closed set of group 5 crosses as text in `src/bindings.ts`, and the window reads the types, but three that are no closed set, each with its reason under group 5. The role of a message of the chat crosses as `ChatRole` since #205.
- [x] `npm run check:views` gives no finding, and the views changed in group 4 were looked at in pictures of the dev window ("What ran").
- [x] The measurements of group 8 wait for the owner's machine: Ollama did not run on it during this session (group 8).
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Settled

Worked on 2026-12-14 by one session on Opus 5.5 from `main` at `e960820`, the owner away with a free hand. Two subagents wrote the code of groups 5 and 6 and ran nothing, the session ran every check. "Fails before" means: on `e960820` the test fails, or it does not compile because the fault is in the type the fix changed (a `bool` that is now a `Result`, a function that did not exist), which is said at each.

A seam came for the tests of groups 1 to 3: `log::told` keeps what a thread told the log, under `#[cfg(test)]` only, so a test sees that a failure reached the log.

### 1. The mail round hands a failure on, all faults

- **`paid_before` and `orders_read`** of `ArchiveLedger` read a failed query as `false` and as `true`. Both answer `Result<bool, MailError>` now, and their error stops the round before the mail, as `known` does: the mailbox shows "Das Archiv hat nicht geantwortet, der nächste Abruf liest die Mails ab hier wieder." `judge` hands it on. Tests: `mail::reader::tests::an_archive_that_does_not_answer_says_neither_paid_nor_read`, `mail::round::tests::a_payment_the_archive_cannot_say_was_taken_stops_the_round_before_it` (before: the payment was taken as new) and `a_known_mail_of_amazon_the_archive_cannot_say_was_read_stops_the_round` (before: the orders were passed over in silence). Before, none compiles, since the answers were `bool`.
- **`Reader::round`** dropped the failure of `tidy`, of the list of mailboxes and of writing the state of a mailbox. Each is told in the log now, and a round without its list or its runtime ends there. None has a mailbox the owner could see it at: `tidy` cleans the folder `Mail-Eingang` of all mailboxes, a list that failed names no mailbox, and the state that cannot be written is the line the owner would see. Tests: `a_staging_folder_the_round_cannot_tidy_is_told`, `mailboxes_the_round_cannot_list_are_told`, `the_state_of_a_mailbox_that_cannot_be_written_is_told`; before, each finds nothing told.
- **The day a first round reaches back to** was the day of UTC. `since_at` takes the owner's day of the zone of the machine. Test: `a_first_round_reaches_back_from_the_owners_day_not_the_day_of_utc`, at 23:30 UTC in a zone an hour ahead, where the old reckoning gives one day earlier.

### 2. What is caught up at the start does not stop at the first error, two faults and one no fault

- **`catch_up_payments`** and **the merging of parties** in `catch_up_parties` ran their steps chained with `||`. Each step runs and tells its failure in a text of its own now. Tests: `catch_up::tests::every_step_that_merges_parties_runs_and_tells_its_failure` and `every_step_that_matches_paypal_and_orders_runs_and_tells_its_failure`, on an archive whose table the steps read is gone; before, one text was told for all.
- **`checks::requeue_unchecked`**: no fault. The catch-up runs before any worker or command writes, so a document read outside the transaction could not be gone by its insert; and the case its comment named, a document whose file is not known, is one the foreign key of `intake_jobs` refuses. The read stands inside the transaction now, a document without its row is an error, and the comment says what holds. Test: `checks::again::tests::a_job_for_a_document_that_is_gone_is_refused_by_its_foreign_key`, beside the test of the job that stood.

### 3. The intake and the categories, both faults

- **`enqueue`** answered a queue that could not be written as "Das Archiv ist nicht bereit.". `IntakeError` says which: `NotReady` keeps that answer, `Queue` answers "Die Dateien ließen sich nicht in den Eingang legen. Bitte starte Finanzarchiv neu." and logs "Dateien ließen sich nicht in den Eingang legen" with its kind and place. Test: `commands::documents::tests::a_queue_that_cannot_be_written_is_named_and_its_cause_logged`.
- **`categorize::waiting`** counted the replaced bookings too. It counts those that count. Test: `categorize::waiting_tests::the_parties_asked_first_are_those_with_the_most_bookings_that_count`, in a file of its own since `categorize/tests.rs` stands at the length its row keeps.

### 4. Figures and words in the window, all faults

- **A share and a change in percent** are reckoned in whole numbers, rounded once, a half up, from the exact fraction, and a change that rounds to nothing is "0 %" (`knowledge/decision-evaluations.md`, decided on the owner's behalf). 2 900 of 20 000 is 15 %. Tests: `shares::tests::a_share_is_rounded_once_a_half_up_from_its_exact_fraction` and `a_change_that_rounds_to_nothing_from_below_reads_0_without_a_sign`, both held the old figures before; `evaluations::wofuer` held 14 % for the same share and holds 15 %. The dev answers reckon the same way (`halfUp`, `percentOf` of `src/dev/mockArchive.ts`).
- **The profile of Steuern** wrote the cap twice when it applies. `homeofficeWithMax` writes the line with the cap once, capped or not, as the year writes it with " · ". Test: "names the highest Homeoffice-Pauschale of the year once in the profile, capped or not" of `src/taxes/steuern.test.ts`.
- **Dokumente with no document chosen** left the panel of the values empty. It says "Kein Dokument gewählt" as the page beside it does, the line the details of Bestellungen, Umsätze and Wiederkehrend show while nothing is chosen (rule 14, one sentence). Decided on the owner's behalf: each panel says it, since from M on they stand apart. Test: "says in the panel of the values that no document is chosen" of `src/documents/Documents.test.tsx`.

### 5. Closed sets that cross as text

Each of these is a type of the core now, with the spelling stored and sent before, no migration, and a test that holds the spelling:

| Set | Type | Test |
|---|---|---|
| the state of a month of an account | `AccountMonthState` | `account_months::tests::a_month_crosses_the_border_as_the_word_it_was_sent_as_before` |
| the kind and the expectation of an account (Kontoart) | `AccountKind`, `AccountExpects`, and `set_account_kind` takes them | `accounts::tests::a_kind_and_its_expectation_cross_the_border_as_the_codes_they_are_stored_as` |
| the kind of an account by hand ("Konto anlegen …") | `HandKind` | `commands::hand::tests::a_kind_of_account_that_is_none_is_refused_and_not_other` |
| the kind of a hint | `HintKind` | `hints::tests::a_hint_crosses_the_border_as_the_word_it_was_sent_as_before` |
| the kind of a step of the bridge | `BridgeStepKind` | `commands::evaluations::tests::a_step_of_the_bridge_crosses_the_border_as_the_word_it_was_sent_as_before` |
| who chose a category | `CategoryBy` | `parties::overview::tests::who_chose_a_category_is_read_and_sent_as_the_word_it_is_stored_as` |
| "bereit" of PDFium | `ArchiveInfo.pdfProblem`, none when PDFium is bound; `pdfState(null)` reads "bereit" | "is a gray word while it is fine" of `src/settings/steps.test.ts` |

A kind the window sends that is not one of the set is refused by the type before the command runs,, where the commands refused it with a sentence of their own before.

No closed set, so they stay text, with their reason:

- **The kind of a card of "Zusammen"** (`JoinedCard.kind`) is the German word the core writes for the card ("Rechnung", "Buchung", "Konto"), a document's from the word of its kind. The window shows it and never compares it, like the label of a `Mark`.
- **The check of a row of "Warum?"** (`CheckRow.check`) is the id stored in `field_checks.check_id`, which no constraint closes: the ids stand in four modules and an archive holds those an earlier version wrote. The window uses it as the key of a row only.
- **How an account stands against its bank** was already a typed `Mark`; only its doc comment named three words.

**The role of a message of the chat**, settled by #205 once #204 was merged: `ChatRole` of `chat::kept` ("owner", "archive"), stored and sent as before, `ChatMessageRow.role` and `Message.role` take it. Test: `chat::tests::answers::the_role_of_a_message_crosses_the_border_as_the_word_it_is_stored_as`. A word outside the set cannot be stored: the table refuses it by its `CHECK`.

### 6. The tests, settled

`testing::ready_at(dir)` opens an archive at `t0()`, `testing::with_ready` runs on it under its lock as the app takes it, and `testing::with_connection` hands its connection. The 29 test files that wrote `ready` take `ready_at`, two more copies under other names too, and the nine that wrote `with_ready` or matched `Opened::Ready` under a lock take `with_ready` or `with_connection`. The copy in `src-tauri/src/chat/tests.rs` went with #205: `chat::tests`, `chat::tests::way` and `chat::lookups::tests` take `ready_at`. `archive/tests.rs` keeps its `ready(path, now)`, which takes another time.

### 7. The dev answers, no fault

The dev answers hold the order "123-1111111-2222222", which needs no invoice, since #180 (`src/dev/mockArchive.ts`). Bestellungen of the dev window shows it with "Braucht keine Rechnung" and the green dot of "vollständig" (picture of 2026-12-14). Nothing to change.

### 8. The corpus and the measure command

- **A scan of the corpus**: no fault of the check. Its test writes the corpus twice on the machine that runs it, and nothing compares the corpus written on one machine with the one committed. `knowledge/decision-corpus.md` says that the bytes of the five scans hold per machine and that no check may compare them, decided on the owner's behalf against drawing a scan without PDFium.
- **`--archive` with a path that is not there** is refused with the path named and exit code 1. Test: `a_copy_that_is_not_there_is_named_and_refused` of the example `measure`; `a_copy_the_reader_measures_is_taken` takes a file that is there.
- **The measurements of the model and of the page images wait for the owner's machine.** Ollama did not answer at `127.0.0.1:11434` at the start of the session nor at its end, and the session did not start it.

### Decided on the owner's behalf

- A percent is rounded once from the exact fraction, and no "-0 %" (group 4).
- The values of Dokumente say "Kein Dokument gewählt" beside the page (group 4).
- The kind of a card of "Zusammen" and the check of "Warum?" stay text (group 5).
- The scans of the corpus hold per machine (group 8).

### Found beside, not changed

- The kind of a reckoning of Steuern (`TaxReckoningRow.kind`, "amount", "labour" or "noLabour") is a closed set that crosses as text. #196 counts the kinds of Steuern among the open sets and #197 does not name it.

### What ran

- `node scripts/check.mjs`: 1 082 files checked, 0 errors; the core 899 tests of the library passed, 5 ignored, and 7 and 26 of the examples; the window and the scripts 416 tests in 58 files. Its first run stopped at the step "thresholds": the type of `src/money/KindDialog.tsx` had grown `AccountKind` to 68 lines, and the loading of its options became the hook `useOptionsOnOpen`; the second run is the one above.
- `npm run check:views`: 0 findings, 691 s. It ran beside the first check, and the hook of `KindDialog.tsx` came while it ran, a change of the order of its lines that shows nothing else.
- Before them: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `npm run bindings`, `npm run typecheck`, `npm run lint`, `npx vitest run` (416 tests in 58 files), `cargo test` (two expectations of the old rounding and the table the catch-up test of PayPal breaks corrected), and `node scripts/count-code.mjs` on the changed files (nothing over a threshold that is not kept). Pictures of the dev window at 1440 × 900 in dark: Dokumente with nothing chosen, Bestellungen, the profile of Steuern and Auswertungen. UNVERIFIED: the Tauri window itself, Windows and macOS releases.

## Out of scope

- The Tauri window itself on real documents, and the release for Windows and macOS: the owner's look, no code.
- What #196 kept with its reason ("Kept for this border" of `issues/196-window-and-commands-read-together.md`), other than the closed sets of group 5.
