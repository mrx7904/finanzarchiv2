# #77 The archive file is whole when the app ends

**Goal:** After the app ended, the one file `finanzarchiv.db` holds everything, and a database that fails or a worker that breaks does not take the app with it.
**Requirements**: FA-77 · **Depends on**: none

Found on the Mac on 2026-11-28. After the app had ended, the archive of the Mac was a file of 3.5 MB with a write-ahead log of 4.2 MB beside it: more than half of the archive stood only in `finanzarchiv.db-wal`. Nothing in `src-tauri/src` asks for a checkpoint and `lib.rs` handles no end of the app, so the connection is never closed in order. SQLite reads the log at the next start, so nothing is lost on the computer. But the archive is "one SQLite file" (`spec/concept.md`), and whoever copies that one file, by hand or with a backup tool, takes an old state. Read in the code on the same day: a worker whose step ends with `Stopped::Database` takes the same job again at once (`Intake::work`), so a full disk makes it spin, and a panic while the lock of the archive is held leaves every later command with "internal" until the next start (`archive.lock().map_err`).

## Done when

- [ ] To verify first and record in `knowledge/decision-app-shell.md`: the event of Tauri 2 at which the app ends on Windows and on macOS (the last window closed, ⌘Q, the end of the session), at v2.tauri.app on the day of the work.
- [ ] At a normal end the workers take no new job, the step that runs is finished or left at its stage, and the connection is closed after `wal_checkpoint(TRUNCATE)`. A test opens an archive, writes, ends it this way and reads every row from a copy of `finanzarchiv.db` alone.
- [ ] After a snapshot is written the log is checkpointed too, so a long session does not carry megabytes outside the file.
- [ ] Einstellungen › Archiv says in one line what the archive consists of: the file, the folder of the originals and the folder of the snapshots.
- [ ] A worker that could not write rests before it tries again. A test with a database that refuses every write counts at most one attempt per rest.
- [ ] A panic while the lock of the archive is held does not end the commands: a test makes a worker panic under the lock and expects the next command to answer. It is logged as #70 asks.
- [ ] The process kill test of #05 still passes: every file once.

## Out of scope

- The log file and the second instance: #70.
- Restoring a snapshot, and a backup of the originals: stage 6.
- Commands that wait for the lock: #60.
