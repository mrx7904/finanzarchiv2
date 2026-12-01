# #83 The check holds on the Mac

**Goal:** `node scripts/check.mjs` gives the same answer on the Mac every time, and the watcher takes a file on macOS as surely as its tests say.
**Requirements**: FA-83 · **Depends on**: #27

Seen on the Mac on 2026-11-28 (M2, macOS 27.2). The check passed once (242 tests of the core) and failed at the next run on the unchanged core. Run alone six times in a row (`cargo test --lib -- folders::tests downloads::tests`), five runs failed: `folders::tests::a_new_file_is_taken_once_its_size_stood_still_and_never_again` at "settled" and `downloads::tests::a_taken_download_shows_why_with_its_document` at "the invoice, not the photo", each in three or four of the six. Both write a file into a watched folder, call `Watcher::refresh`, sleep for `SETTLE` and expect the next `tick` to take it. The check is the gate of every session (`knowledge/conventions.md`), so on the Mac it stops work at random or is run until it passes.

Supposed, not proved: `Watcher::refresh` starts the watcher of the system, and macOS reports the file written just before, late. The callback then puts the path back to "not looked at yet" (`pending.insert(path, (None, Instant::now()))`), so the wait starts again. To verify as well: whether macOS reports a path under a link in its resolved form (the temporary folder of macOS lies behind one), so that `folder_of` finds no folder for it and the file is dropped until the next start.

## Done when

- [x] The cause is found with the skill `debugging` and stands in this file with what proved it, before anything is changed.
- [x] If the watcher itself is at fault on macOS, it is mended there: a file whose size and time of change stand still is taken after `SETTLE`, whatever the system reports about it meanwhile, and a file in a folder reached through a link is taken while the app runs. Each with a test.
- [x] The tests of the watcher do not depend on when the system reports: the reports of the system can be left out or given by the test.
- [x] On the Mac `cargo test --lib -- folders::tests downloads::tests` passes 30 times in a row, and `node scripts/check.mjs` 5 times in a row. The counts stand in the commit.
- [x] The same holds on Windows, 30 and 5 times.
- [x] `knowledge/decision-folders.md` says what the watcher does with the reports of macOS.

## Evidence

On Windows first, 2026-11-30, without the Mac:

- Both supposed causes are mended where they would act, without the Mac: the system's reports go through `Watcher::reported`, which leaves a file that already waits alone (`entry().or_insert` in place of `insert`), so a late report no longer starts its wait again; a path reported in the resolved form of a folder reached through a link (the temporary folder of macOS lies behind `/private`) is written back into the folder's own spelling (`own_spelling`, the roots canonicalized at each `refresh`). The first reading of a folder does not restart a wait either.
- The tests of the watcher build it without the system's reports (`Watcher::without_reports`) and give reports themselves. `a_late_report_does_not_start_the_wait_again` reports a standing file four times within `SETTLE` and expects it taken; with the old callback it would wait for ever. `a_path_reported_in_its_resolved_form_takes_the_folders_spelling` holds the rewriting.
- On Windows, `cargo test --lib -- folders::tests downloads::tests` passed 30 of 30 times in a row; `node scripts/check.mjs` 5 times in a row, the counts in the commit.

On the Mac, 2026-12-01 (M2, macOS 27.2), with the skill `debugging`:

- **Reproduced** on the watcher before the mending (`b55da79^`, in a worktree of its own): `cargo test --lib -- folders::tests downloads::tests` failed in 4 of 6 runs, at "settled" (`folders::tests`, line 130), at the file the archive does not read (line 233) and at "the invoice, not the photo" (`downloads::tests`, line 143), as the owner saw.
- **The cause, proved:** the callback of that watcher was given a line that printed each report of the system with whether its path already waited, and `tick` the files waiting. In three runs of `a_new_file_is_taken_once_its_size_stood_still_and_never_again`, each failed: the first `tick` stamped the file, then macOS reported the folder and the file written before the watcher started, 50 to 220 ms later (`Create(File)`, `Modify(Metadata)`, `Modify(Data)`), once a second time 400 ms later. Every report found the file already waiting (`waiting=true`), and `pending.insert` set it back to "not looked at yet", so at the `tick` after `SETTLE` it had waited 1.7 to 2.3 s from the last report and was not taken. This is the first supposed cause.
- **The second supposed cause, refuted:** every reported path came in the folder's own spelling (`/var/folders/…`), not in its resolved form under `/private`. `own_spelling` stays as a guard for a folder reached through a link of the owner's own; it did not cause the faults seen.
- **With the mending** (`Watcher::reported` with `entry().or_insert`, the tests without the system's reports): `cargo test --lib -- folders::tests downloads::tests` 30 of 30 runs in a row, `node scripts/check.mjs` 5 of 5 in a row (each 310 tests of the core, 261 of the window, 607 files, 0 errors).

## Out of scope

- Which files a watched folder gives: #78.
- A check that runs on a server: `knowledge/decision-local-builds.md`.
