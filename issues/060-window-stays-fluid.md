# #60 The window stays fluid while the archive works

**Goal:** Measured on the owner's archive, no click waits for the core for more than 100 ms, also during an import and while the model reads.
**Requirements**: FA-60 · **Depends on**: #55

Found by reading the code on 2026-11-27, nothing of it measured yet. Every command is a plain `fn` and takes the one `Mutex<Opened>` that the intake, the mail reader and the categories take too. A page travels as a PNG in base64 inside a string, up to 2560 px wide. `list_documents` asks the pair of every row by itself and is loaded whole on every change of the intake, by Dokumente, by "Start" and by the empty "Prüfen".

To verify: a Tauri 2 command without `async` runs on the main thread and so holds the window (v2.tauri.app, "Calling Rust from the frontend", read on the day of the work).

## Done when

- [ ] Measured first, with `examples/measure.rs` on a copy of the owner's archive, counts and times only: the time of every command the views call at start, and the longest time a command waited for the lock while 200 files are imported. The numbers stand in this file.
- [x] No command that reads a file, renders a page or asks the model runs on the main thread. What was verified above is recorded in `knowledge/decision-stack.md`.
- [x] Reading commands do not wait for a writer: decided here and recorded in `knowledge/decision-archive-file.md` (for example a reading connection of its own in WAL mode).
- [ ] A page reaches the window without base64 inside JSON. To verify: the asset protocol or a custom protocol of Tauri 2 serving the cached file, with the CSP of `tauri.conf.json` and the capability it needs.
- [x] `list_documents` runs one query for the pairs. "Start" and "Prüfen" ask the core for their counts and the last filed documents, not for the whole list.
- [x] Dokumente with 5,000 generated rows opens in under 300 ms and scrolls without a frame over 50 ms, measured in the check of the views.
- [ ] The start work of `lib.rs` that rereads and rechecks older documents does not delay the window: the time from the start of the process to the first view is measured before and after.
- [ ] After the change, measured again: no command called by a view takes more than 100 ms during the import of 200 files.

## Evidence

Measured on 2026-11-29 with `cargo run --release --example measure -- --reader commands` on an archive built from the generated corpus (invented data), times only:

| What | Time |
|---|---|
| `list_documents`, 200 documents, reading connection | 0.4 ms |
| `review_groups` | 1.2 ms |
| `list_bookings`, `list_accounts`, `balances_by_month`, `evaluation_year`, `tax_year`, `filed_summary` | under 0.2 ms each |
| Import of 200 copies of the invoices of the corpus, 2 workers, no model | 1 s |
| The longest wait for the lock of the archive during that import, probed every 25 ms | 8.1 ms |
| The longest `list_documents` on the reading connection during that import | 1.1 ms |

`npm run check:views` gains the probe "fluid": Dokumente with 5,000 invented rows opened in 32 ms and scrolled with no frame over 19 ms, where the list of 0.7.0 took 1,180 ms and had a frame of 90 ms; End chooses the last of all rows.

Not done here: the measurement on a copy of the owner's archive, asked of the parent session on 2026-11-29 and not answered yet, and the time from the start of the process to the first view, which needs the app started on the owner's archive. The asset protocol and the reading connection are built and tested in the core and the browser, not seen in the Tauri window: UNVERIFIED there.

## Out of scope

- The flicker of the page: #55.
