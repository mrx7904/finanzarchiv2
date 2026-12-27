# finanzarchiv2 Requirements

What is required and which issue implements it. The why is in `concept.md`, the status only in `../issues/README.md`. Requirements of later stages are written when their stage is cut into issues.

## Stage 1 Foundation

### FA-01 One code base for Windows and macOS

The app builds from one repository into a Tauri 2 desktop app that opens its window on Windows 11 and on macOS, with a Rust core and a React UI.

Issue: #01

### FA-02 One local check

One command runs every check of the repository, fails when any step fails, and proves with a self-test that each step can fail. No step needs GitHub Actions.

Issue: #01

### FA-03 Nothing personal in the public repository

The check refuses an IBAN outside the synthetic fixtures, a mail address other than an example or noreply address, and an absolute path into a home folder, in every tracked file.

Issue: #01

### FA-04 The archive database

The archive is one SQLite file with `STRICT` tables and foreign keys. Migrations are embedded and applied in order, the file is checked before the app works on it, and the app keeps snapshots of it.

Issue: #02, #187

### FA-05 Exact money

Amounts are integer cents from the database to the screen. Parsing a German printed amount and formatting one are tested with generated values.

Issue: #02

### FA-06 A typed boundary from one source

The UI reaches the core only through bindings generated from the Rust commands, and the check fails when the bindings no longer match the core.

Issue: #03

### FA-07 Unchanged originals under their hash

An imported file is stored unchanged under its SHA-256 hash. The same file imported twice is stored once and reported as known.

Issue: #04

### FA-08 Files in by drop and dialog

The owner drops files or folders into the window or picks them in a dialog, without saying what they are.

Issue: #04

### FA-09 One intake queue

Every way in creates one job in a queue kept in the database. A job moves through fixed stages, the queue resumes after a restart at the stage each job reached, can be paused, and works on several jobs at once.

Issue: #05, #187, #197

### FA-10 Text and pages of a PDF

The core takes the text of every page with its position and renders a page as an image for the preview and for a later reading by image.

Issue: #06

### FA-11 A design system chosen by the owner

Colors, type, spacing, surfaces and the base pieces stand as tokens and components, built from the six UI sources, after the owner picked them from variants shown at real size.

Issue: #07

### FA-12 Local releases

A script per system builds the installer on that system and uploads it to a GitHub release, after the check passed.

Issue: #08

### FA-13 A corpus to measure on

Code generates invoices, payslips and bank statements with known values into the repository. One command measures a reader on this corpus and, when it is set, on the owner's private corpus outside the repository.

Issue: #09, #197

## Stage 2 Reading and review

### FA-14 The kind of a document by code

Code decides from the printed signals of the text whether a document is an invoice, a payslip, a receipt (Zahlungsbeleg), a bank statement or something else, and says "unknown" when the signals of two kinds are equally strong. The kind is stored with the signals it rests on. Terms of business that name themselves in their title are a paper of the contract, whatever words of an invoice their text uses.

Issue: #10, #208

### FA-15 Every value with its source

A value read from a document is stored with the reader that produced it, the page and the box of the line it stands on, and the time. The checks it passed or failed are stored beside it. A value the owner types is stored the same way, with the owner as reader.

Issue: #11, #186

### FA-16 Invoices read by code

Code reads the invoice number, the invoice date, the net, the rate and amount of VAT, the gross, the due date, the IBAN and the sender of an invoice from its labelled lines, as printed, and turns amounts and dates into `Cents` and dates in code. A till receipt gives net, tax and gross from the total row of its table of taxes. An amount in English print counts on a document when the euro stands beside it.

Issue: #11, #169, #208

### FA-17 E-invoices from their XML

An invoice that carries a ZUGFeRD, Factur-X or XRechnung XML is read from that XML, and its values count as exact.

Issue: #12

### FA-18 Payslips read by code

Code reads the employer, the month, the Brutto, each deduction and the Netto of a payslip from its labelled lines.

