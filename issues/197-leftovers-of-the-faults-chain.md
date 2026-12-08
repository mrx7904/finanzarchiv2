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

- [ ] Each place of groups 1 to 5 has a test that fails on the commit before its fix, or a test that proves it was no fault, with the reason in this issue.
- [ ] No closed set of group 5 crosses as text in `src/bindings.ts`, and the window reads the types.
- [ ] `npm run check:views` gives no finding, and the views changed in group 4 were looked at in pictures of the dev window.
- [ ] The measurements of group 8 stand in `knowledge/decision-corpus.md`, or the issue says they wait for the owner's machine.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The Tauri window itself on real documents, and the release for Windows and macOS: the owner's look, no code.
- What #196 kept with its reason ("Kept for this border" of `issues/196-window-and-commands-read-together.md`), other than the closed sets of group 5.
