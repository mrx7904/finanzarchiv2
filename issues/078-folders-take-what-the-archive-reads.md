# #78 A watched folder gives only what the archive reads

**Goal:** A watched folder with other files in it fills the archive with its documents and the intake with nothing else, however large it is.
**Requirements**: FA-78 · **Depends on**: #27

Found on the Mac on 2026-11-28. The owner watched a folder with 137 files, and the one spreadsheet among them stands in the intake as "Nicht angenommen" with "Dateien dieser Art nimmt das Archiv nicht an." `folders::wanted` leaves out hidden files and running downloads only, every other file becomes a job that the intake refuses. A folder of mixed content, such as the documents folder with photos and texts, would list each of them as refused. At every start `Watcher::refresh` walks each folder with its subfolders and asks `seen_files` once per file while it holds the lock of the archive, before the first view is shown.

## Done when

- [x] A file in a watched folder whose type the archive does not take makes no job. It is noted in `seen_files` with the verdict "andere Art", so it is not looked at again until it changes. A file dropped or chosen by the owner is still refused with its reason.
- [x] Einstellungen › Ordner shows per folder how many files were taken and how many left out, and lists the ones left out with their reason on demand.
- [x] "Ordner hinzufügen …" counts before it adds: a folder with more than 1,000 files asks "Der Ordner enthält n Dateien, m davon kann das Archiv lesen" with "Beobachten" and "Abbrechen".
- [x] The first reading of the folders runs beside the lock of the archive and in portions. Measured with 10,000 generated files in a watched folder, 500 of them PDFs: the time from the start of the process to the first view is the same as without the folder within 100 ms, and no command waits longer than 100 ms for the lock during the reading.
- [ ] A file that the cloud of the system keeps only as a placeholder is taken once it is on the disk, and never makes the round wait. To verify: how macOS shows a file of iCloud Drive that is not loaded, at the documentation of Apple on the day of the work, since the inbox lies in the documents folder.
- [x] Tests with a temporary folder: a spreadsheet makes no job, a PDF beside it is taken once, the counts of the folder, the question above 1,000 files.

## Evidence

Built on 2026-11-30.

- `folders::readable` tells the type by the first bytes as the intake does (a PDF or an image), a CSV only when it reads as a statement; a file of a watched folder that the archive does not read makes no job and is noted in `seen_files` as "andere Art" with `taken = 0` (migration 0030, which also marks the downloads left out and "lag schon da"). A file dropped or chosen goes through the intake as before and is refused there with its reason.
- Einstellungen › Ordner: "n übernommen · m ausgelassen" per folder, "Ausgelassene" lists the files with their reason. "Ordner hinzufügen …" counts the folder with its subfolders first; above 1,000 files the dialog asks "Der Ordner enthält n Dateien, m davon kann das Archiv lesen" with "Beobachten" and "Abbrechen" (the folder waits in the core, the window sends no path).
- The first reading: `Watcher::start` reads the folders on its own thread, so the first view no longer waits for it; the disk is walked without the lock, what was seen is read in one query per folder, and the settled files are noted in portions of 100, one transaction each, with a pause of 2 ms between them so a waiting command gets the lock.
- Measured on 2026-11-30 on Windows, release build, `folders::tests::measure_a_large_folder` (run on demand): 10,000 generated files, 500 of them PDFs. The first reading 0.68 s without the lock, the round 2.0 s, 500 taken, the longest wait of another thread for the lock **31.8 ms**. Before the change: 1.63 s (each file two commits), then 0.97 s with one transaction per portion (the lock taken again at once, so a waiting thread never got it).
- A placeholder of a cloud is not read: on Windows a file with the attributes "offline", "recall on open" or "recall on data access" (OneDrive), on the Mac one with `SF_DATALESS` in `st_flags`, which `chflags(2)` names as a placeholder the system materializes on access (read 2026-11-30). Such a file counts as absent until it is on the disk, so it is never marked seen and a change event brings it back. Older placeholders named `.name.icloud` are hidden files, which were never taken.
- Tests: `folders::tests::a_file_the_archive_does_not_read_makes_no_job_and_is_counted` (a spreadsheet, a CSV that is no statement and a file named .pdf that is none make no job, the PDF beside them one; 1 taken, 3 left out with "andere Art"; not looked at again after a start), `a_folder_is_counted_before_it_is_added`, `describe.test.ts` (the counts). `npm run check:views`: 0 findings.

The value `0x40000000` of `SF_DATALESS` confirmed on the Mac on 2026-12-01 in the SDK's `sys/stat.h` (`#define SF_DATALESS 0x40000000 /* file is dataless object */`). UNVERIFIED on the Mac: a real iCloud placeholder, which would need a file written into the owner's iCloud Drive. Not measured: the time from the start of the process to the first view with such a folder, which needs the window; by construction the first view no longer waits for the reading.

## Out of scope

- The choice of what the downloads give: #28 decided it.
- The permission of macOS for the folders: #79.
- 1.0 watches a folder of the same name in the documents folder. Both apps read it and neither changes it, so it stays as decided (`knowledge/decision-folders.md`).