Issue: #13

### FA-19 The local model reads what code cannot

The local model on Ollama reads the fields code left empty, with a JSON schema for its answer, copying amounts and dates as printed and naming the line each value stands on. It is never asked how sure it is. A tax or a net only the model gives, on a document that names no tax, is not counted. Without a running Ollama a document waits for it and does not fail. Which model reads is chosen by measurement on the generated and the owner's corpus.

Issue: #14, #186

### FA-20 Reading the page as an image

A scan without text, and a decisive value that no reader found in the text, is read from the image of the page by a local vision model. Its values carry the image as their source.

Issue: #15

### FA-21 Checks decide what is filed by itself

A document whose decisive values stand in its text, add up to the cent and agree between two independent readers, and that is no duplicate, is filed without the owner. Every such decision is stored with its rule, the values it saw and how to undo it, and the window shows "Warum?" and "Rückgängig". Everything else waits with its reasons.

Issue: #16, #188

### FA-22 The review as questions

What waits is shown in "Prüfen", grouped by reason, mostly as questions to answer with yes or no, with the page beside the values. A correction is stored as a value of the owner and the document goes on through the checks. A mail kept as its text is shown as its text.

Issue: #17, #188

### FA-23 Names by template

Each kind of document is named by a template the owner can change, filled from its confirmed values when it is filed. A name typed by the owner is kept.

Issue: #18

### FA-24 A snapshot after a large import

After an import of many documents the app writes a snapshot of the archive at once, not only at the next start.

Issue: #19

## Stage 3 Money

### FA-25 Statements read by code, each proved by its balance

A bank statement as PDF is read by code in the layout of its bank: the account (IBAN, bank), the period, the old and the new balance, and every booking with its day, amount, other side and purpose. Old balance plus the bookings is the new balance to the cent, or the statement waits with the gap. Each IBAN is an account, made the first time it appears.

Issue: #20

### FA-26 Statements as CSV, the newer statement counts

