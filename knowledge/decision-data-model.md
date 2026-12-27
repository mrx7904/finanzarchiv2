# Decision: bookings carry the money, documents are evidence, every value knows where it came from

**Decided:** 2026-11-25 · applies to the schema, every repository module, the readers, matching and the views of money · the reasons are the lessons of 1.0 in `docs/analyse-finanzarchiv-1.0.md`, sections 3.1, 3.2 and 3.6

## Decision

### Money

- A **booking** (`bookings`) is the only source of money. Every movement is one booking on one account: from a bank statement, from cash (the account "Bar"), or typed by the owner for an account without statements.
- A document never counts as money by itself. An invoice, a payslip, a receipt or an Amazon order is **evidence** linked to bookings.
- A **link** (`links`) joins one booking and one document with a role (`invoice`, `receipt`, `payslip`, `order`) and an amount. Many to many, so a partial payment and a collective payment need no special case.
- An invoice without a link is an open liability with a due date, shown under "offen", never in the cash flow.
- A transfer between own accounts is two bookings joined as a pair, and counts in the balance, never as income or expense.
- The balance of an account on a day is its opening balance plus its bookings up to that day. A statement carries the bank's balance, and the difference is shown, never hidden.

In 1.0 the same question had three answers depending on the period (payments typed, invoices counted as payments, inside the statements only bookings) and special cases for "vorgemerkt", cash and PayPal (#114, #119 there).

### Provenance

- A value read from a document is a row of `field_values`: document, field, value, the reader that produced it with its version (`code:3`, `e-invoice:3`, `model:<name>`, `vision:<name>`, and `owner` without one), the place in the document (page, the line of text, a box when known) and the time.
- The checks a value passed or failed are rows of `field_checks`.
- The confirmed values are materialized into typed tables (`invoices`, `payslips`, `statements`) for queries and views. They are derived, the source is `field_values`.
- The history of a value, undo and "Warum?" are queries on these rows, no extra table per feature.

In 1.0 provenance grew piece by piece into `proposals`, `auto_acceptances`, `acceptance_corrections`, `sender_corrections`, `sender_rules`, `category_rules` and more.

### Rules and decisions

- Every automatic step is done by a rule with a stable id (for example `match.invoice.amount-and-name`) and parameters that stand in one module.
- Every automatic decision writes a row of `decisions`: the rule id, the parameters it used, the inputs it saw, what it changed and how to undo it. The UI shows "Warum?" and "Rückgängig" from this row.
- The owner's corrections are rows too, and a rule that learns from them (a category per sender, for example) reads them, never a copy.

### The log of changes (#215, 2026-12-17)

- **One log for every change of the archive** (migration 0049, FA-112). `changes` holds one row per change: its action (`changes::Action`, a closed set stored by its code, with the German label "Warum?" names), who made it (`window`; `rule` with the rule's code; `chat` with the owner's sentence and the message that answered it), the time, an optional German `summary` written by the code, and `undoes` / `undone_by` between a change and its way back. `change_rows` holds every row a change wrote: the table, the primary key as a JSON array, the row before and after as JSON of its columns (a REAL as text of 17 digits, so it comes back exact). `change_subjects` names the bookings, documents and parties a change touched, which "Warum?" asks.
- **Captured by temporary triggers** that `changes::watch` builds from the schema at every open, on the writing connection only. They write only while a change is open, so no later migration has to keep them in step, and a column added later is kept by itself.
- **Who writes it:**
  - Every command of the window that changes the content of the archive runs through `with_change`, which runs `changes::keep`: the change, its entry and its rows commit together or not at all. A change that touched no kept row leaves no entry, and the command answers "nothing changed".
  - Outside the log stay, named with their reasons at `with_ready` (`commands/mod.rs`): the settings of the app rather than its content, which write `settings` but are never offered back (the reading model, the chat's model, the workers, "Ohne Modell lesen", running with the window closed); the chat's own history; "Fehlgeschlagene entfernen" of the queue; the preview of a tax rule, which takes back all it wrote; and "Erneut testen" of a mailbox, which notes only when it was tried. What a round notes of itself stays outside too: when a mailbox was read, where its reading stands and what its server said, and the problem of a watched folder.
  - An action that reaches outside the archive (a delete with its file, the folders, the mailboxes) or the removal of an account by hand keeps its subjects without rows, since its rows would never be taken back.
  - The rules of the app in the background (each stage of the intake, a watched folder noting its files, a mailbox keeping a mail with its orders, each step of the catch-up at start, the reading again once per document) run through `changes::by_rule` and are kept as `rule` with their code, with their subjects and no rows. Their own transactions stay as they were: a rule may commit piece by piece and move a file between two pieces. A rule run inside a change of the owner belongs to that change. Their rows are not kept, since a rule's change is never taken back from the log, so its rows would never be read. No size of the rows was measured for it.
  - A party is a subject of "Warum?" only through its own row: a booking shows the name and the category of its party, so a change of the party counts for every booking of it, but a booking or a document that merely names the party is no change of the party.
- **Not kept** (`changes::NOT_KEPT`): the log itself; `chats` and `chat_messages`, the chat's own history; `intake_jobs`, the queue, whose rows come and go with the work; `pages`, `page_lines`, `page_lines_mended` and `e_invoices`, what a file carries, written only when a file is read or deleted (the search triggers of the text would run twice on a restore, and the XML is a BLOB).
- **No backfill.** Changes made before the log keep their own traces (`decisions`, `corrections`, the `undone_at` of a link), and "Warum?" of such a booking or document names nothing from the log.
- "No extra table per feature" still holds: it is one log for all. `decisions` and `corrections` stay what a rule learns from and how a rule's decision is taken back.

### Parties

- A **party** is a sender, an employer or a counterparty of a booking, with aliases (the name on the invoice, the text of the bank, the PayPal merchant). Matching and categories work on parties, not on strings.

### Documents and intake

- Files stay unchanged under their SHA-256 hash, `<archive>/<first two hex>/<hash>.<ext>`, as in 1.0 (`decision-document-storage.md` there).
- Every way in creates one row of `intake_jobs` with its source and a stage (`stored`, `text`, `classified`, `read`, `checked`, `filed` or `waiting`). The queue survives a restart and resumes at the stage it reached.

## Sketch of the tables

`documents`, `intake_jobs`, `pages` (text with positions, rendered image cache), `field_values`, `field_checks`, `parties`, `party_aliases`, `accounts`, `statements`, `bookings`, `booking_pairs`, `links`, `categories`, `invoices`, `payslips`, `recurring`, `rules`, `decisions`, `corrections`, `settings`, later `tax_items`, `tax_assessments`, `chats`, `chat_messages`, `mail_accounts`, `mail_messages`, and the log `changes`, `change_rows`, `change_subjects` (#215). The columns are fixed in the issue that adds a table, this list is the frame.

## Consequences

- The Kontostand bridge of 1.0 ("vom Kontostand zum Kontostand") becomes a sum over bookings, with no money "in the sums but on no account".
- A document read before its booking arrives waits for nothing. It is filed, and the link follows when the booking comes.
- Version 2.0 does not import the archive of 1.0. The owner reads the original documents and statements in again (decided 2026-11-25), so the schema carries no field of 1.0 for compatibility.
