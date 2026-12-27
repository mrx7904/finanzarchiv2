# finanzarchiv2 Issues

**This is the only source of status.** The requirements say what is required and which issue implements it, the concept says why. Neither carries status.

Status: `open` · `in progress` · `done` · `deferred`

At most one stage is open. The next stage is cut into issues and begun only after the owner accepted the previous one on real documents (`spec/concept.md`, principle "One open stage").

## Stage 1 Foundation

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#01](001-shell-and-check.md) | The shell on Windows and macOS, and the check | FA-01, FA-02, FA-03 | none | in progress |
| [#02](002-database-and-money.md) | The archive database and exact money | FA-04, FA-05 | #01 | done |
| [#03](003-typed-boundary.md) | A typed boundary between core and UI | FA-06 | #01 | done |
| [#04](004-document-store.md) | Unchanged originals under their hash, in by drop and dialog | FA-07, FA-08 | #02, #03 | done |
| [#05](005-intake-queue.md) | One intake queue that survives a restart | FA-09 | #04 | done |
| [#06](006-pdf-text-and-pages.md) | Text and pages of a PDF in the core | FA-10 | #05 | done: the Mac proved by #82 |
| [#07](007-design-system.md) | The design system, chosen by the owner | FA-11 | #01 | done |
| [#08](008-local-releases.md) | Releases built on the owner's machines | FA-12 | #01, #06 | in progress: the dmg is built and proved on the Mac; its upload and the open after the download wait for the owner |
| [#09](009-corpus.md) | A generated corpus and a measure command | FA-13 | #06 | done |

**Stage 1 is done when the owner installs 2.0 on the Windows PC and on the Mac from a release, drops 20 real PDFs, sees each in the list with its first page, quits in the middle of the import, and after the next start finds every file once.**

**Status:** Accepted in part on Windows on 2026-11-25. The owner imported 135 real files through the dialog into the installed 0.1.0 in about 16 seconds, which the owner called fast: 132 PDFs stored once each under their hash (132 distinct hashes, no row without its file, no partial file, no open job), 131 read with text and 1 marked as a scan, 3 refused with their reason (two CSV statements, one spreadsheet). Then the owner started the app again (its first daily snapshot was written) and dropped three single files on the window: two PDFs already in the archive ended as known and were not stored again, a CSV was refused with its reason. Quitting while an import of new files runs was not reached by the drops (each file was done in less than a millisecond). The owner accepted the process kill test of #05 for it on 2026-11-25 (six kills of a real process in 200 files, every file once). Open: everything on the Mac.

Order of work: #01 first. Then #02, #03 and #07 in parallel. Then #04, #05 and #06, then #08 and #09.

## Stage 2 Reading and review

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#10](010-kind-by-code.md) | The kind of a document by code | FA-14 | none | done |
| [#11](011-values-and-invoice-reader.md) | Values with their source, and invoices read by code | FA-15, FA-16 | #10 | done |
| [#12](012-e-invoices.md) | E-invoices from their XML | FA-17 | #11 | done |
| [#13](013-payslips-by-code.md) | Payslips read by code | FA-18 | #11 | done |
| [#14](014-local-model.md) | The local model reads what code cannot | FA-19 | #11 | done |
| [#15](015-reading-by-image.md) | Reading the page as an image | FA-20 | #14 | done |
| [#16](016-checks-and-filing.md) | Checks decide what is filed by itself | FA-21 | #12, #13, #14 | done |
| [#17](017-review-as-questions.md) | The review as questions | FA-22 | #16 | done |
| [#18](018-names-by-template.md) | Names by template | FA-23 | #16 | done |
| [#19](019-snapshot-after-import.md) | A snapshot after a large import | FA-24 | none | done |

**Stage 2 is done when the owner's archive is read, at most 10 % of its documents wait for the owner, and a sample of 30 documents filed without the owner holds no wrong value.** Decided by the owner on 2026-11-25: documents that pass every check are filed automatically, and stage 2 starts while the Mac part of stage 1 is open.

Order of work: #19 and #10 first, then #11, then #12, #13 and #14, then #15 and #16, then #17 and #18.

## Stage 3 Money

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#20](020-statements-by-code.md) | Statements read by code, each proved by its balance | FA-25 | #16 | done |
| [#21](021-csv-statements.md) | Statements as CSV, CSV before PDF | FA-26 | #20 | done |
| [#22](022-balance-against-the-bank.md) | The balance of each account against the bank | FA-27 | #20 | done |
| [#23](023-moves-between-own-accounts.md) | Moves between own accounts | FA-28 | #22 | done |
| [#24](024-documents-linked-to-bookings.md) | Documents linked to their bookings | FA-29 | #20, #16 | done |
| [#25](025-parties-and-categories.md) | Parties and their categories | FA-30 | #20 | done |
| [#26](026-accounts-and-bookings-view.md) | Accounts and bookings in the window | FA-31 | #22, #24, #25 | in progress (owner's look) |

**Stage 3 is done when every statement of the owner (PDF and CSV) is booked into its account, every account's balance equals the bank's, the moves between own accounts count in no income or spending, and the owner finds each invoice and payslip at the booking that paid it.**

**Status:** Begun on 2026-11-26 on the owner's word ("direkt weiter mit Teil 3") while stage 2 waits for the owner's look at 0.2.1 (the answers "Nein" in "Prüfen" were reworked after the owner tried 0.2.0).

Order of work: #20 first, then #21, #22 and #25, then #23 and #24, then #26.

## Stage 4 Coming in by itself

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#27](027-watched-folders.md) | Watched folders and the inbox folder | FA-32 | #05 | done |
| [#28](028-downloads-folder.md) | The downloads folder | FA-33 | #27, #14 | done |
| [#29](029-gmail-read-only.md) | Gmail, read-only | FA-34 | #05 | done |
| [#30](030-microsoft-365.md) | Microsoft 365 with OAuth in the system browser | FA-34 | #29 | deferred (the owner reads Gmail only, 2026-11-26) |
| [#31](031-invoices-from-mail.md) | Invoices from mail | FA-35 | #29, #14 | done |
| [#32](032-paypal-and-amazon.md) | PayPal and Amazon | FA-36 | #31, #24 | done |

**Stage 4 is done when a document the owner saves, downloads or receives by mail is in the archive without a click, and no mailbox was changed by the app.**

**Status:** Begun on 2026-11-26 on the owner's word ("direkt weiter") while stage 3 waits for the owner's look at its views.

Order of work: #27 first, then #28 and #29, then #30 and #31, then #32.

## Stage 5 Understanding

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#33](033-income-and-spending.md) | Income and spending from the bookings | FA-37 | #23, #25 | done |
| [#34](034-recurring-payments.md) | Recurring payments | FA-38 | #33 | done, the owner checks a sample |
| [#35](035-salary-from-payslips.md) | Salary from the payslips | FA-39 | #13 | done, measured once payslips are in |
| [#36](036-balances-over-time.md) | Balances over time | FA-40 | #22 | done |
| [#37](037-evaluation-variants.md) | Variants of the evaluations, chosen by the owner | FA-41 | #33, #34, #35, #36 | done, A picked for the owner |
| [#38](038-evaluations-view.md) | The view "Auswertungen" | FA-41 | #37, #44, #45 | built, the owner looks |
| [#39](039-savings-hints.md) | Savings hints | FA-42 | #34, #33 | done, the owner checks a sample |
| [#40](040-start-view.md) | The start view | FA-43 | #38, #39, #44, #45 | built, the owner looks |
| [#41](041-taxes.md) | Taxes for the return | FA-44 | #33, #24, #44, #45 | built, the owner looks |
| [#42](042-chat.md) | The chat over the archive | FA-45 | #33, #34, #35, #41, #44, #45 | done, measured by #198: 14 of 44 right with `gemma4:12b-it-qat` on 2026-12-09, the baseline of "A better chat" |
| [#43](043-categories-by-model.md) | Categories by the model | FA-46 | #25, #14 | done |

**Stage 5 is done when the owner sees on "Start" what to do, reads what a year brought in "Auswertungen" with every figure leading to its bookings, collects the return in "Steuern" and gets right numbers from the chat, all on the real archive.**

**Status:** Cut on 2026-11-26 with the owner's answers (all four parts, savings hints added by the owner, the tax situation as in 1.0, the look from variants at real size) and begun on the owner's word ("weiter mit Stufe 5") while stage 4 waits for the owner's look.

Order of work: #33 first, then #43 (added by the owner's answer of 2026-11-26), then #34, #35 and #36, then #37 and #38, then #39 and #40, then #41, then #42.

## The views, brought together

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#44](044-frame-and-navigation.md) | The frame of the views and how one moves | FA-47 | #07, #26 | done |
| [#45](045-pieces-for-the-views.md) | The pieces the views need | FA-48 | #07 | done |
| [#46](046-documents-view.md) | The view "Dokumente" as designed | FA-49 | #44, #45 | built, the owner looks |
| [#47](047-review-view.md) | The view "Prüfen" as designed | FA-49 | #44, #45 | built, the owner looks |
| [#48](048-accounts-and-bookings-view.md) | The views "Konten" and "Umsätze" as designed | FA-49 | #44, #45 | built, the owner looks |
| [#49](049-settings-view.md) | The view "Einstellungen" | FA-50 | #44, #45 | built, the owner looks |
| [#50](050-views-of-stage-5.md) | The views of stage 5 in the frame | FA-51 | #44, #45, #51 | done, the owner looks |
| [#51](051-check-of-the-views.md) | A check that every view keeps the rules | FA-52 | #46, #47, #48, #49 | done |
| [#52](052-recurring-payments-page.md) | The page "Wiederkehrend" under Konten | FA-49 | #34, #48 | built, the owner looks |
| [#53](053-fitting-a-view.md) | Fitting a view: widths, the rail, folded columns, the size | FA-53 | #44, #45, #46, #48, #51 | built, the owner looks |
| [#54](054-reading-and-focus.md) | Reading a document large, and the focus of "Prüfen" | FA-54 | #46, #47 | built, the owner looks |

**The views are brought together when the owner works through a week of real documents in the installed app, from Start to Prüfen, Dokumente, Konten and Einstellungen, and finds every action where the map puts it, in light and dark, and `npm run check:views` passes.**

**Status:** Cut on 2026-11-27 from the draft the owner went through as pictures ("Gefällt mir sehr gut", `knowledge/decision-views.md`). Not begun: the owner finishes the functions first and brings the frontend together after. It is no stage of `spec/concept.md` but the work that joins the stages in the window, so it does not wait for stage 5 to be accepted.

Order of work: #45 and #44 first, then #46, #47, #48 and #49 in any order, then #51 and #54, then #53, then #52 once #34 is done. #53 and #54 were added on 2026-11-27 on the owner's question about usability ("Elemente von der Größe her anpassen, ein/ausklappen, Fokusmodus"). #38, #40, #41 and #42 build their views after #44 and #45, #50 holds them to the map.

## After the first look

Faults and gaps found when 0.7.0 was read against the requirements, the concept and what 1.0 could do.

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#55](055-page-stands-still.md) | The page of a document stands still | FA-55 | #54 | built, the owner looks |
| [#56](056-wheel-through-pages.md) | Through the pages of a document by the wheel | FA-56 | #55 | built, the owner looks |
| [#57](057-pages-and-mark-in-review.md) | Every page and the right mark in "Prüfen" | FA-57 | #55 | built, the owner looks |
| [#58](058-jump-to-one-booking.md) | A jump leads to the one booking | FA-58 | #48, #50 | built, the owner looks |
| [#59](059-failures-show.md) | Failures show, and an answer that is overtaken does not count | FA-59 | #46, #48 | built, the owner looks |
| [#60](060-window-stays-fluid.md) | The window stays fluid while the archive works | FA-60 | #55 | in part: the start time and the import on the owner's archive blocked, they need the app started on the owner's archive |
| [#61](061-correcting-at-the-document.md) | Correcting a value and the kind at the document | FA-61 | #46, #47 | built, the owner looks |
| [#62](062-finding-documents.md) | Finding a document by what stands in it | FA-62 | #46 | built, the owner looks |
| [#63](063-open-invoices-and-missing-documents.md) | Invoices open and paid, bookings without a document | FA-63 | #24, #46, #48 | built, the owner checks a sample of 10 |
| [#64](064-filters-of-bookings.md) | The filters of "Umsätze": a month, a range, the direction, an amount | FA-64 | #48 | built, the owner looks |
| [#65](065-evaluations-complete.md) | "Auswertungen" shows what the core already knows | FA-65 | #38, #39 | built, the owner looks |
| [#66](066-parties-in-settings.md) | Parties in the window | FA-66 | #25, #49 | built, the owner looks |
| [#67](067-model-and-trash.md) | The model, its setup and the Papierkorb in Einstellungen | FA-67 | #49 | built, the owner looks |
| [#68](068-bookings-by-hand.md) | Accounts without statements, and the opening balance | FA-68 | #48 | built, decided on the owner's behalf: accounts without statements, bookings by hand, "Umbuchung nach …", "Startsaldo …"; the owner looks |
| [#69](069-export.md) | Taking a list and the documents of a tax year out of the archive | FA-69 | #41, #46, #64 | built, the owner looks |
| [#70](070-log-and-one-instance.md) | A log file and one instance | FA-70 | none | built, the owner looks |
| [#71](071-running-in-the-background.md) | The archive fills while the window is closed | FA-71 | #70 | built, decided on the owner's behalf: both switches, off at the start, the tray and the daily snapshot of a running app; seen after a restart open |
| [#72](072-handling-documents.md) | Handling documents: the drop, the keys, several at once | FA-72 | #46, #48, #61 | built, the owner looks |
| [#73](073-what-belongs-together.md) | What belongs together, as one picture | FA-73 | #58, #66 | built, the owner looks at a real invoice paid through PayPal |
| [#74](074-choosing-from-a-list.md) | A field that chooses from a list looks like the app | FA-74 | #45 | built, the owner looks |

**This block is done when the owner works through a week of real documents in the installed app without one of the faults of #55 to #60, and finds each function of #61 to #73 that was built where its issue puts it.**

**Status:** Cut on 2026-11-27 on the owner's word ("Bitte erstelle eine ausführliche Analyse mit neuen Issues", then "schau auch mal noch nach Funktionalitäten, ob Usability oder Feature, die noch fehlen und lege dafür ebenfalls neue Issues an"). Like the views it is no stage of `spec/concept.md`. #55 was reproduced, the other faults were found by reading the code and are to be seen in the window by their issue. #68 and #71 wait for the owner's word before they begin.

Order of work: #55 first, then #56, #57 and #59, then #58 and #60. After the faults: #74 (reported by the owner on 2026-11-27, before #64 uses the piece), then #70, then #61, #62 and #64, then #63, #65, #66 and #67, then #69 and #72, then #73, and #68 and #71 once the owner decided. #73 and the dragging of a page in #56 were added on 2026-11-27 on the owner's question about a canvas.

## The first look on the Mac

Faults and gaps found when 0.7.0 was built, started and read on the Mac, against the open issues and what 1.0 could do.

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#75](075-menu-and-keys-of-the-mac.md) | The menu bar and the keys of the Mac | FA-75 | #44, #56 | built: the German menu bar, its entries on the keys' code, the pinch and the Dock, compiled and read on the Mac; seen in the window UNVERIFIED, the owner looks |
| [#76](076-a-model-that-fits-the-machine.md) | A model that fits the machine, and reading without one | FA-76 | #67 | built: reading without the model, the waiting told apart, three models measured on the Mac and the default per memory; the owner looks |
| [#77](077-archive-whole-at-the-end.md) | The archive file is whole when the app ends | FA-77 | none | built, the end in the installed app to be seen, UNVERIFIED on the Mac |
| [#78](078-folders-take-what-the-archive-reads.md) | A watched folder gives only what the archive reads | FA-78 | #27 | built, the cloud placeholder UNVERIFIED on the Mac |
| [#79](079-permissions-of-macos.md) | The permissions of macOS, and a signature that stays | FA-79 | #08 | in part: the reasons of the folder questions, a refused folder and keychain told, the README; the signature and its measurement wait for the owner |
| [#80](080-quick-search-asks-the-core.md) | The quick search asks the core | FA-80 | #58, #62 | built, the owner looks |
| [#81](081-readme-says-what-the-app-can.md) | The README says what the app can do | FA-81 | none | done |
| [#82](082-mac-release-reads-pdfs.md) | The release of the Mac reads PDFs | FA-82 | #06, #08 | built: the entitlement against library validation, the dmg reads 48 of 48, the release probes the app from the dmg; the step on Windows UNVERIFIED, the owner looks |
| [#83](083-check-holds-on-the-mac.md) | The check holds on the Mac | FA-83 | #27 | done: the cause proved on the Mac (late reports restarted the wait), 30 of 30 and 5 of 5 there and on Windows |

**This block is done when the owner installs a release on the Mac, reads the real archive there with a model that fits the Mac, works through a week of documents with the menu and the keys of the Mac, and an update asks for no permission again.**

**Status:** Cut on 2026-11-28 on the owner's word ("Bitte analysiere Finanzarchiv auf dem Mac", then "Lege danach weitere Issues an"). On that day the check passed on the Mac once (242 tests of the core, 167 of the window) and failed at later runs on two tests of the watcher, which is #83, the app read the generated corpus in an archive of its own, and the owner's archive of the Mac was read as counts only. A release was built on the Mac for the first time (a dmg of 11.6 MB), and the app in it refused every PDF, which is #82. #76, #77, #82 and #83 were seen on the Mac, the others were found by reading the code and are to be seen in the window by their issue. The window itself could not be looked at by the session, so the Mac parts of #01, #06 and #08 stay open for the owner. #79 waits for the owner's word on the signature.

Order of work: #83 first, since every other change has to pass the check on the Mac, then #82, since no release of the Mac is of use without it, then #77, then #76 after #67, then #78 and #81, then #75 after #56, then #80 after #58 and #62, and #79 with the next release built on the Mac.

## Asked by the owner after the first look on the Mac

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#84](084-layout-from-13-inches-to-5k.md) | A larger screen shows more: the four steps of a view and the pieces they are drawn with | FA-84 | #44, #45, #53, #74 | built, the owner looks and reads the room on his screens |
| [#85](085-payslips-read-and-evaluated-right.md) | Payslips are read and evaluated right | FA-85 | #13, #35 | in part: the owner's payslips collected, read by code and filed when their sum adds up (38 of 39), payout and refund fields of their own; private corpus, corrected slips, payments once a year and "Steuern" open |
| [#86](086-evaluations-in-four-steps.md) | "Auswertungen" in four steps | FA-86 | #84, #64, #65 | built, the owner looks; measured on his archive open |
| [#87](087-bookings-in-four-steps.md) | "Umsätze" in four steps | FA-87 | #84, #58, #64 | built, the owner looks |
| [#88](088-documents-in-four-steps.md) | Dokumente in four steps | FA-88 | #84, #56, #61, #62, #63, #73 | built, the owner looks; measured on his archive open |
| [#89](089-start-in-four-steps.md) | Start in four steps: the days around today on one line of time | FA-89 | #84, #40, #34, #36, #63 | built, the owner looks; measured on his archive open |
| [#90](090-chat-in-four-steps.md) | The chat in four steps, after the model of Claude Desktop | FA-90 | #84, #42, #58, #64 | in part: built, the owner looks; the split by recipient and the light months of an "Aufstellung" open |
| [#91](091-accounts-in-four-steps.md) | Konten in four steps: every account against the bank, month by month | FA-91 | #84, #48, #22, #23, #36, #58 | in part: built, the owner looks; "Auszug hinzufügen" with its account and month open |
| [#92](092-taxes-in-four-steps.md) | Steuern in four steps: the return as its forms, each amount with its reckoning | FA-92 | #84, #41, #58 | built, the owner looks |
| [#93](093-a-month-shown-twice.md) | A month of "Umsätze" is never shown twice | FA-87 | #87 | done |
| [#94](094-values-of-a-document-shown-whole.md) | The values of a document are shown whole | FA-88 | #88, #61 | done |
| [#95](095-start-keeps-its-line.md) | Start keeps its line when a day is crowded | FA-89 | #89 | done |
| [#96](096-a-long-list-scrolls.md) | A long list scrolls and stays where it was scrolled | FA-74 | #74 | done |
| [#97](097-overlapping-csv-exports.md) | Two CSV exports that overlap count each booking once | FA-26 | #21 | done |
| [#98](098-one-shop-one-party.md) | One shop is one party, a reference is none | FA-30, FA-46 | #25, #43, #66 | done |
| [#99](099-kinds-of-papers.md) | Papers without money have kinds of their own | FA-14, FA-21 | #10, #17 | done |
| [#100](100-what-a-small-model-reads.md) | What a small model reads is taken kindly and checked by rules | FA-19, FA-46 | #14, #43, #76 | done |
| [#101](101-bookings-use-their-width.md) | "Umsätze" use the width they have | FA-87, FA-91 | #87, #91 | done |
| [#102](102-csv-statements-as-a-table.md) | A statement exported as CSV is shown as a table | FA-26, FA-54 | #21, #54 | done |
| [#103](103-the-sender-of-a-marketplace-invoice.md) | A marketplace invoice gets its seller as sender and its item as topic | FA-16, FA-23 | #11, #18 | done |
| [#104](104-tooltips-in-the-evaluations.md) | Every mark of a chart tells its figure on hover and focus | FA-86, FA-84 | #86, #84 | done |
| [#105](105-card-settlements-and-fees.md) | A card's settlement is no fee, a fee is no shop | FA-46 | #43, #98, #100 | done |
| [#106](106-the-bar-flush-with-the-panels.md) | The controls of the top bar end where the panels end | FA-84 | #84, #86 | done |
| [#107](107-accounts-polished.md) | Konten polished | FA-87, FA-91 | #87, #91 | done |
| [#108](108-moves-found.md) | Moves between own accounts are found, also alone | FA-28 | #23, #97 | done |
| [#109](109-payslips-proved-by-their-sum.md) | A payslip proved by its sum needs no model | FA-18, FA-21 | #85 | done |
| [#110](110-names-of-senders.md) | A sender or an employer is named as a person would | FA-16, FA-18, FA-23 | #103 | done |
| [#111](111-more-bookings-categorised.md) | More bookings get their category | FA-46 | #43, #100, #105 | done |
| [#112](112-years-and-periods.md) | A dropdown of the years and a switch to a period | FA-86, FA-37 | #86 | done |
| [#113](113-what-waited-in-pruefen.md) | What waited in "Prüfen" without need is filed | FA-14, FA-21 | #99, #100, #109 | done |
| [#114](114-settings-polished.md) | Einstellungen polished | FA-50 | #49 | done |
| [#115](115-overlapping-statements-reckon-whole.md) | A statement reckons with every booking printed on it | FA-27 | #97, #91 | done |
| [#116](116-card-shops-and-other-spending.md) | Card payments at a till belong to their shop, "Sonstige Ausgaben" is the last choice | FA-30 | #111, #105 | done |
| [#117](117-party-twins.md) | Parties that are one stand as one | FA-30 | #98, #110, #116 | done |
| [#118](118-papers-named-and-dated.md) | Every document is dated and named, the recipient is never its sender | FA-18, FA-15 | #99, #110 | done |
| [#119](119-sidebar-handle.md) | The sidebar and the values fold by a hill on their edge | FA-53 | #53 | done |
| [#120](120-list-shows-the-document-date.md) | The list shows the date of the document | FA-62 | #62, #118 | done |
| [#121](121-shopping-and-electronics.md) | Retailers and electronics get a category of their own | FA-30 | #116 | done |
| [#122](122-newer-statement-counts.md) | Of overlapping statements the newer one counts | FA-26, FA-27 | #97, #115 | done |
| [#123](123-remove-account-by-hand.md) | An account made by hand can be removed | FA-68 | #68 | done |
| [#124](124-hill-everywhere.md) | Every column at the right folds by the hill | FA-53 | #119 | done |

**This block is done when the owner opens "Auswertungen", "Umsätze", Dokumente, Start, the chat, Konten and Steuern on the MacBook Air, the 1440p screen, the 4K screen and the wide 5K screen and finds on each what its draft shows, with every figure leading to its bookings, Start shows the days around today on one line of time, the chat opens what an answer worked out beside the talk, and the salary of the last full year stands right in "Auswertungen" with at most one payslip in ten waiting.**

**Status:** Cut on 2026-11-28 on the owner's word ("Layout overhaul", "optimiertere Erfassung von Gehaltsabrechnungen", "Bitte lege dafür auch Issues an"). #84 was cut anew on the same day after the owner saw drafts at real size and asked for more than wider views ("mehr Informationen, sinnvoll, gut skaliert auf die verschiedenen Anzeigegrößen", "denk vielleicht sogar nochmal neu"): a view now has four steps, S, M, L and XL, and shows more with each. The twelve drafts the owner went through lie in `docs/entwurf-layout/`. #84 builds the steps, the chart pieces and the check, #86, #87 and #88 the three views. #89 and #90 followed on the same day on the owner's question ("wie siehts aus mit dem AI Chat und den restlichen Seiten?"): Start and the chat, each drawn from its own task and not from the pieces of the three views ("Das sollte schon zur jeweiligen Page passen"), the chat after the model of Claude Desktop on the owner's word. Their eight drafts lie in the same folder. #91 and #92 followed last ("Jetzt noch Konten und Steuern entwerfen"), with two rules of their own from the owner's word on the drafts: no gap at the bottom of a view, and the smallest step the sharpest. #85 begins by collecting with the owner which payslips went wrong, since none is in an archive that was measured.

Order of work: #85 after #76 on the Mac, so the payslips are read at all, and before #65 draws the page "Gehalt". #84 after #74. Then #87 after #58 and #64, then #86 after #65, and #88 last, after #56, #61, #62, #63 and #73, since its larger steps show what those build. #89 after #63, so an overdue invoice can be told, and #90 after #58 and #64, so a source can lead to its bookings and back. Both can be built beside #86 to #88, they share no view with them. #91 and #92 after #58, each beside the others. #91 shows an account without statements only as #68 makes it.

## The bug hunt of the night to 2026-12-02

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#125](125-move-halves-go-with-their-pair.md) | A half of a move the app made goes with its pair | FA-28 | #23, #108 | done |
| [#126](126-reading-again-keeps-decisions.md) | Reading a statement again keeps the owner's decisions | FA-25, FA-15 | #20, #32, #122 | done |
| [#127](127-opening-day-of-an-account-by-hand.md) | A booking by hand on the opening day counts | FA-68, FA-27 | #68 | done |
| [#128](128-tax-amounts-and-sums.md) | Tax amounts are read as German amounts and counted once | FA-44, FA-92 | #41, #92 | done |
| [#129](129-delete-says-what-goes.md) | Deleting says truly what goes, and goes whole | FA-72, FA-59 | #72 | done |
| [#130](130-bookings-by-hand-dialogs.md) | The dialogs of bookings by hand keep what is typed | FA-68 | #68 | done |
| [#131](131-umsaetze-filters-and-months.md) | Umsätze keeps its months and filters together | FA-64, FA-87 | #64, #87 | done |
| [#132](132-konten-months-right-and-fresh.md) | Konten shows each month right and current | FA-91, FA-27, FA-28 | #91, #108 | done |
| [#133](133-start-figures-to-the-salary.md) | Start reckons to the salary from what is known | FA-43, FA-89 | #89 | done |
| [#134](134-chat-answers-and-panes.md) | The chat checks every amount and shows its own chat | FA-45, FA-90 | #44, #90 | done |
| [#135](135-evaluations-bridge-and-groups.md) | The evaluations add up across accounts and categories | FA-37, FA-41, FA-86 | #86 | done |
| [#136](136-hints-from-cancellations.md) | A cancellation hint needs a cancellation | FA-42 | #42 | done |
| [#137](137-payslip-links-and-corrections.md) | Corrections hold the links they should | FA-29, FA-61, FA-85 | #24, #61 | done |
| [#138](138-dokumente-after-a-change.md) | Dokumente follows a change of kind and reads large on its own | FA-72, FA-54, FA-61 | #54, #72, #99 | done |
| [#139](139-pruefen-current.md) | Prüfen and its count stay current | FA-22, FA-47 | #22, #99 | done |
| [#140](140-the-local-day.md) | Today is the local day everywhere | FA-05, FA-47 | #01 | done |
| [#141](141-small-fixes-of-the-night.md) | Small fixes of the bug hunt | FA-47, FA-74 | — | done |
| [#142](142-mail-survives-a-broken-round.md) | Mail survives a broken round | FA-34, FA-35 | #29, #31 | done |
| [#143](143-folders-queue-what-they-mark.md) | Watched folders queue what they mark | FA-32, FA-33, FA-78 | #78 | done |
| [#144](144-a-statement-that-does-not-add-up.md) | A statement that does not add up is asked in Prüfen | FA-21, FA-22, FA-25 | #20, #99 | done |
| [#145](145-the-owners-kind-stays.md) | The kind the owner chose stays | FA-14, FA-20, FA-21 | #99 | done |
| [#146](146-intake-keeps-going.md) | The intake keeps going and counts right | FA-09, FA-70 | #09, #70 | done |
| [#147](147-categories-by-their-id.md) | Rules keep their categories, a model error is no answer | FA-30, FA-46 | #43, #121 | done |
| [#148](148-merges-respect-the-owner.md) | Merging parties respects what the owner decided | FA-30, FA-66 | #98, #117 | done |
| [#149](149-a-booking-category-of-none.md) | "Keine" for a booking and splitting a spelling work | FA-30, FA-31 | #25, #117 | done |
| [#150](150-paypal-pairs-right.md) | A PayPal payment pairs with its own invoice | FA-36 | #32 | done |
| [#151](151-night-review.md) | What the review of the night's fixes found | FA-47, FA-26, FA-45, FA-30 | #123 to #150 | done |

**Status:** Cut on 2026-12-02 from the findings of six agents that read the code area by area at the owner's word. Each issue groups the findings of one place; the most harmful first.

## What the first round through the mail showed

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#152](152-mail-documents-read-right.md) | What comes by mail is read right | FA-14, FA-16, FA-19, FA-21, FA-22, FA-35 | #31, #142 | done |
| [#153](153-the-rest-of-the-mail.md) | The rest of what waited from the mail | FA-14, FA-16, FA-21, FA-36 | #152 | done |
| [#154](154-senders-of-mail.md) | A mail is named by its sender, not by its head | FA-16, FA-23, FA-36 | #152, #153 | done |
| [#155](155-split-text-and-included-tax.md) | A text layer split inside its words is read whole, a tax included without its rate adds up | FA-10, FA-14, FA-16, FA-21 | #152, #153 | done |
| [#156](156-fewer-link-questions.md) | A booking that surely paid a document is linked without asking | FA-29, FA-36 | #24, #32, #150, #155 | done |
| [#157](157-names-of-senders.md) | A sender is named as a person would, not by an address or a label | FA-16, FA-23, FA-36 | #110, #118, #154, #155 | done |
| [#158](158-open-after-the-mail.md) | What stays open after the work on the mail | FA-29, FA-35, FA-47 | #152 to #157 | done: the mail in Umsätze, chat and Steuern, the search over mended text, the firm of a document named by its addresses; a mail round cut by its time and Windows left to the owner |

**Status:** Cut on 2026-12-02 from the owner's running app at the owner's word ("prüfe bitte mal die Probleme, die dabei auftreten"): each cause of a document from mail that waited was traced to its line of code.

## What the owner saw after reading everything anew

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#159](159-kinds-of-accounts.md) | An account says what statements it expects | FA-93, FA-91, FA-27, FA-43 | #68, #91, #132 | built, the owner looks |
| [#160](160-a-depot-by-hand.md) | A depot kept by hand | FA-94, FA-68, FA-28, FA-37, FA-40 | #68, #159 | built, the owner looks |
| [#161](161-time-of-a-mail-round.md) | Where the time of a mail round goes is measured | FA-95, FA-35, FA-70 | #31, #70, #152 | built, measurement open |
| [#162](162-a-faster-mail-round.md) | A mail round does no work it does not need | FA-95, FA-35, FA-19 | #161 | built, measurement open |
| [#163](163-receipts-invoices-and-bookings.md) | Receipts, invoices and bookings link where a person would | FA-29, FA-36, FA-22 | #156, #161 | built, measurement open |
| [#164](164-settings-drafted-in-four-steps.md) | Einstellungen drafted in four steps, chosen by the owner | FA-96, FA-50, FA-84 | #49, #84, #114 | done |
| [#165](165-settings-in-four-steps.md) | Einstellungen in four steps | FA-96, FA-50, FA-49, FA-84 | #164 | built, the owner looks |
| [#166](166-paid-by-someone-else.md) | An invoice someone else paid | FA-97, FA-29, FA-21, FA-37 | #24, #63, #163 | built, the owner looks |
| [#167](167-what-the-open-invoices-showed.md) | What the open invoices showed | FA-29, FA-36, FA-22 | #105, #156, #163 | done |
| [#168](168-the-last-open-invoices.md) | The last open invoices that were paid | FA-29, FA-36 | #163, #167 | done |
| [#169](169-dates-of-documents.md) | A document's date is plausible or asked | FA-16, FA-22 | #152, #155, #163 | done |
| [#170](170-fewer-questions.md) | Prüfen asks only where a person would have to | FA-21, FA-29, FA-36, FA-22 | #163, #167, #168, #169 | built, measurement open |
| [#171](171-moves-found-whole.md) | Moves between own accounts are found whole | FA-28, FA-37 | #23, #108, #160 | built, measurement open |
| [#172](172-start-expects-in-spans.md) | Start expects in spans and windows, and awaits the next payslip | FA-98, FA-89, FA-43 | #89, #133, #34, #35 | built, the owner looks |

**Status:** Cut on 2026-12-02 at the owner's word, after the archive was emptied to be read anew: four things the owner noticed, each traced to its code. Order of work: #159, then #160; #161 before #162 and #163; #164 before #165. The three lines are independent of each other.

## Clean code

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#173](173-clean-code-rules.md) | The rules of clean code and of a needed comment, written down and countable | FA-99, FA-100 | none | done |
| [#174](174-clean-core-reading.md) | The core that reads a document is clean | FA-99, FA-100 | #173 | done |
| [#175](175-clean-core-intake.md) | The core that takes documents in is clean | FA-99, FA-100 | #173 | done |
| [#176](176-clean-core-checks-and-links.md) | The core of checks, review and links is clean | FA-99, FA-100 | #173 | done |
| [#177](177-clean-core-accounts-and-parties.md) | The core of statements, accounts and parties is clean | FA-99, FA-100 | #173 | done |
| [#178](178-clean-core-understanding.md) | The core of the evaluations, taxes and the chat is clean | FA-99, FA-100 | #173 | done |
| [#179](179-clean-core-commands.md) | The commands are clean | FA-99, FA-100 | #173, #174, #175, #176, #177, #178 | done |
| [#180](180-clean-window-frame-and-pieces.md) | The frame and the pieces of the window are clean | FA-99, FA-100 | #173 | done |
| [#181](181-clean-window-documents-and-review.md) | Dokumente and Prüfen are clean | FA-99, FA-100 | #173, #180 | done |
| [#182](182-clean-window-money.md) | Konten, Umsätze, Auswertungen and Start are clean | FA-99, FA-100 | #173, #180 | done |
| [#183](183-clean-window-taxes-chat-settings.md) | Steuern, the chat and Einstellungen are clean | FA-99, FA-100 | #173, #180 | done |
| [#184](184-clean-scripts-and-examples.md) | The scripts, the examples and the build files are clean | FA-99, FA-100 | #173 | done |
| [#185](185-clean-code-kept.md) | Clean code is counted whole and kept by the check | FA-99, FA-100 | #173, #174, #175, #176, #177, #178, #179, #180, #181, #182, #183, #184 | done |
| [#186](186-failed-query-is-no-default.md) | A query that fails is told, never read as the default | FA-15, FA-19 | #174 | done |
| [#187](187-faults-found-reading-the-intake.md) | The faults found while the intake was read are settled | FA-04, FA-09, FA-32, FA-35 | #175 | done |
| [#188](188-faults-found-reading-checks-and-links.md) | The faults found while the checks and the links were read are settled | FA-21, FA-22, FA-29, FA-36, FA-97 | #176 | done |
| [#189](189-faults-found-reading-accounts-and-parties.md) | The faults found while the accounts and the parties were read are settled | FA-30, FA-46, FA-68 | #177 | done |
| [#190](190-faults-found-reading-evaluations-taxes-chat.md) | The faults found while the evaluations, the taxes and the chat were read are settled | FA-37, FA-38, FA-39, FA-42, FA-44, FA-45, FA-62, FA-80 | #178 | done |
| [#191](191-faults-found-reading-the-commands.md) | The faults found while the commands were read are settled | FA-31, FA-38, FA-59, FA-67, FA-68, FA-69, FA-90 | #179 | done |
| [#192](192-kind-unknown-filter.md) | "Art offen" shows only the documents whose kind is open | FA-62 | #181 | done |
| [#193](193-konten-and-gehalt-run-out-at-960.md) | Konten and "Gehalt" stay inside a window of 960 × 600 | FA-84 | #182 | done |
| [#194](194-parties-and-chat-hide-a-failed-load.md) | Partner and the chat say a load that failed instead of showing what stood before | FA-66, FA-90 | #183 | done |
| [#195](195-faults-found-reading-scripts-and-examples.md) | The faults found while the scripts and the examples were read are settled | FA-02, FA-13 | #184 | done |
| [#196](196-window-and-commands-read-together.md) | The window and the commands are read together | FA-99 | #185 | done |
| [#197](197-leftovers-of-the-faults-chain.md) | What the faults chain named outside its issues is settled | FA-09, FA-13, FA-35, FA-44, FA-59, FA-99 | #196 | done |

**This block is done (2026-12-07). It is done when every section was read against `knowledge/decision-clean-code.md`, every finding is fixed or kept with its reason, a sample of 50 comments that stayed holds none that is not needed, the check refuses a function over a threshold, and the measure command gives the same counts as before.**

**Status:** Cut on 2026-12-05 at the owner's word ("Es soll der gesamte Code der App auf die Einhaltung der Clean Code Konventionen nach Robert C. Martin geprüft werden, in Abschnitte aufgeteilt. Des weiteren sollen nur wirklich nötige Kommentare im Code übrig bleiben, alle anderen sollen weg. Bitte nur die Anforderung, nicht umsetzen."). #173 is done since 2026-12-05: the rules, the thresholds and the kinds of comments stand in `knowledge/decision-clean-code.md`, `node scripts/count-code.mjs` counts them. Like the views it is no stage of `spec/concept.md`. The code was counted, not read: about 96 000 lines in eleven sections of 4 000 to 14 500 lines each, about 6 300 of them comment lines.

**Taken up again on 2026-12-06** at the owner's word ("Machst du weiter mit der Clean Code Issue Reihe?"). The pause of 2026-12-05 at 16:20 ("Bitte pausiere in 15min alles und speichere den Stand in Git") left #174 unfinished on the branch `claude/confident-euclid-7c356a`. That branch was merged into the branch of the session that went on, the two points of the second reader were settled in the code, and #174 is done. What the owner asked to be looked at before its merge, the comment lines that went from 753 to 799, is answered under "Counted after" of `issues/174-clean-core-reading.md`. #186 holds the three faults #174 found and did not fix, it is no section of the block and can be worked at any time after #174.

- **Done:** #173, #174, #175, #176, #177, #178, #179, #180, #181, #182, #183 and #184. #175 is done since 2026-12-06: its findings and how each was settled stand under "Found" of `issues/175-clean-core-intake.md`, and #187 holds the faults it found and did not fix. Like #186 it is no section of the block. #176 is done since 2026-12-06 as well: its findings stand under "Found" of `issues/176-clean-core-checks-and-links.md`, and #188 holds the faults it found and did not fix, no section of the block either. #177 is done since 2026-12-06: its findings stand under "Found" of `issues/177-clean-core-accounts-and-parties.md`, and #189 holds the faults it found and did not fix, no section of the block either. #178 is done since 2026-12-07: its findings stand under "Found" of `issues/178-clean-core-understanding.md`, and #190 holds the faults it found and did not fix, no section of the block either. #179 is done since 2026-12-07: its findings stand under "Found" of `issues/179-clean-core-commands.md`, and #191 holds the faults it found and did not fix, no section of the block either. What #179 kept at the border to the window, a kind as text, a number for "none", a flag of a command and the queries that stand in the commands, it names for #185. #180 is done since 2026-12-07: its findings stand under "Found" of `issues/180-clean-window-frame-and-pieces.md`. It found no fault, so no issue of faults follows it. What the window reckons itself from the figures of the core it names for #185. #181 is done since 2026-12-07: its findings stand under "Found" of `issues/181-clean-window-documents-and-review.md`, and #192 holds the one fault it found and did not fix, no section of the block either. What Dokumente and Prüfen judge themselves and take as text from the core it names for #185. #182 is done since 2026-12-07: its findings stand under "Found" of `issues/182-clean-window-money.md`. #193 holds the views that run out at 960 × 600, which `npm run check:views` names on `main` as on its branch, no section of the block either. What Konten, Umsätze, Auswertungen and Start reckon and judge themselves and take as text from the core it names for #185. #183 is done since 2026-12-07: its findings stand under "Found" of `issues/183-clean-window-taxes-chat-settings.md`, and #194 holds the two faults it found and did not fix, no section of the block either. What Steuern, the chat and Einstellungen reckon and judge themselves and take as text from the core it names for #185. #184 is done since 2026-12-07: its findings stand under "Found" of `issues/184-clean-scripts-and-examples.md`, and #195 holds the faults it found and did not fix, no section of the block either. The check of the views, the corpus and the measure command now stand in folders of their own (`scripts/check-views/`, `src-tauri/examples/corpus/`, `src-tauri/examples/measure/`).
- **#185 is done since 2026-12-07** and with it the block: the table of before and after and the list of what stays over a threshold stand in `knowledge/decision-clean-code.md`, and the step "thresholds" of `node scripts/check.mjs` (`scripts/check-thresholds.mjs`) refuses a function or a file over a threshold that the list does not keep. The count command holds every threshold, no lint does, since none counts as the decision measures (`knowledge/decision-clean-code.md`, "The linters"). `fixed.rs` counts with #174 and `catch_up.rs` with #175 now. What it found and did not settle, since it changes no code of a section:
  - **Sent back by the sample of 50 and settled** (`issues/185-clean-code-kept.md`, "The sample of 50"): five comments of a kind that goes in five sections, #174 (`measured.rs:22`, its first sentence), #179 (`commands/money/detail.rs:313`), #182 (`src/money/Accounts.tsx:497`, which also says four where there are five states), #183 (`src/settings/Parties.tsx:162`, "Every party,") and #184 (`scripts/check-views.mjs:183` and its three siblings). The steering session of the chain took the five and the three siblings out after the merge of #185, a change of comments only: `cargo fmt --check`, `npm run lint`, `npm run typecheck` and the step "thresholds" passed, no test ran. No second sample was drawn.
  - **#196** gathers what #177 to #183 named for #185 at the border between the window and the commands: the window reckons and judges (F7), closed sets and "none" cross as text and as 0 (D2, D1), flags and long argument lists of the commands, queries in `commands/`, a day in German written some twenty times.
    - **Part 1 of #196 is done since 2026-12-07:** point 1 for the shared pieces, the intake, Prüfen and Dokumente. The core counts what waits in Prüfen and what is being read, orders "Der Reihe nach", gives a row and an order their tone and word, says when the menu asks how an invoice was paid and what a delete takes along. The chart pieces keep what they reckon from the marks they draw (K-draw). Parts 2 to 4 are open, `issues/196-window-and-commands-read-together.md`, "Part 1".
    - **Part 2 of #196 is done since 2026-12-07:** point 1 for Start, Konten, Wiederkehrend, Umsätze, Auswertungen and Steuern. The core gives the lowest day ahead of Start and the orders that lack an invoice, how an account stands and which months lack, what an account by hand expects, the state and the sums of the recurring payments, the shares of a month and when a booking is spending or offers a move, the changes of the key figures and of "Wofür" with their shares, the balance at the end of each month, week and account, the months of a running payment, the lump sums, reductions, bar and words of the Pauschbetrag of Steuern and the value that is a document's amount. Parts 3 and 4 are open, `issues/196-window-and-commands-read-together.md`, "Part 2".
    - **Part 3 of #196 is done since 2026-12-08:** points 2 and 3. The kind, the state, the text state, the payment and the type of file of a document, how a question of Prüfen is answered, the outcome of an export, the stage of a job, the direction of a category and of the filter of Umsätze, the fields of a payslip and the rhythm of "Ist keine" cross as types of the core with the spellings stored and sent before; the window keeps one exhaustive map of words per set where the core hands none. A candidate has no link, the filter names the bookings without a party, and the commands that chose by a flag for a booking or its party, once or always, take a type. Part 4 (points 4 to 6, the close) is left.
    - **Part 4 of #196 is done since 2026-12-08, and with it #196:** points 4 to 6. The tuples the commands read by position are rows of named fields, no query stands in `commands/` (they moved to `bookings`, `documents`, `statements`, `chat`, `recurring`, `naming`, `archive` and `parties`, each with its test), and "Art ändern …" of several documents is one call in one transaction. A day in German, the owner's day of a stored moment, `id32`, `cents32` and a fault of a command are written once. Of the argument lists kept for this border all came under by a row of their own but four, whose reasons stand anew in `knowledge/decision-clean-code.md`. Of #183 the core reckons one rate or two, the employer's support and the cap of Steuern and the most workers; the rest stays with its reason. What all four parts kept stands in "Kept for this border" of `issues/196-window-and-commands-read-together.md`, "Part 4".
  - **The faults** found while the sections were read stay open in #186 to #195, none of them a section of the block. #195 lost the files of no section, which #185 settled.
- **#186 is done since 2026-12-07:** whether a document is a mail, the model the owner chose and "Ohne Modell lesen" hand a failed query on, and a setting that is not there is the default as before. At the start a model that cannot be read starts no part on the archive, decided on the owner's behalf (`knowledge/decision-model.md`, "A setting that cannot be read is no default").
- **#187 is done since 2026-12-07:** each of the eleven places of the intake, the folders and the mail was a fault and is fixed with its test, and no file of a folder and no mail is lost without a word. The one failure of the process kill test in #186 was a fault of the intake, a worker that took a job another had just ended, not a flake. Decided on the owner's behalf: a line with a literal is held back by the guard, and "Beim Schließen weiterlaufen" that cannot be read counts as off with a line of the log.
- **#188 is done since 2026-12-07:** the rules of the links count an invoice old from the owner's day, a refusal of who paid says its reason in "Prüfen", "Prüfen" names a field by the one list of the checks, and a PayPal twin that cannot go is counted and told in the log. A job put back at the stage `read` without a path was proved to run, nothing of it changed. Decided on the owner's behalf: the second list of the field names goes, and a twin that cannot go is told rather than stopping the matching of PayPal.
- **#189 is done since 2026-12-07:** each of the eight places of the parties, the categories by the model and the bookings by hand was a fault and is fixed with its test. A pass of the categories that cannot read or keep is written to the log and pauses instead of asking the same party again at once, a reply of the model that names no category leaves the party waiting, the direction of a party is counted once, "Rückgängig" of a join gives back all it took, a failed query of the owner's name is handed on, and a refusal of a booking by hand or of "Für alle von …" says what was wrong. Decided on the owner's behalf: an amount of 0 is neither money in nor money out, and a join recorded before gives back what its record names.
- **#190 is done since 2026-12-07:** fourteen of the sixteen places of the chat, the evaluations, the recurring payments, the salary, the hints, the taxes, the search and the export were faults and are fixed with their tests. An amount of an answer is checked whole, a failed lookup is a fault of the archive, every answer after taxes carries its notice, "Fixkosten" and "Ohne Beleg" count what "Ausgaben" counts, "ist keine" is stored by a code, and a lump sum of a year without values is none. A payment after two missed was proved right, and the numbered copies of a second export are what the owner decided. Decided on the owner's behalf: the rules of the two figures, a payslip without a month named on "Gehalt", the words of `NO_TEXT`.
- **#191 is done since 2026-12-07:** each of the eleven places of the commands was a fault and is fixed with its test. A failed query is told and never read as none, a sentence of an error names what its command did not find, and what the window or the dialog hands over wrong is refused. A half alone now shows its move in the detail of a booking as in the list. The two faults #189 and #190 named beside: "Rückgängig" of a correction taken back says so, and a question is kept only with its answer. Decided on the owner's behalf: a model is chosen only while Ollama lists it.
- **#192 is done since 2026-12-07:** "Art offen" of the filter "Art" leaves only the documents whose kind is none of the nine, by the one rule `kindChoice` of `src/documents/describe.ts` that also gives the options, so a Bescheid, a Lohnunterlage, a Lieferschein or a Vertrag no longer stands under two choices. Dokumente with the filter open was looked at in a picture of the dev window.
- **#193 is done since 2026-12-07:** Konten and "Gehalt" stay inside a window of 960 × 600. The panel of the statements took the whole width of its title as its least width, since a text that truncates still counts whole in its row, and now takes its column and truncates. The table of "Gehalt" took every column as wide as the widest "Überwiesen" asked, and is now as wide as its panel, the difference under its amount where the column is narrow. Both views were looked at in pictures of the dev window at every size of the check.
- **#194 is done since 2026-12-07:** Partner and the chat keep nothing of a list or a talk that could not be read. The sentence stands where the content would, with "Erneut versuchen": at the top of the list of Partner, whose partners stand under it without "Ohne Kategorie" when only the categories failed, and alone in the talk of the chat. "Rückgängig" of Partner goes when the core refuses it. Decided on the owner's behalf: "Nicht geladen" in the row "Kategorie" while the categories are missing. Both were looked at in pictures of the dev window.
- **#195 is done since 2026-12-07:** each of the eight groups of the scripts and the examples was a fault and is fixed with its test, and the check, the check of the views, the count, the release, the corpus and the measure command say what fails instead of passing over it. Found beside: the step "readme" read the views from `src/App.tsx` since #180 and held only "Einstellungen" to the README, and the count lost the first letter of a head, so `Ok(match x {` was no branch. The two faults #193 and #194 handed over, the Chromium of Playwright and an element in its own sideways scroll, are settled. The corpus was written anew, only `text-layer` of the measurements without a model moved. Decided on the owner's behalf: `--still` keeps every probe, the truth of the unknown layout follows its PDF, `CORPUS_PRIVATE` stays with four readers, a failed measurement is null.
- **#197 is done since 2026-12-14:** of what #186 to #196 found beside their issues, the mail round hands a failed answer of the archive on and tells what it cannot tidy, list or write, and takes the owner's day; every step of the catch-up runs and tells its own failure; a queue that cannot be written says so; the categories ask first by the bookings that count; a percent is rounded once from the exact fraction with no "-0 %"; the profile of Steuern names the cap once; the values of Dokumente say that nothing is chosen; seven closed sets cross as types; the tests open an archive by one helper; `--archive` refuses a path that is not there. No fault: the read of `requeue_unchecked` (moved inside all the same), the order that needs no invoice in the dev answers, the scans of the corpus, which hold per machine. The role of a message of the chat and the last copy of the helper in the chat tests were settled by #205. Open: the measurements of the model and of the page images, which wait for Ollama on the owner's machine. Decided on the owner's behalf: the rounding, the line of the values, two sets that stay text, the scans per machine.
- **Open for the owner:** a look at the window on real documents: the parts of #196 and #197 compared the dev window by picture, but the Tauri window itself, Windows and macOS were not seen. The measurements of #197, group 8, wait for Ollama. A release for Windows and macOS was not built in the containers of the block.

Order of work: #173 first, since a section can only be read against rules that are written down. Then the sections one at a time, never two beside each other, since a rename in one reaches into the others: the core #174 to #178 in any order, then #179, whose commands call all of them, then #180, then #181 to #183, then #184, and #185 last. A section begins only when no other branch is open on the files it covers. Each issue is worked in a fresh session of its own and says under "How it is worked" on which model and what its subagents do: #173 to #179 on Fable 5.2, #180 to #185 on Opus 5.5, the reading by subagents on Sonnet. The issues run as a chain, decided by the owner on 2026-12-05 ("Kette in Issues"): they are worked in the order of their numbers, each once the one before is merged. #173 started #174 by itself. Since the owner's word of the same day ("starte bitte du die neuen Sessions, statt jedes mal die Subsession") one steering session starts each next issue, and a session of an issue starts none, as its section "When it is done" says. Where the chain stands, the row of the issue it stands at says why. Every session of the chain runs the tests at most once, at its end (the owner on 2026-12-05).

## A better chat

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#198](198-chat-measured.md) | The chat is measured by a fixed set of questions | FA-101 | none | done: 44 questions, baseline 14 of 44 right on the corpus and on the owner's copy, in `knowledge/decision-chat.md` |
| [#199](199-model-thinks-and-calls.md) | The model thinks, calls its lookups itself and is heard while it works | FA-102, FA-45 | #198 | done |
| [#200](200-lookups-that-answer-more.md) | The lookups answer what an owner asks | FA-103, FA-45 | #199 | done |
| [#201](201-answers-whole.md) | An answer is whole, has a form and holds in a talk | FA-104, FA-45 | #200 | done |
| [#202](202-chat-model-chosen.md) | The chat has a model of its own, chosen by measurement | FA-105 | #198, #199, #200, #201 | done, the Mac open |
| [#203](203-chat-process-drafted.md) | The way to an answer drafted, chosen by the owner | FA-106, FA-90 | #199 | done |
| [#204](204-chat-process-in-the-window.md) | The way to an answer in the window | FA-106, FA-90 | #201, #203 | built, the owner looks |
| [#205](205-chat-measured-again.md) | The chat measured against its baseline, and kept | FA-101 | #198, #199, #200, #201, #202, #203, #204 | done: 18 → 53 of 53 on the corpus, 20 → 58 of 59 on the owner's copy, the set kept as a gate; the owner's ten questions in the installed app open |

**This block is done when the set of questions of #198 is answered right more often than in its baseline, in every kind of question, on the generated corpus and on a copy of the owner's archive, the owner watches in the installed app what the model thinks and looks up while it works and can stop it, and the model of the chat stands in `knowledge/decision-model.md` with the measurement that chose it.**

**Status:** Cut on 2026-12-08 at the owner's word ("Ich möchte, dass dieser qualitativere Antworten liefert, dass der Denk- und Toolaufrufsprozess klarer und besser dargestellt wird, und dass die Modelle generell schlauer werden. Führe eine Analyse durch und erstelle danach die Issues auf main. Nichts implementieren."). Nothing is built. Like the views it is no stage of `spec/concept.md`. The chat was read in the code of 0.9.1, Ollama 0.40.16 on the owner's Windows PC was asked what its installed models can do without loading one, and the documentation of Ollama was read for thinking, tool calls, streaming and the context length. No question was asked of a model. What was found stands in "What stands today" of `issues/198-chat-measured.md`, in short:

- The model answers one forced JSON object per round. It is asked without thinking, without tool calls of its own and without streaming, though every installed model names both capabilities.
- No context length is set, so Ollama takes 4k tokens on a machine below 24 GiB of VRAM. Whether a prompt of the chat was ever cut is not known. Measured by #198: the app of Ollama on the owner's Windows PC sets a context of 65 536, so no prompt of the chat was cut there. With the default of 4 096 Ollama cuts a long prompt silently and keeps its first 5 tokens and its end.
- The model may not reckon and no lookup reckons for it, so a comparison, a share or a mean has no way to a checked number. The lookups return totals and short lists, never the text of a document.
- A follow-up sees the words of the answer before, never what its lookups found.
- The chat asks the model that was chosen for reading invoices. It was never measured on a question: #42 stood as "built, measurement open" until #198 measured it.
- The window shows a spinner, the lookups as one line each, and then the whole answer. The seconds above an answer are those of SQLite, not those of the model. A question cannot be stopped.

Order of work: #198 first, since better can only be said against its baseline. Then #199, which changes how the model is asked and gives the window what it can show. Then #200 and #201, each measured against the run before it. #203 can be drafted beside #200 and #201, since it changes no file of the core, and waits for the owner's choice. #202 after #201, so the models are compared on the chat as it will be. #204 after #201 and the owner's choice of #203. #205 last. The issues run as a chain as the block before did (the owner on 2026-12-05, "Kette in Issues"): one steering session starts each next issue once the one before is merged, and a session of an issue starts none. Each session runs the tests at most once, at its end.

**What a session without Ollama cannot do.** The baseline of #198, the three points "To be verified" of #199, the measurement of #202 and the last run of #205 need the owner's Windows PC with Ollama running, within the owner's GPU budget (`knowledge/decision-model.md`). A session in a container builds what needs no model against a played one and leaves the measurement open in its row, and the chain stands at that issue until the measurement ran.

**Where the chain stands:** #198 is done (2026-12-09), its baseline stands in `knowledge/decision-chat.md`, "The chat measured". #199 is done (2026-12-09): the chat talks with tools, 34 of 44 on the corpus and 36 of 44 on the owner's archive. #200 is done (2026-12-09): sixteen lookups, 42 of the same 44 on both. #201 is done (2026-12-10): answers in parts, follow-ups that keep what was found, advice refused, 49 of the 49 of #200 on the corpus (was 47) and 52 of 53 on the owner's archive (was 50); whether a chat gets a title by the model is an open question for the owner in the issue. #202 is done (2026-12-10): of five installed models `gemma4:12b-it-qat` answers the most (53 of 53 on the corpus, 57 of 59 on the owner's archive), so the chat keeps the reader's model, and `chat.model` lets the owner choose another on the page "Modell". #204 is built (2026-12-14), the owner looks: the chat shows the way to an answer as variant A, live and when opened again, and a question can be stopped; the installed app is `UNVERIFIED`. #205 is done (2026-12-14): the chat before and now asked the same set, `knowledge/decision-chat.md` written whole with the gate.

**What the block promised, held against what it did** (#205, 2026-12-14):

- **More right answers, in every kind, on both archives.** Reached where a kind could rise. The same questions asked of the chat of the baseline and of the chat now: the corpus 18 → 53 of 53, the owner's copy 20 → 58 of 59, and on the 44 questions of #198 14 → 44 and 14 → 43. Every kind that was not whole before is right more often now; `nicht_im_archiv`, `lang` and on the corpus `zwei_lesarten` were whole before and stay whole. No question right before is wrong now. The table is in `knowledge/decision-chat.md`, "The chat against its baseline".
- **Answers of better quality.** Reached as measured: the sentence of code in place of an answer is gone (20 and 23 to 0), a comparison, a course, a share and a document are answered, advice is refused, a follow-up keeps what was found, several values come as a list or a table. Still wrong on the owner's copy: one follow-up that does not keep the month of the question before.
- **The thinking and the calls shown more clearly (#203, #204).** Built: variant A shows while the model works whether it loads, what it thinks, each lookup with what it found down to the bookings, and the answer as it grows, the same when the chat is opened again, and a question stops by the button or Esc. Not reached: the owner's look in the installed app; the block's sentence "the owner watches in the installed app" is open.
- **A model chosen by measurement (#202).** Reached: five installed models measured, `gemma4:12b-it-qat` answers the most and stays, and `chat.model` lets the owner choose another. The decision with its measurement is in `knowledge/decision-model.md`.
- **Models that are smarter in general.** Not reached beyond the choice among the installed ones: no model asks back on a word with two readings, and the larger `gemma4:26b-a4b-it-qat` waits on the owner's word for its download.
- **The set kept as a gate (#205).** Reached: `knowledge/decision-chat.md`, "The gate".

**The Mac** (#205): nothing of the block was seen on the Mac. The chat with `gemma4:e2b-it-qat`, the model it asks there, was never asked the set, the window of the way to an answer was never seen there, and no build of the block was made there.

**The owner's ten questions in the installed app:** open. No release with the block was built or installed by a session.

**Open for the owner:** the ten questions in the installed app, a download of `gemma4:26b-a4b-it-qat`, which #202 names as worth a measurement. The Mac was asked in #209.

## Asked by the owner on 2026-12-08

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#206](206-depot-deposits-and-values.md) | A depot finds its deposits and keeps its values by day | FA-94, FA-28 | #160 | built, the owner looks |
| [#207](207-tax-by-sender-and-period.md) | Every document of a sender counts for the taxes, within a period | FA-107, FA-44 | #41, #66, #92 | built, the owner looks |

**Status:** Cut on 2026-12-08 at the owner's word ("Ich habe Geld auf ein Depot abgebucht bekommen, und dieses per Hand angelegt. Ich kann die Kontostände des Depots nicht mit Zeitstempel aktualisieren und der Wert wird als Ausgabe angezeigt."). Nothing is built. The code of #160 was read, and the owner's archive as counts only: the depot exists with an opening balance and has no value, no booking and no move into it, so the debit still counts as spending and the two steps #160 built were not found. It is no part of the block "A better chat" and can be worked beside it, since it touches no file of the chat.

#206 was built on 2026-12-09 while the owner was away, its open choices decided on the owner's behalf and listed in the issue. A depot by hand proposes the bookings that may have paid into it ("Einzahlung?" with "Ja, Umbuchung", "Künftig immer" and "Nein"), starts with its value instead of a "Startsaldo" (migration 0043 turns the owner's "Startsaldo" of the depot into its first value) and keeps its values as a list, each changeable and removable. What showed as spending was the unmoved debit, in Auswertungen and on Start (point 4 of the issue). On a copy of the owner's archive 4 bookings of 1 party are proposed. **The owner's look is open:** whether the 4 are deposits, and the depot with its values on the owner's archive.

#207 was cut on the same day at the owner's word ("Ich möchte alle Belege eines Absenders zur Steuer hinzufügen können. Z.B. meine Studiengebühren für den Master. Die des Bachelors nicht, also muss ein Zeitraum mit angegeben werden können."). Nothing is built. The code of the taxes was read: an assignment belongs to one document or one booking, and nothing knows a sender or a period. It is independent of #206 and of the chat.

#207 was built on 2026-12-09 while the owner was away, its open choices decided on the owner's behalf and listed in the issue. A rule by party takes the filed invoices and receipts of the sender dated in the period ("von", "bis", each optional), with the refund as a share of each ("2/3"), and on request the bookings to the party without a document. A document filed later is assigned by itself, with "Warum?" and "Rückgängig" at its entry in Steuern. A document finds its party by `documents.party_id`, set from its sender folded as every spelling, so every spelling of the sender is taken. **The owner's look is open:** the rule of the master's fees on the owner's archive.

## Asked by the owner on 2026-12-16

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#208](208-letter-invoices-and-cloud-files.md) | An invoice written as a letter is read, and a file in the cloud is fetched | FA-14, FA-16, FA-32 | #27, #78 | built, the owner looks |

**Status:** Found and built on 2026-12-16 at the owner's word, on the Mac. Open: fetching a placeholder of OneDrive on Windows was not run.

## Asked by the owner on 2026-12-17

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#209](209-chat-on-a-small-model.md) | The chat answers on a machine with little memory | FA-103, FA-105 | #199, #200, #201, #202 | built, the owner chooses the model, the run on the PC made by #213 |
| [#210](210-models-downloaded-in-the-app.md) | A model is downloaded in the app, suggested by the graphics memory | FA-108 | #67, #76, #202 | open |
| [#211](211-chat-as-an-agent.md) | The chat acts as an agent for the archive | FA-109 | #209 | decided in the talk with the owner, cut into #214 to #217, nothing built |
| [#212](212-a-broader-toolkit.md) | The chat's toolkit becomes broader, and its set can tell | FA-101, FA-103 | #200, #209 | done, the PC run by #213 |
| [#213](213-answer-depth.md) | The chat answers at a depth the owner chooses | FA-110 | #209 | built and measured on the PC, the Mac UNVERIFIED |
| [#214](214-questions-back.md) | The chat asks back where a guess matters, and names the reading it took | FA-111 | #209, #212 | built and measured on the PC, no question back on the unseen questions, the Mac UNVERIFIED |
| [#215](215-every-change-kept.md) | Every change is kept and can be taken back whole | FA-112 | none | built, the owner looks: "Warum?" with "Rückgängig" at a booking and a document |
| [#216](216-changes-by-card.md) | The chat changes the archive by card, the whole first stage | FA-109 | #214, #215 | open |
| [#217](217-measured-leave-and-what-the-chat-changed.md) | The actions are measured, the chat proposes and opens views, and the owner sees what it changed | FA-109, FA-101 | #216 | open |
| [#218](218-the-app-answers-a-touch.md) | The app answers every touch: stamp, rolling figures, moving charts, gliding choice | FA-113 | #84, #89, #106 | built, the owner looks in the installed app |
| [#219](219-start-looks-ahead.md) | Start looks ahead: what is available until the salary, what waits, what is new | FA-114, FA-43, FA-89, FA-98 | #89, #133, #172, #218 | built, the owner looks at pictures |

**Status:** #210 was cut on 2026-12-17 at the owner's word. Nothing of it is built.

#209 was built on the same day on the Mac. The full check did not run at the owner's word, and the set with `gemma4:12b-it-qat` on the PC is owed, since the wording the model is told changed.

#212 holds what the audit of the toolkit found and #209 did not change. It was built on the same day on the Mac: the held-out set, written blind, rose from 17 to 31 of 33 with `qwen3.5:4b`, the generated set gave 60 of 69 (`knowledge/decision-chat.md`, "The chat with a broader toolkit (#212)"). The runs with `gemma4:12b-it-qat` on the PC were made by #213 on 2026-12-17: the held-out set 21 → 29 of 33, the generated set 63 of 69.

**#211 was talked through with the owner** on the same day. All eight questions are answered in `knowledge/decision-chat.md`, and the work is cut into four larger issues at the owner's word ("mach gerne weniger aber dafür größere Issues"): #214 and #215 can begin at once and apart, #215 pays off without the agent too, #216 is the first stage with its cards, #217 its measurement, the proposals and the list "Vom Chat geändert". Changing at once without a card has no issue yet: a later stage.

#213 was cut in the same talk at the owner's word ("Nur das Issue"). The owner chose the control in the session (variant A, "Passend" the default). It was built on the Mac and measured on the PC on 2026-12-17: "Knapp" answers as before (the gate 63 of 69, 29 of 33, 61 of 70 on the copy, as on `c79e5db`), "Ausführlich" writes at temperature 0.3 and placed the value in 12 of 35 unseen answers against 1 at "Knapp", as often right; "Gründlich" is right more often over several steps at about seven times the time. The same runs paid #212's owed PC rows: the held-out set 21 → 29 of 33 with `gemma4:12b-it-qat`. The runs on the Mac with the chat's model there are owed, UNVERIFIED.

#218 was asked for by the owner on 2026-12-22, apart from the chat. It was built on the Mac in the dev app with the stand-in of the core; the installed app on both systems is owed.

#219 was asked for by the owner on 2026-12-22. It replaces the line of time of #89 on Start (`knowledge/decision-views.md`, "Start looks ahead").

## Asked by the owner on 2026-12-27

| # | Title | Requirements | Depends on | Status |
|---|---|---|---|---|
| [#220](220-the-window-opens-at-once.md) | The window opens at once, the archive is brought up to date beside it | FA-115 | #11, #175, #215 | built, the owner looks in the installed app |

**Status:** #220 was found at the update to 0.11.0 on the PC and built on the same day (`knowledge/decision-reading.md`, "Read again beside the window").

## Later stages

Stage 6 of `spec/concept.md` is cut into issues when its turn comes.
