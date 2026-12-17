# Decision: one SQLite file, checked before the app works on it, with snapshots beside it

**Decided:** 2026-11-25 (#02) · applies to `src-tauri/src/archive/`, `src-tauri/migrations/`, `src-tauri/src/money.rs`

## Decision

- The archive is `finanzarchiv.db` in the data folder of the app (Tauri `app_data_dir`, the identifier `de.mrx7904.finanzarchiv2`). `rusqlite` 0.43.0 with the features `bundled` and `backup`, so the SQLite of the app is the same on every system.
- WAL, `foreign_keys = ON`, `synchronous = NORMAL`. Every table is `STRICT`, a test fails on a table without it.
- Migrations are `src-tauri/migrations/NNNN_<name>.sql`, listed in `MIGRATIONS` of `archive/migrations.rs` with `include_str!`, numbered from 1 without gaps (tested). `PRAGMA user_version` holds the last one applied. Each runs in a transaction of its own. Since #21 the foreign keys are off while they run, so a migration can build a table anew that others refer to, and `PRAGMA foreign_key_check` must find nothing before each commits.
- Before the app opens the file for writing, `PRAGMA quick_check` runs on it opened read-only. A file that fails is `Opened::Damaged` with its snapshots and is never written to. A missing file beside snapshots is `Opened::Missing` and no new archive is created over them. Both are lessons of 1.0, where a damaged archive looked empty and a missing one was silently replaced (#79 there).
- Snapshots go to `Sicherungen/` beside the file through SQLite's backup API, written as `.db.part` and renamed, named `finanzarchiv-<UTC YYYYMMDDTHHMMSSZ>-<reason>.db` (`taeglich`, `vor-migration`). One is taken when the newest is older than 24 hours, one before a migration changes an archive that already has a schema, none for a new archive. The newest ten are kept. The age comes from the name, not from the file time, so a copied folder keeps its order.
- Time comes from `jiff` 1.0.3 and is passed in, so the rules are tested without waiting.
- Amounts are `Cents(i64)`. `Cents::parse_de` reads German print ("1.234,56", "-12,50", "12,5", "1234", "49,99 €", the minus sign U+2212) and refuses "12.50" with the suggestion "12,50", because a guess could be off by a factor of a hundred. `Display` prints "1.234,56 €". A property test prints and reads every `i64` back to itself.

## A snapshot after a large import (#19)

**Decided:** 2026-11-25, found in the owner's acceptance of stage 1: the first 132 documents had no snapshot until the second start.

- When the intake queue becomes empty, a worker counts the documents imported since the newest snapshot. From `AFTER_IMPORT_THRESHOLD` = 20 on it writes a snapshot with the reason `nach-import` and keeps the newest ten. The count and the snapshot run under the lock of the archive, so two workers that finish together write one.
- Tested: 19 new documents write none, the twentieth writes one, a second call with nothing new writes none, and the workers write it by themselves after 25 documents.

## Evidence

On 2026-11-25: 17 tests of the core, among them a truncated file that is reported as damaged and stays byte for byte as it was, and twelve days of starts that leave ten snapshots. `cargo mutants --file src/money.rs` first left two survivors. One was a real gap ("12,+5" was read as 12,50 €), now refused and tested. The other was an arbitrary length limit, now replaced by checked arithmetic. The run after the fixes caught 60 of 60.

## Not decided here

- How the UI shows a damaged or missing archive and restores a snapshot. The state is held in the app (`Mutex<Opened>`), #03 brings it to the window.

## The reading connection (#60)

**Decided:** 2026-11-29. The window reads on a connection of its own (`archive::open_reader`, read only, `query_only`, a busy timeout of 2 s), held in the state `commands::Reading` behind its own lock. Under WAL it reads beside a writer: a list never waits for the intake, the watcher, the mail reader or the categories that hold the one `Mutex<Opened>` while they write. It sees what was committed, never a half transaction. Without a ready archive there is none, and `commands::read` falls back to the archive.

The list of documents says for each document from a mail why its mailbox took it (`documents::listing::mail_arrivals`). It matches the jobs and the mails in memory by the first 16 letters of the hash of the mail: as a join of every job with every mail the same question took 111 ms on the owner's archive on 2026-11-29, measured for #60. The sentence stood in a comment of `documents.rs` until #175.

The commands that use it: `list_documents`, `filed_summary`, `list_bookings`, `booking_detail`, `list_accounts`, `review_groups`, `review_questions`, `balances_by_month`, `evaluation_years`, `evaluation_year`, `tax_years`, `tax_year`. A command that writes keeps the archive. `commands::tests::the_reading_commands_write_nothing` runs each of their queries on a reading connection, which refuses a write, and `a_reading_command_does_not_wait_for_a_writer` reads while another thread holds the archive in a transaction.

## One file at the end (#77)

**Decided:** 2026-11-29. The archive is "one SQLite file" also for whoever copies it: at the end of the app `archive::close` runs `wal_checkpoint(TRUNCATE)` and closes the connection (on the Mac on 2026-11-28 a copy of the file alone lacked the rows that still stood in the log beside it, as a comment of `archive/mod.rs` said until #175), and every snapshot is followed by the same checkpoint, so a long session carries nothing outside the file. A lock poisoned by a panic is taken on (`archive::lock`), since SQLite rolls back the transaction the panic left open: before, every later command answered "internal" until the next start. A worker that could not write rests 10 s before it tries again (`DATABASE_REST`), so a full disk does not make it spin.

## Nothing of the file is taken for what it is not (#187)

**Decided:** 2026-12-07, on the owner's behalf from rule E1 of `decision-clean-code.md`.

- A file the start cannot reach for its rights or a lock (SQLite answers `CANTOPEN`, `PERM`, `BUSY` or `LOCKED` to `quick_check`) is no damaged archive: `archive::open` answers an error, the start ends with "Finanzarchiv konnte nicht starten" and the file stays as it is. Shown as damaged, it would lead the owner to restore a snapshot over an archive that is whole. Every other answer that is not "ok" is damaged, as before.
- `archive::checkpoint` reads the row of `wal_checkpoint(TRUNCATE)`: a reader that holds an older state keeps the checkpoint from its end, SQLite says so in the first column and not by an error. That is `ArchiveError::CheckpointBusy`, so `close` no longer says the file is whole when it is not, and the log says "Das Archiv ließ sich beim Ende nicht abschließen".
- What a migration needs done in the code runs in the transaction of the migration (`migrations::apply_then`): the lines of the search are mended in the one of migration 41, so an app that ends in between leaves the archive before 41, and the next start does both.

## Changes nest, and the writing connection carries the log (#215)

**Decided:** 2026-12-17. The core opens every transaction of its own with `archive::atomic`, a `SAVEPOINT` that acts as `BEGIN` outside a transaction and nests inside one, so a function of the core can run inside a change the command opened and is taken back with it; a guard dropped without `commit` takes its writes back. `archive::open_with` ends with `changes::watch`, which builds the temporary triggers of the log of changes from the schema on the writing connection (`decision-data-model.md`, "The log of changes"). The reading connection of #60 has none and only reads the log; a connection without them refuses to keep a change, so a missed `watch` fails loudly instead of writing unlogged.

## The search of Dokumente (#62)

**Read:** 2026-11-29 in `libsqlite3-sys` 0.40.0, the bundled SQLite of `rusqlite` 0.43.0 with the feature `bundled`: its `build.rs` compiles with `-DSQLITE_ENABLE_FTS5`.

**Decided:** 2026-11-29. FTS5, not a plain `LIKE` over every line: `page_lines_fts` (migration 28) is an index with the external content `page_lines`, tokenized by `unicode61 remove_diacritics 2`, so "Müller" and "muller" find each other; three triggers keep it in step with every line written, changed or deleted, and the migration builds it once for the lines already there. `search::documents` looks at the name, the sender, the numbers, the amount as typed (through `Cents::parse_de`) and then the words of the text, each a prefix, all of them needed, and gives each document once with the first line that matched. It runs on the reading connection of #60. To measure on a copy of the owner's archive: a search in under 100 ms, open with the question of #60. Since #158 the mended lines of a text split inside its words (`page_lines_mended`, migration 41) have an index of their own, searched after the stored lines, and `archive::open` fills it once for an archive of before.