A CSV export of a bank is taken in when it reads as a statement of a known layout, proved by its balances like a PDF. Where two statements of an account cover the same days, PDF or CSV, the bookings are not doubled, and in those days the bookings of the newer statement count (#122).

Issue: #21

### FA-27 The balance of each account against the bank

The balance of an account on a day is its opening balance plus its bookings up to that day. It is held against every balance the bank printed, and a difference or a gap between two statements is shown, never hidden.

Issue: #22

### FA-28 Moves between own accounts

A booking whose other side is an own account is a move: it changes both balances and counts as neither income nor spending. The bank itself is no own account.

Issue: #23, #171, #206

### FA-29 Documents linked to their bookings

An invoice, receipt or payslip is linked to the booking that paid it by rules with a stable id (amount, number in the purpose, name, days), each link a decision with "Warum?" and "Rückgängig". A link no rule is sure of is a question in "Prüfen".

Issue: #24, #167, #168, #170, #188

### FA-30 Parties and their categories

The other sides of bookings and the senders of documents are parties, each with its spellings. A category belongs to a party, learned from the owner's choices, and a booking takes the category of its party unless the owner gave it another.

Issue: #25, #189

### FA-31 Accounts and bookings in the window

"Konten" shows each account with its balance, the bank's last balance and what does not match. A list shows the bookings of an account or of all, with their statement, their documents and their category, filtered by period, party and category.

Issue: #26, #191

## Stage 4 Coming in by itself

### FA-32 Watched folders and the inbox folder

Folders the owner chooses are watched, and a new file in one of them goes through the intake as if it was dropped. An inbox folder is there from the start. Nothing in a watched folder is moved, renamed or deleted. A file a cloud keeps away from the disk is fetched first, and the list of the folders says how many still come.

Issue: #27, #187, #208

### FA-33 The downloads folder

When the owner switches it on, the downloads folder of the system is watched at its top level, and a file is taken only when it looks like an invoice, a payslip, a receipt or a statement. The files that lay there before are left alone until the owner asks.

Issue: #28

### FA-34 Mailboxes read-only

The owner's mailboxes (Gmail with an app password, Microsoft 365 with OAuth in the system browser) are read in the background and never changed: no mail is moved, deleted, sent or marked as read. Credentials are kept in the keychain of the system, never in a file of the app.

Issue: #29, #30

### FA-35 Invoices from mail

A mail that is an invoice, a receipt or a payslip is found and its PDF attachment, or the mail itself as a PDF without anything it would load from outside, goes through the intake. Every mail is looked at once. A round that runs out of time goes on where it stopped.

Issue: #31, #187, #197

### FA-36 PayPal and Amazon

A payment mail of PayPal is read by code (payee, amount, day, transaction code) and stands for the payment when no invoice of the seller comes. Two mails of one payment are one. Amazon orders find their invoice where it can be had.

Issue: #32, #188

## Stage 5 Understanding

### FA-37 Income and spending

The archive tells its income and spending per month and per year, or for the months from one to another, from the bookings, the only source of money, with the moves between own accounts left out and a refund lowering what it refunds. Every sum opens the bookings behind it, by category and by party.

Issue: #33, #190

### FA-38 Recurring payments

Payments that come again (subscriptions, contracts, insurances, rent) are found from the bookings by their party, their rhythm and their amount, with the next one expected and a change of the amount named.

Issue: #34, #190, #191

### FA-39 Salary from the payslips

Brutto, Netto and the deductions of every month come from the payslips, a month without a payslip within the archived range is named as missing, never counted as zero.

Issue: #35, #190

### FA-40 Balances over time

The balance of each account and of all of them is told for every day of the archived range, from the bookings and the balances the banks printed.

Issue: #36

### FA-41 The evaluations in the window

A view "Auswertungen" shows the figures of FA-37 to FA-40 for a year the owner picks, in a look the owner chose from variants at real size with the archive's own numbers, light and dark.

Issue: #37, #38

### FA-42 Savings hints

Observations from the archive that can save money: a recurring payment whose amount rose, two recurring payments of the same kind, fees, a category above the year before. Each says what it rests on with its numbers and opens the bookings, and none is financial or investment advice.

Issue: #39, #190

### FA-43 The start view

A view "Start" says in a sentence what waits and lists the next steps, each with one button that does it: documents in "Prüfen", orders without an invoice, a mailbox or a folder with a problem, a statement missing in an account, the local model out of reach. A few key figures of the running year stand beside them, until FA-89 puts the figures of today in their place.

Issue: #40

### FA-44 Taxes for the return

What is relevant for the owner's own tax return is assigned to invoices and bookings, never copied, and summed per tax year by the day it was paid, with the values the law fixes per year from checked sources. It names form and section, never computes a refund and never presents a matter as settled. Taken over from 1.0 (`decision-tax.md` there, 2026-10-31), the owner's situation unchanged (2026-11-26).

Issue: #41, #190, #197, #207

### FA-45 The chat over the archive

The owner asks the archive in words. The local model reaches data only through fixed tools on a connection that cannot write, code formats and checks every number of an answer, and the sources of an answer are the documents and bookings the tools returned. Taken over from 1.0 (`decision-chat.md` there). A change to the archive never goes through these tools: it runs only as a command of the app after the owner's click on a card (FA-109).

Issue: #42, #190, #199, #200, #201

### FA-46 Categories by the model

Every party without a category gets one from the local model, from its name, its bookings and its documents. A category the owner chose is never changed by the model, and the window shows no explanation of the choice (the owner, 2026-11-26: "nicht so textlastig").

Issue: #43, #189

## The views, brought together

The map and the rules are decided in `knowledge/decision-views.md`. These requirements say what the window owes them.

### FA-47 One frame and one way to move

Every view stands in one frame: a sidebar with the same views everywhere, the path of the place in the top bar, the intake seen from every view, the quick search from every view. A jump leads from a thing to what belongs to it and an arrow leads back. A healthy archive says nothing, a damaged or missing one replaces every view.

Issue: #44

### FA-48 Every piece of a view comes from the design system

No view draws a control of its own. A piece a view needs is added to the design system and shown in the showcase in light and dark before the view uses it.

Issue: #45

### FA-49 Every view has one of three forms

A view is a list with its detail beside it, an overview or a question, with its actions in the top bar, its filters in the head of its list, the states in one vocabulary, and its own look when it is empty, loads or fails. From the narrowest window to a large screen nothing is covered and nothing runs out of the window.

Issue: #46, #47, #48, #52

### FA-50 Settings in one place

What the owner sets up once (folders, mailboxes, name templates, categories, the model, the archive, the appearance) stands in one view "Einstellungen" and nowhere else.

Issue: #49

### FA-51 The views of stage 5 follow the map

Start, Auswertungen, Steuern and Chat are built after the map and the rules, none is designed by itself.

Issue: #50

### FA-52 The rules are checked, not remembered

A command opens every view in light and dark at several window sizes and fails when a rule is broken, and it proves that it can fail.

Issue: #51

### FA-53 The owner fits a view to the work

The line between two columns can be dragged, the sidebar folds to a rail, the values of a document and the detail of a booking fold away, and the whole view has three sizes. The app keeps each over a restart, and nothing gets so narrow that it is covered.

Issue: #53, #119

### FA-54 Reading large and answering in focus

Every page of a document can be turned to and zoomed, and a document can be read over the whole window. In "Prüfen" the owner can hide everything but the page and the question.

Issue: #54

## After the first look

Faults and gaps found when 0.7.0 was read against these requirements, the concept and what 1.0 could do (2026-11-27).

### FA-55 A page that is shown stands still

A page of a document never flickers. It is asked from the core once per size, and the image shown stays until the next one is there.

Issue: #55

### FA-56 Scrolling through a document

The pages of a document scroll by the wheel, one under the other, wherever a document is read, Strg with the wheel zooms, and a zoomed page is moved by dragging it.

Issue: #56

### FA-57 Every page and the right mark in a question

A question of "Prüfen" reaches every page of its document, and the mark of a reading lies on its line, on its page only, at every zoom.

Issue: #57

### FA-58 A named booking opens

Wherever the window names one booking, a click opens that booking in "Umsätze" with its detail, and the arrow leads back.

Issue: #58

### FA-59 Failures are told

A command that fails or refuses says so at the place of the action. A view never shows the answer to a question it no longer asks, and no rule of the archive is derived from a sentence in the window.

Issue: #59, #191, #197

### FA-60 A fluid window

No click waits for the core for more than 100 ms, measured on the owner's archive, also while an import runs and the model reads.

Issue: #60

### FA-61 Correcting at the document

A value and the kind of a document are corrected in Dokumente, stored as the owner's with a way back, and the document is checked again. A waiting document leads to its question.

Issue: #61

### FA-62 Finding by content

A document is found by the text of its pages, its sender, its number or its amount, narrowed by time and sorted as the owner chooses.

Issue: #62, #120, #190, #192

### FA-63 Open invoices and bookings without a document

The archive tells which invoices are paid, open or overdue, and which bookings have no document, decided by the core.

Issue: #63

### FA-64 Filters of the bookings

"Umsätze" filters by a month or a range, by direction, by "without category" and by amount, and a figure of "Auswertungen" opens exactly the bookings it sums.

Issue: #64

### FA-65 Everything the evaluations know

The parties of a year, Brutto, deductions and Netto of every month, and every savings hint with its bookings and "Ausblenden" stand in the window.

Issue: #65

### FA-66 Parties in the window

The owner sees each party with its spellings and its category, renames it, joins two and parts a spelling, each with a way back.

Issue: #66, #194

### FA-67 The model and the Papierkorb

The owner chooses the model among those installed, is told what to do when Ollama or the model is missing, sets the workers of the intake and empties the Papierkorb.

Issue: #67, #191

### FA-68 Money without a statement

An account can be given its opening balance. Once the owner decided for it, accounts without statements take bookings by hand, which no statement can double. Such an account can be removed again with what it holds (#123).

Issue: #68, #189, #191

### FA-69 Out of the archive as files

The entries and documents of a tax year, and any filtered list, are written as files into a folder the owner picks. The archive is unchanged and nothing is sent.

Issue: #69, #191

### FA-70 A log and one instance

The core writes a log without any value of the archive, and a second start shows the running window.

Issue: #70

### FA-71 Filling in the background

When the owner switches it on, the app starts with the system and keeps reading folders and mailboxes while its window is closed.

Issue: #71

### FA-72 Handling documents

A drop is shown, the lists are moved through by the keys, a document opens in the program of the system, and several documents or bookings take one action at once.

Issue: #72

### FA-73 What belongs together

At a document or a booking one picture, drawn by the app from the links, shows everything joined to it with the rule of each join, and each part opens with a click.

Issue: #73

### FA-74 Choosing from a list in the look of the app

The opened list of a filter or a choosing field is a piece of the design system, in light and dark, with the keys and the roles of a native field.

Issue: #74, #96

## The first look on the Mac

Faults and gaps found when 0.7.0 was built, started and read on the Mac (2026-11-28).

### FA-75 The menu bar and the keys of the Mac

On the Mac the app has a German menu bar with Einstellungen, the keys of the Mac beside those of Windows, a pinch that zooms a page, and no key of the app takes a key of a text field.

Issue: #75

### FA-76 A model that fits the machine

The default model is measured per size of memory, a document reaches the owner also where no model answers, and the window tells what waits for the model from what is read.

Issue: #76

### FA-77 A whole archive file at the end

After a normal end the one database file holds every row, a database that refuses makes no worker spin, and a worker that breaks does not end the commands.

Issue: #77

### FA-78 Watched folders without noise

A file of a type the archive does not take makes no job in a watched folder, a large folder is asked about before it is watched, and reading the folders does not delay the window.

Issue: #78

### FA-79 Permissions of macOS that stay

What macOS asks for is explained in German, a refused folder says so, and the signature of the app is chosen so that an update asks again as rarely as the owner's choice allows.

Issue: #79

### FA-80 A quick search over the whole archive

The quick search asks the core, finds every party and booking whatever its age, and loads nothing when it opens.

Issue: #80, #190

### FA-81 A README that is current

The README says what the installed version can do, and the check fails when it names another version or misses a view.

Issue: #81

### FA-82 A release of the Mac that reads PDFs

The app installed from the dmg binds PDFium, the release script proves it with one PDF before it names an installer, and a binding that fails is told with its reason.

Issue: #82

### FA-83 A check that holds on the Mac

The check gives the same answer at every run on the Mac, and the watcher takes a settled file on macOS whatever the system reports meanwhile.

Issue: #83

## Asked by the owner after the first look on the Mac

Asked on 2026-11-28.

### FA-84 A larger screen shows more

A view has four steps by the room it has, from 1280 × 832 to 5120 × 1440, and each step shows what the step below shows and more: a finer grain, a further dimension or a longer span. One vocabulary of charts draws them, no row grows beyond what the eye reads, and the check of the views proves the steps.

Issue: #84, #193

### FA-85 Payslips read and evaluated right

A payslip is read with its month, Brutto, each deduction, Netto and the amount paid out whatever its layout, a corrected one counts once, a payment once a year is named, and the salary of a year is measured right on the owner's payslips.

Issue: #85

### FA-86 Evaluations in four steps

"Auswertungen" shows a year, or the months from one to another, at a glance at the smallest step and adds the weeks, the days, category by month, the way from balance to balance and five years side by side at the larger ones, every figure from the core and leading to its bookings.

Issue: #86, #112

### FA-87 Bookings in four steps

"Umsätze" is one list at the smallest step and shows as many months side by side as fit at the larger ones, under a strip of the days, with the sums of each month from the core.

Issue: #87

### FA-88 Documents in four steps

Dokumente shows list, page and values at the smallest step and adds at the larger ones what the document belongs to, why it was filed, the sender over time and the text of the page.

Issue: #88

### FA-89 Start in four steps

Start says what waits and shows the days around today on one line of time: the balance that was booked, the balance expected from the recurring payments (since FA-98 with the everyday spending, as a span), and the payments and documents on their day. With more room the line reaches further back and ahead and says more about each day. What is expected is never taken for what is booked, and Start repeats no other view.

Issue: #89

### FA-90 The chat in four steps

The chat works after the model of Claude Desktop in what it does: the chats at the left, the talk as one column, the lookups of an answer to unfold, its sources as marks in the sentence, and what an answer worked out as a thing of its own, written by the core, that opens beside the talk. With more room it stands open with its bookings, its sources and a second one to compare. The rules of FA-45 hold.

Issue: #90, #191, #194, #203, #204

### FA-91 Konten in four steps

Konten shows for every account, month by month, whether its statement is there and agrees with the bank, with the balance at the end of each statement above the months. With more room the months reach further back, and the view says why a statement does not agree and what moved between the owner's own accounts. A month is called missing only where the account's own rhythm expects a statement, which is the rhythm of its statements or the one the owner set for the account (FA-93). At a reference size no column of the view ends above its lower edge.

Issue: #91

### FA-92 Steuern in four steps

Steuern shows the year as the forms of the return, each section with its documents and for each the reckoning of what counts, written from the parts the core gives. With more room every section stands open beside the document, the tax profile, the months of payment and the next year. The rules of FA-44 hold: sums and no tax, never presented as settled.

Issue: #92

### FA-93 Kinds of accounts and the statements they expect

Every account has a kind (Girokonto, Tagesgeld oder Sparkonto, Kreditkarte, Geschäftsanteile, Depot, Bargeld, Anderes) and an expected rhythm of statements (as its statements show, monthly, quarterly, yearly or none), which the owner can change. A month or a gap is called missing only where that rhythm expects a statement, so an account of cooperative shares without monthly statements shows none.

Issue: #159

### FA-94 A depot kept by hand

A fund depot is an account by hand. Money from an own account into it is a move, never spending, and can be made a rule for the payee of a savings plan. The owner enters the value of the depot on a day; its balance is the last value plus the moves after it, and it counts in the sum of all accounts. No price or holding is fetched from outside.

Issue: #160, #206

### FA-95 A mail round that is measured and keeps going

How long each step of a mail round and of the intake takes is written to the log as fixed names and numbers, never a value of the archive. One mail the model cannot answer does not stop the round, and a mail is fetched whole only when it can carry an invoice.

Issue: #161, #162

### FA-97 An invoice someone else paid

An invoice another person paid for the owner counts as paid by that person once the owner says so. The owner's transfers to that person for it, whole or in part, are linked to it as the owner's share, and only that share counts as the owner's spending, in the category of the invoice. Prüfen asks where transfers to one person fit an overdue invoice, never deciding by itself.

Issue: #166, #188

### FA-98 What Start expects is a span

What Start expects begins where the statements end. The expected balance counts the recurring payments and the everyday spending of a usual week, and is shown with the span it may lie in. A recurring payment is expected in the window of days its run kept so far, on one day only where the run keeps its day as a subscription does. A payslip that is due is awaited in the window around its salary, and a document of a past year does not stand on the day it was read. FA-89 holds: nothing expected is taken for what is booked, and nothing expected is stored.

Issue: #172

### FA-96 Einstellungen in four steps

Einstellungen follows the drafts the owner chose: plain settings, each page sections of rows with a label and its control, no evaluation, no figures and no colour but the dot of a problem. Every page is one column of its sections in the middle of the room, Kategorien and Partner a list with the editor beside it; more room makes the column wider, not the data more. Every list of a page is a list of the design system with its empty, loading and error state.

Issue: #164, #165

## Clean code

Asked by the owner on 2026-12-05. It changes nothing the app does.

### FA-99 Clean code in every part

The whole code of the app, core, window, tests, examples and scripts, keeps the rules of "Clean Code" by Robert C. Martin as `knowledge/decision-clean-code.md` states them for Rust and TypeScript: names that say what they mean, small functions that do one thing, few arguments, nothing twice, no dead code, errors handled apart from the work, tests as readable as the code they prove. The code is read in sections, every finding is fixed or kept with its reason, and nothing the app does changes by it.

Issue: #173, #174, #175, #176, #177, #178, #179, #180, #181, #182, #183, #184, #185, #196, #197

### FA-100 Only the comments the code needs

A comment stays only where the code cannot say it: why something is so, a warning of a consequence, a rule of an outside system, or what a tool needs to read. Every other comment goes: one that says what the code says, history that git keeps, code that is commented out. What a name can say moves into the name, and a decision that stood only in a comment moves to `knowledge/`.

Issue: #173, #174, #175, #176, #177, #178, #179, #180, #181, #182, #183, #184, #185

## A better chat

Asked by the owner on 2026-12-08. The rules of FA-45 hold in every one of them: fixed lookups on a connection that cannot write, every amount written and checked by code, the sources what the lookups returned, nothing of the archive leaves the machine.

### FA-101 The chat is measured

A fixed set of questions, each with a right answer the core computes on the same archive, is asked of the chat by one command, on the generated corpus and on a copy of the owner's archive. It counts per kind of question how many answers are right, which lookups were asked and how long the owner waits. It is asked on a fixed day, so the same corpus measures the same on any day. A second set, written by someone who knows neither the toolkit nor the first set, from the corpus's truths alone, is asked once per change and never tuned to; its result keeps no question and no answer. Its first run is the baseline, and a change to the chat, its lookups or its model is held against it.

Issue: #198, #205, #212, #217

### FA-102 The model thinks and calls its lookups itself

The chat asks the model as a talk with tools: the model may think before it acts, calls the lookups as its own tool calls, and has a context length the core sets so that no prompt is cut unseen. The core hears the thinking, each call and the answer as they come, keeps the thinking with the answer, and can stop a question. The readers of the documents are asked as before.

Issue: #199

### FA-103 Lookups for what an owner asks

The lookups return what the questions of an owner need, over any period from a month to a month, a quarter, "seit" a month or all time: two periods side by side with their difference, a course over months, the largest spending or income of a period, the bookings by words, amount, account, category and direction with their count, sum and first and last day, the whole of the running payments and of the open invoices, the balance at the end of a day, one document with its values and the lines of its text, and a sum, a difference, a share or a mean reckoned by code from amounts a lookup returned. A name is found as a person would write it. Where the archive holds none of what was asked, that is said as a fact. The model writes no number of its own, and a count or a minus no lookup wrote is refused like an amount.

Issue: #200, #209, #212

### FA-104 An answer that is whole

An answer says first what was asked for and has the form that fits it, text, a list or a table, each amount checked. A follow-up has what the talk before it found. Where a question has two readings the chat asks back, and where a part was not found it says so and keeps the rest.

Issue: #201

### FA-105 A model for the chat

The model that answers the chat is chosen by the measurement of FA-101, apart from the model that reads the documents, and the owner can choose another from the models of this machine. How the two share the memory of the machine is a written rule, and an answer names the model that wrote it. A model is downloaded only on the owner's word.

Issue: #202, #209

### FA-106 The way to an answer is shown

While the model works the chat shows what it does: that it is loaded, what it thinks, which lookup it calls with what, what that found, and the answer as it is written, with the time each took. The same way stands at the answer when the chat is opened again. No amount looks checked before it is, and the owner can stop a question. The look is chosen by the owner from drafts at the four reference sizes.

Chosen on 2026-12-09 (#203, variant A, `decision-views.md` "The way to an answer (#203)"): the way stands as lines in the talk above the answer, every phase with its word, its mark and its running time from the first moment. The answer is written into the talk as the model writes it, its amounts muted in a dashed frame with "Ungeprüft" until the check turns them bold with their marks, and a replaced answer says "Ersetzt" and why. The send button stops a running question. Each larger step shows more of the way: from M on the times of the model and of the lookups apart and what was asked, from L on every step with its rows and all of the thinking, at XL a strip of the time.

Issue: #203, #204

## Asked by the owner on 2026-12-08

### FA-107 The documents of a sender for the taxes, within a period

The owner assigns every document of one sender to a tax category in one step, bounded by a period from a day to a day by the date of the document. What is refunded can be a share of each document. The assignment is kept as a rule: a later document of that sender inside the period is assigned by itself, as a decision the owner can read and take back, and an assignment the owner made by hand always wins. The rules of FA-44 hold.

Issue: #207

## Asked by the owner on 2026-12-17

### FA-108 A model is downloaded in the app

The page "Modell" suggests the models that fit the graphics memory of the machine, from a list of measured models, with the best one first and why in one line. The owner downloads one with a click, sees its progress, can stop it and then chooses what it is for. Nothing is downloaded without that click, and the default of the machine follows the same rule.

Issue: #210

### FA-109 The chat acts on the archive

The owner tells the chat to change something in the app and sees the change on a card the app writes, with before, after and what hangs on it. Only the owner's click changes the archive, through the same command a click in the window runs, and every change can be taken back. A model changes only with leave, given by a measurement or by the owner. What the chat may change and what it never may stands in `knowledge/decision-chat.md`, "The chat as an agent (#211)", decided with the owner on 2026-12-17. The owner sees later what the chat changed, in the chat, in a list and at "Warum?".

Issue: #211, #216, #217

### FA-110 The owner chooses how much the chat says

At the input of the chat the owner chooses the depth of an answer, from one value to a few sentences that place it, with thinking for questions over several steps. Every depth names the value asked for first, every amount in it is checked as in FA-45, and the shortest depth is the chat of today.

Issue: #213

### FA-111 The chat asks back where a guess matters

Where a guess could give a clearly other answer, the chat asks back with one or several choices and a field for the owner's own words. Everywhere else it names the reading it took and offers the others. At most one question back per sentence.

Issue: #214

### FA-112 Every change is kept and can be taken back

Every change to the content of the archive is kept with its time and who made it. A change of the owner or the chat keeps the rows before and after, a change of a rule of the app and an action that reaches outside the archive keep what they touched. The settings of the app itself are no content. The actions the chat may take can be taken back whole, from the window as well. A command says when it changed nothing. "Warum?" at a booking or a document names its last change, when and by whom.

Issue: #215

### FA-113 The app answers every touch

What the owner does is seen to happen: an answered question is stamped and leaves, a figure rolls to its new value, a chart moves from one state to the next, a choice glides to the chosen one. "Prüfen" can be answered by keys alone and ends with what was done. Motion is short, adds no color, never holds an action back and stops under reduced motion of the system. Sounds are off until the owner turns them on.

Issue: #218

### FA-114 Start looks ahead

Start opens with what is available until the next salary: the lowest the giro accounts and the cash are expected to reach before it, after the recurring payments, the regular moves to other own accounts and the usual everyday spending, with the span it may lie in. Savings, shares and the open balance of a credit card do not count as available. The way there is drawn day by day and readable for every day. Beside it Start shows what the owner has by its purpose, what waits, and what came since the last visit. It looks ahead and repeats no evaluation of the past.

Issue: #219

### FA-115 The window opens at once

The window answers right after the start, whatever an update has to bring up to date in the archive. That work runs beside the window, a document at a time, and an app that ends meanwhile goes on with it at the next start.

Issue: #220
