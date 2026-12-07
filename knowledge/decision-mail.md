# Decision: the mailboxes, read-only

**Decided:** 2026-11-26 (#29, FA-34). Gmail only, the owner's answer of 2026-11-26, so Microsoft 365 (#30) is deferred · applies to `src-tauri/src/mail/`, `src-tauri/src/commands/mail.rs`, the table `mailboxes` (migration 0018), "Postfächer" in "Dokumente"

## Decision

- **Gmail over IMAP with TLS** to `imap.gmail.com:993`, with an app password. The host is a constant in `mail/mod.rs` and the only one the client reaches (row in "Outside connections" of `conventions.md`). TLS is `rustls` with the `ring` provider and the roots of `webpki-roots` (the Mozilla list), so no certificate store or proxy of the system is involved.
- **Read-only on three levels:**
  1. Folders are opened with `EXAMINE`, never `SELECT`.
  2. Bodies are fetched with `BODY.PEEK[…]`, never `BODY[…]` or `RFC822`, which mark a mail as read.
  3. `mail::guard::ReadOnly` sits between the client and the socket. It holds every command line until its end, judges it and passes it on only when it is one of `CAPABILITY`, `NOOP`, `LOGOUT`, `LOGIN`, `ID`, `LIST`, `STATUS`, `EXAMINE`, `SEARCH`, `UID SEARCH`, or a `FETCH` / `UID FETCH` without `BODY[`, `BINARY[` or `RFC822` (except `.SIZE` and `.HEADER`). Anything else fails with `PermissionDenied` before a byte of it reaches the socket. A line that ends with a literal (`{n}`, `{n+}`, `{n-}`) is held back too (#187, 2026-12-07, on the owner's behalf): RFC 9051, 4.3 lets a server refuse a synchronizing literal, and that server reads the bytes after the line as commands of their own, so the data of the literal and the rest of its command could pass a writing command the guard never judged. Before, the data passed and the line after it was not judged. No reading command of the app sends a literal: `async-imap` quotes the address and the password of `LOGIN`. `IDLE` and `AUTHENTICATE` are held back too, until a piece of work needs them.
- **The app password lies in the keychain of the system** (`keyring`, the service `de.mrx7904.finanzarchiv2.mail`, the address as user): Windows Credential Manager, the macOS keychain. The archive holds only the address. The window sends the password once, to the login and the keychain, and forgets it, whatever the login said. Spaces Gmail shows between the groups of four are removed.
- **"Postfächer"** (from "Dokumente"): add (address and app password, added only once the login worked), "Anmeldung prüfen", "Entfernen" (the password leaves the keychain, documents from the mailbox stay). A login looks into the inbox with `EXAMINE` and logs out. A failed login says why in German, never in the words of the server: not reachable, no answer within 30 s, TLS failed, address or app password wrong, the password of the Google account instead of an app password.
- The IMAP library `async-imap` logs every command at the level `trace`, `LOGIN` with its password. The app has no logger yet. When one comes, it holds `async_imap` below `trace`.
## Invoices from mail (#31, FA-35)

**Decided:** 2026-11-26 · applies to `mail/round.rs`, `mail/reader.rs`, `mail/text.rs`, the table `mail_messages` (migrations 0019, 0020), the file type `mail`

- **When:** a round through every mailbox a minute after start, every 15 minutes after, once at once after a mailbox was added, and at "Jetzt lesen" in "Postfächer". One round at a time.
- **Where:** the folder with the attribute `\All` (RFC 6154), "All Mail" in the language of the account, so a mail is found whatever its labels and whether it was archived. Without one, `INBOX`. A mailbox keeps folder, UIDVALIDITY and the last UID looked at. The next round asks for `UID last+1:*`. A changed UIDVALIDITY or folder starts over by date, and the mails known by hash are skipped.
- **How far back:** the first round reads the last 365 days (`round::REACH_DAYS`).
- **Prefilter by code**, from the head (`BODY.PEEK[HEADER]` and `RFC822.SIZE`, 50 mails a command): a word of an invoice in subject or sender (`rechnung`, `invoice`, `beleg`, `quittung`, `receipt`, `zahlung`, `payment`, `abrechnung`, `gutschrift`, `kontoauszug`, `bestellung`, `order`, `billing`, `faktura`), or a mail that is neither plain text nor text with its HTML, so it may carry a PDF. Only those are fetched whole (`BODY.PEEK[]`). A whole mail goes to the model only when it has a PDF attachment (named `.pdf` or `application/pdf`, starting with `%PDF`) or the word. A mail over 30 MB is not fetched.
- **The model** (`round::ask_kind`) gets sender, subject, the names of the PDF attachments and the first 1,500 characters of the text, and answers one of invoice, payslip, receipt, statement, other. It is never asked how sure it is. When it does not answer, the mail and every later one wait for the next round: the last UID stays before them.
- **What is taken:** for a document of money, every PDF attachment. Without one, the mail itself is the document, kept as its **prepared text**, not as a PDF (the owner's word of 2026-11-26; 0.4.0 made a PDF of it):
  - The file type `mail` (`.txt`, UTF-8), known by its first line `FINANZARCHIV-MAIL 1`. Then a head of `Von`, `An`, `Datum`, `Betreff` and `Anhänge`, an empty line, the text.
  - The text is the plain text part where the mail has one. An HTML mail is turned into lines by `text::html_to_text`, as code and the model read best: a line per block, a table row on one line with its cells side by side ("Gesamt 23,80 €" as on a printed invoice), an empty line between paragraphs. Styles, scripts, comments, images, link targets, web addresses, hidden blocks (`display:none`, the padding of a mail's preview) and zero-width characters are dropped, entities decoded.
  - The text stage keeps each line of it as a line of one page (text state `mail`). The code readers and the model read those lines. The model stage asks for no page image of a mail.
  - The window shows its head and text in the preview, a mail mark in the list, and the verdict of its mail ("Aus einem Postfach. …").
  - Nothing of the mail is ever loaded, it is plain text. The model reads the same prepared text when it judges the mail.
- **The kind of the mail as a hint:** where the signals of `kinds.rs` cannot tell a file of a mail (other or unknown), the intake takes the kind the model gave its mail (`mail_messages.kind`, the signal `mail:model`): always for the text of a mail, for an attachment only when it was the mail's only file, so terms or a revocation sent beside an invoice do not become one. Every other check (values, sum, duplicate) still decides whether it is filed. On 0.4.0 83 of 89 files of mails waited only for their kind.
- **Into the intake:** the files wait in `Mail-Eingang` beside the archive, under the first 16 characters of the mail's hash, and go through the intake with the source `mail`. A round removes what the intake took (every job past `queued`).
- **Once:** every mail looked at is a row of `mail_messages` under the SHA-256 of its Message-ID (of sender, date and subject when it has none), with the verdict in German, the count of files and no body. A row outlives its mailbox, so a mailbox added again does not ask about a mail twice. A document the owner deletes stays deleted (`deleted_sources`, #27), and its mail is not looked at again anyway.

## Measured

Tests with a fake IMAP server on a local port, which records every command and would accept writing ones (`mail::tests`):
- a login sends exactly `LOGIN`, `EXAMINE`, `LOGOUT`;
- 22 writing calls of `async-imap` (`select`, `store`, `copy`, `mv`, `expunge`, `create`, `delete`, `rename`, `subscribe`, `append`, `close`, `check`, a `fetch` of `BODY[]`, `RFC822`, `RFC822.TEXT`, `BINARY[1]` and more) fail, and none of them reaches the server. `EXAMINE`, `UID SEARCH` and a `UID FETCH` of `BODY.PEEK[]` work after them;
- the test fails when the guard lets every command through;
- the app password is found in no file of the archive.

No login against the real Gmail was made by the agent: the owner types the app password in "Postfächer".

Tests of #31 against the fake server with five invented mails (`mail::round::tests`):
- a newsletter is judged by its head alone, a photo without PDF and without the word is left by code;
- a PDF attachment and an invoice in the text are taken, a shipping note the model calls other is left, and the model is asked three times, never how sure it is;
- an HTML mail becomes lines with a table row on one line, without style, script, hidden preview, image, link or web address;
- the text of a mail is a document of the type `mail`, its lines are read and the kind of its mail decides where code cannot tell, an attachment takes it only as the mail's only file;
- documents taken before the hint get it at start, and a mail taken as a PDF by 0.4.0 is forgotten, its document in the Papierkorb, so the next round takes it as text;
- the next round finds nothing new, a known mail is not asked about, and without the model the rest waits;
- no command of a round writes.

On the owner's two Gmail mailboxes, read only, counts only (2026-11-26, `measure --reader mail --days 30`, gemma4:12b-it-qat, model unloaded afterwards). Nothing was staged or kept:

| Mails of 30 days | Taken | Left out by code | Left out by the model | Asked the model | Time |
|---|---|---|---|---|---|
| 278 | 10 (4 with PDF attachments, 6 as a PDF of the mail) | 237 | 31 | 41 | 51 s |

Whether the 10 are all invoices and the 268 hold none was not checked mail by mail: the owner sees the 10 in the archive once the version with #31 runs, and what waits in "Prüfen".

**Since 0.5.0** a mail that is the document itself is kept as its text. At the first start, `reader::replace_mail_pdfs` moves every document 0.4.0 made as a PDF of a mail to the Papierkorb beside the archive, forgets its mail and sets the mailboxes back to the start of their reach, where every other mail is known by its hash, so the next round takes those mails again as text. `reader::apply_hints` gives the files of mails waiting only for their kind the kind of their mail and reads them again. `documents::delete` now also removes the links of a document (#24), which it left before.

## A round that breaks off loses nothing (#142, 2026-12-02)

Found in the bug hunt of the night: a mail was noted as taken (known, its files staged) before its files had a job, which came only at the end of the round. A round that broke off after it, by a lost connection or by quitting, left the files without a job, the next round tidied them away, and the known mail was never looked at again. Now each mail's files go to the intake as soon as the mail is noted. A round reads each mailbox for at most 20 minutes (`ROUND_LIMIT`, the local model included), since only the connect had a timeout and a half-open connection blocked every later round; `busy` is reset however a round ends, and a panic ends the round, not the reading of mail. The name of a payee in the subject of a PayPal mail is found without lowering the subject, whose length can change.

## A mail is kept with its files or not at all (#187, 2026-12-07)

- `reader::keep` writes every file of a mail to `Mail-Eingang` or fails, and then keeps the mail with its orders and the jobs of its files in one savepoint. A mail not kept stays unknown: the round stops with "Das Archiv hat nicht geantwortet, der nächste Abruf liest die Mails ab hier wieder." at the mailbox, its place has not passed the mail, the next round looks at it again, and `tidy` removes what was staged of it, which has no job.
- `Ledger::known` and `Ledger::note` answer a `Result`. An archive that does not answer stops the round in the same way, instead of counting the mail as known and moving the place past it.
- `replace_mail_pdfs` forgets each mail in one savepoint, with the mailboxes set to read from the start in the same change, and moves the originals to the Papierkorb once it holds.
- A mail whose size the server did not tell is kept with "Das Postfach nannte die Größe nicht, nicht übernommen." and is not fetched, as one over 30 MB. A round the model leaves tells the ledger the place of the batch it was in, so a round cut by its time after that keeps it.
- A `<` in the HTML of a mail that no letter, `/`, `!` or `?` follows is text, as HTML reads it ("Preis < 5 €").

## A round goes on where its time ran out, "Prüfen" shows a mail (#152, 2026-12-02)

Seen in the owner's app: the first round through a year of one mailbox stopped after its 20 minutes at the ninth month, the mailbox showed "imap.gmail.com antwortet nicht." with a red dot, and its place was still the start, since it was kept only at the end of a round. The next round would have read the heads of every known mail again and stopped at the same limit.

- The place (folder, UIDVALIDITY, last UID) is kept after each batch of 50 heads (`Ledger::reached`), so a round cut off goes on from the last batch it finished. A batch the model left waiting is not kept, the end of the round keeps the place before it as before.
- A round cut by `ROUND_LIMIT` after its place moved on is no problem: the mailbox says nothing, its "gelesen" stays at the last round that read through. A round whose place did not move in 20 minutes stays "antwortet nicht".
- "Prüfen" showed a question about a mail kept as its text beside an image of its page, which a mail has not (38 failed loads in the log). A question now says whether its document is such a mail (`ReviewQuestion::mail`) and shows its head and text as Dokumente does.

## The time of a round in the log (#161, 2026-12-02)

**Decided:** 2026-12-02 · applies to `log.rs`, `measured.rs`, `mail/round.rs`, `mail/reader.rs`, `intake/mod.rs`, `ollama.rs`, `checks.rs`, `archive/mod.rs`, `archive/snapshots.rs`, the example `measure`

The owner asked what takes so long when the mails are read and what lands in Prüfen. Nothing logged a duration, so the log got a second kind of line: `<time> timing <step> ms=<n> <name>=<n> …`. The step and the names are `&'static str` of the code and the values are `u64`, so the types keep every value of the archive out, as they do for `log::problem`. The time of a line is the end of its step.

| Step | What it times | Numbers |
|---|---|---|
| `mail.open` | login, list of folders, `EXAMINE` and the search | `found`: mails the search gave |
| `mail.heads` | one command for a batch of heads | `mails` |
| `mail.fetch` | one mail fetched whole | `bytes` |
| `mail.judge` | a whole mail parsed, turned into text and judged, `mail.ask_kind` included | |
| `mail.ask_kind` | the call of the model for the kind of a mail | `answered` 0 or 1 |
| `mail.note` | keeping a mail: the row, the staged files, the jobs of the intake | |
| `mail.lock` | per mailbox, how long its round waited for the archive in all | `asked`, `slow`: waits over 200 ms |
| `mail.round` | the sum of a round of one mailbox, written however it ends, also when it is cut by its 20 minutes or fails | `heads`, `fetches`, `model`, `looked`, `taken`, `left_out`, `waiting` |
| `intake.store`, `.text`, `.classify`, `.read`, `.model`, `.check`, `.advance` | one stage of one job, also when it stopped | |
| `model.text`, `model.image` | one call of `/api/chat` | `pages`, `answered`, and what Ollama reports for itself: `load_ms`, `prompt_ms`, `eval_ms` |
| `check.duplicate` | `duplicate_of` | `others`: documents compared |
| `check.parties`, `check.links` | `parties::assign`, `links::find` after a document was filed | |
| `snapshot` | one snapshot of the archive | |
| `lock.wait`, `lock.hold` | a wait for the archive's lock and a hold of it, only over 200 ms (`archive::SLOW_LOCK`), from every part of the core | |

- `archive::lock` returns `archive::Held`, which stands for the guard of the mutex and writes `lock.hold` when it is dropped. Every part of the core takes the archive through it, so no caller changed.
- What a call of the model waited is its time less `load_ms`, `prompt_ms` and `eval_ms`: its turn in Ollama, which answers one question at a time, and the way there. A `load_ms` from 1 s on counts as a model loaded anew.
- A round counts as "beside the intake" when a stage of the intake ended between its start and its end.
- The log holds 5 MB and one older file. A first round through a year writes a few thousand lines of about 80 bytes, so both files together hold it, and the evaluation reads the older file first.

**How it is evaluated.** After the owner's rounds on the installed build:

- `npm run measure -- --reader timing --log "<folder of the archive>/finanzarchiv.log"` prints per step count, time, mean, longest and share (a step `mail.*` of the time of all rounds, a stage `intake.*` of all stages, a part `check.*` of the stage `intake.check`), the time per mail of the rounds alone and beside the intake, and the waits for the model and the lock. Written to `measurements/private/mail-timing.json`.
- `npm run measure -- --reader waiting --archive "<copy of finanzarchiv.db>"` counts what waits in Prüfen by its first reason (UNDONE, KIND, BALANCE, PRESENT, SOURCE, AGREE, SUM, DUPLICATE, then LINK for the questions about a payment) and by source. Written to `measurements/private/review-waiting.json`.

**Not measured yet.** The agent ran no mail round, did not log in to Gmail and did not read the owner's archive. The section "Measured on …" with the table of the owner's rounds follows once the build with these lines ran there. The tests of this change were written and not run in the session that wrote them.

## A round does no work it does not need (#162, 2026-12-02)

**Decided:** 2026-12-02 · applies to `mail/round.rs`, `mail/reader.rs`, `mail/fake.rs`

Three faults of the round, built before the numbers of #161 since they are faults whatever those say. This replaces two sentences above: "When it does not answer, the mail and every later one wait" and "a mail that is neither plain text nor text with its HTML … Only those are fetched whole".

- **One failed answer stops one mail.** `ask_kind` says why it has no kind (`round::Unanswered`):
  - `Failed`: the model was there and gave no usable answer or none within its 180 s. The mail waits alone and the round goes on. The place of the mailbox stays before the first such mail, so the next round asks about it again and passes the mails after it as known by their hash, at the cost of their heads. After the model failed in three rounds (`GIVE_UP`) the mail is kept with the verdict "Das Modell gab in drei Runden keine Antwort, nicht übernommen." and is not asked about again. It is not taken, also when it has a PDF: the issue asked for the reason to be kept, not the file.
  - `Away`: there is no model, Ollama is out of reach, the model is not installed or the server is busy. No mail in particular failed, so this mail and every later one wait as before and nothing is counted. A round that went on would fetch every later mail whole only to find the model gone each time.
  - The count of failed rounds lives in memory (`Reader::failures`), so it starts anew with the app. No migration.
  - A round cut by its 20 minutes counts as one that got on when it looked at mails, also when its place did not move (`reader::read_one`), since the place stays before a mail that waits.
- **Fetched whole only what can be an invoice.** The heads are asked for with `BODYSTRUCTURE`, in the same command. A mail is fetched whole when
  - a part is a PDF or XML (subtype `pdf` or `xml`, a name ending in `.pdf` or `.xml`), or could be either: `application/octet-stream`, or a name in an encoded word, which is not decoded here,
  - or subject or sender has a word of an invoice that is not broad,
  - or it comes from PayPal or Amazon.
  A mail with only a broad word (`BROAD`: `zahlung`, `payment`, `order`) and no such part gets its text looked at first: `BODY.PEEK[TEXT]<0.32768>`, read together with its head as a mail cut short. It is fetched whole only when that text has a word of an invoice that is not broad or an amount in euro. Every other mail is left by its head. A server that tells no structure is treated as before: anything but text is fetched.
- `mail::guard` lets both through unchanged: `BODYSTRUCTURE` is no `BODY[`, and the partial fetch is a `BODY.PEEK`.
- New in the log: `mail.peek` with its bytes, and `peeks` in `mail.round`. `waiting` of `mail.round` counts the mails that wait alone and those the round did not reach.

Tests against the fake server, written and not run in the session that wrote them: a mail the model fails on waits alone through two rounds and is kept after the third, a model that is away leaves the rest waiting and is asked once, a mail with only a picture is not fetched whole (none without a word, the start of its text with a broad word), a PDF without a word still is.

**Not decided here.** Item 5 of #162, the check that holds the lock over the whole archive, waits for the numbers of #161. The time per mail before and after is measured on the owner's machine.
