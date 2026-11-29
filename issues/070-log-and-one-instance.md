# #70 A log file and one instance

**Goal:** What went wrong on the owner's computer can be read afterwards, and two windows never work on one archive.
**Requirements**: FA-70 · **Depends on**: none

As of 0.7.0 the core reports its problems with 16 `eprintln!`, which nobody sees in the installed app, so a fault on the real archive leaves no trace to work from. Nothing keeps a second start from opening the same SQLite file with its own intake, watcher and mail reader. 1.0 had both a log without values of the archive and one instance per data folder (`docs/analyse-finanzarchiv-1.0.md`, "Rahmen").

## Done when

- [x] The core writes a log file beside the archive: the time, the place in the code and the kind of the error, never a value of the archive, no name of a file or a party, no amount, no text of a document (`knowledge/conventions.md`, "Rust"). A test logs a document with invented values through every logging call and finds none of them in the file.
- [x] Every `eprintln!` of `src-tauri/src` is replaced, and `clippy` denies `print_stderr` and `print_stdout` outside tests and examples.
- [x] A panic of a worker is logged with its place, and the queue goes on with the next job. A test makes a worker panic and expects the rest of the files once each.
- [x] A failure of a command the window shows (#59) is logged with the name of the command.
- [x] The log is cut at 5 MB with one older file kept. Einstellungen › Archiv has "Protokoll im Ordner zeigen".
- [x] A second start brings the running window to the front and ends. To verify: the single instance plugin of Tauri 2 and the permission it needs, at v2.tauri.app on the day of the work, with its row in `knowledge/decision-app-shell.md`.
- [ ] Files handed to the second start (for example dropped on the icon) go into the intake of the first.
- [ ] Seen on Windows in the installed app: started twice, one window.

## Evidence

- `src-tauri/src/log.rs`: a line holds the time, the place (`file:line` of the caller) and a fixed text of the code; the functions take only `&'static str`, so no value can be handed to them. `log::tests` writes beside an invented document, its amount and its party and finds none of them in the file, and moves the file aside at its size with one older file kept.
- All 16 `eprintln!` of the core go to the log; the one line when the app cannot start at all stays on the console too, under an `allow`, since then no log may exist. `clippy` denies `print_stderr` and `print_stdout`, the examples allow them.
- A panic is logged by the hook of the panic with its place, never its message. A job that panics fails with "Beim Einlesen brach etwas ab.", the lock it may have poisoned is cleared, and the queue goes on: `intake::tests` queues seven files, the fourth panics, the other six are stored once each.
- A failure of a command is logged where it is made (`CommandError::internal` and `not_found` with `#[track_caller]`): the place in the code names the command, its name as a word is not written. Deviation from the wording of this item.
- Einstellungen › Archiv has "Protokoll im Ordner zeigen" (`reveal_log`).
- One instance: `tauri-plugin-single-instance` 2.5.5, see `decision-app-shell.md`; `handed_files` is tested. Whether a file dropped on the icon reaches the first start, and the start twice in the installed app, are UNVERIFIED until seen on Windows.

## Out of scope

- Sending a log anywhere: the archive stays on the computer.
- Restoring a snapshot: stage 6.
