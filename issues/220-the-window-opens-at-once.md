# #220 The window opens at once, the archive is brought up to date beside it

**Goal:** The window answers right after the start, also at the first start of a version whose readers read differently.
**Requirements**: FA-115 · **Depends on**: #11, #175, #215

The owner on 2026-12-27, after the update to 0.11.0 on the PC: "das Programm lässt sich nicht öffnen". Then: "Einlesen läuft im Hintergrund, das Fenster geht sofort auf".

## What stood there (2026-12-27, the PC, 0.11.0)

1. **The start read every document again before the window answered.** 0.11.0 raised `READERS_VERSION` to 20 (#208), so the catch-up read 464 documents again on the main thread. On a copy of the owner's archive that took 31 s in a release build. Windows calls a window that does not answer "reagiert nicht" after a few seconds.
2. **A start that was closed began anew.** All documents stood in one transaction. The owner closed the window twice, and each time everything read so far was taken back.

## Required

1. The start opens and migrates the archive, shows the window and catches up on a thread of its own.
2. The documents are read again one at a time, each in a transaction of its own, and the archive is free between two of them, so a command of the window gets its turn.
3. An app that ends meanwhile keeps what was read. The next start goes on with the documents that are left.
4. What the owner does between two documents counts: a kind they chose stays, a document they deleted is passed over.
5. The workers of the intake, the watcher, the mailboxes and the categories by the model start after the catch-up, as before. The window then loads anew what it shows.
6. The result is the one of the old way.

## Done when

- [x] Tests of 2 to 4 with invented documents.
- [x] On two copies of the owner's archive, counts only: the old way and the new one leave the same rows in all 41 tables outside the log, 53,491 rows, with 464 documents read again. One row changed on purpose was found.
- [x] A second thread that asks for the archive like the window waited 28 ms in the median and 319 ms at most, over 465 asks.
- [x] The app itself, a release build on a copy of that archive beside other work on the PC: the window stood after 0.4 s, killed after 10 s the next start went on with the 362 documents left and was done after 30 s. The window answered at each of 349 asks. One document held the archive for 586 ms at most.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
- [ ] Seen by the owner in the installed app.

## Out of scope

- Making the reading itself faster. Most of its time goes into finding moves and links anew after each statement.
- A line in the window that says that documents are being read again.
