# #83 The check holds on the Mac

**Goal:** `node scripts/check.mjs` gives the same answer on the Mac every time, and the watcher takes a file on macOS as surely as its tests say.
**Requirements**: FA-83 · **Depends on**: #27

Seen on the Mac on 2026-11-28 (M2, macOS 27.2). The check passed once (242 tests of the core) and failed at the next run on the unchanged core. Run alone six times in a row (`cargo test --lib -- folders::tests downloads::tests`), five runs failed: `folders::tests::a_new_file_is_taken_once_its_size_stood_still_and_never_again` at "settled" and `downloads::tests::a_taken_download_shows_why_with_its_document` at "the invoice, not the photo", each in three or four of the six. Both write a file into a watched folder, call `Watcher::refresh`, sleep for `SETTLE` and expect the next `tick` to take it. The check is the gate of every session (`knowledge/conventions.md`), so on the Mac it stops work at random or is run until it passes.

Supposed, not proved: `Watcher::refresh` starts the watcher of the system, and macOS reports the file written just before, late. The callback then puts the path back to "not looked at yet" (`pending.insert(path, (None, Instant::now()))`), so the wait starts again. To verify as well: whether macOS reports a path under a link in its resolved form (the temporary folder of macOS lies behind one), so that `folder_of` finds no folder for it and the file is dropped until the next start.

## Done when

- [ ] The cause is found with the skill `debugging` and stands in this file with what proved it, before anything is changed.
- [ ] If the watcher itself is at fault on macOS, it is mended there: a file whose size and time of change stand still is taken after `SETTLE`, whatever the system reports about it meanwhile, and a file in a folder reached through a link is taken while the app runs. Each with a test.
- [ ] The tests of the watcher do not depend on when the system reports: the reports of the system can be left out or given by the test.
- [ ] On the Mac `cargo test --lib -- folders::tests downloads::tests` passes 30 times in a row, and `node scripts/check.mjs` 5 times in a row. The counts stand in the commit.
- [ ] The same holds on Windows, 30 and 5 times.
- [ ] `knowledge/decision-folders.md` says what the watcher does with the reports of macOS.

## Out of scope

- Which files a watched folder gives: #78.
- A check that runs on a server: `knowledge/decision-local-builds.md`.
