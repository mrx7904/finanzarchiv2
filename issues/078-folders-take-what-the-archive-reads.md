# #78 A watched folder gives only what the archive reads

**Goal:** A watched folder with other files in it fills the archive with its documents and the intake with nothing else, however large it is.
**Requirements**: FA-78 · **Depends on**: #27

Found on the Mac on 2026-11-28. The owner watched a folder with 137 files, and the one spreadsheet among them stands in the intake as "Nicht angenommen" with "Dateien dieser Art nimmt das Archiv nicht an." `folders::wanted` leaves out hidden files and running downloads only, every other file becomes a job that the intake refuses. A folder of mixed content, such as the documents folder with photos and texts, would list each of them as refused. At every start `Watcher::refresh` walks each folder with its subfolders and asks `seen_files` once per file while it holds the lock of the archive, before the first view is shown.

## Done when

- [ ] A file in a watched folder whose type the archive does not take makes no job. It is noted in `seen_files` with the verdict "andere Art", so it is not looked at again until it changes. A file dropped or chosen by the owner is still refused with its reason.
- [ ] Einstellungen › Ordner shows per folder how many files were taken and how many left out, and lists the ones left out with their reason on demand.
- [ ] "Ordner hinzufügen …" counts before it adds: a folder with more than 1,000 files asks "Der Ordner enthält n Dateien, m davon kann das Archiv lesen" with "Beobachten" and "Abbrechen".
- [ ] The first reading of the folders runs beside the lock of the archive and in portions. Measured with 10,000 generated files in a watched folder, 500 of them PDFs: the time from the start of the process to the first view is the same as without the folder within 100 ms, and no command waits longer than 100 ms for the lock during the reading.
- [ ] A file that the cloud of the system keeps only as a placeholder is taken once it is on the disk, and never makes the round wait. To verify: how macOS shows a file of iCloud Drive that is not loaded, at the documentation of Apple on the day of the work, since the inbox lies in the documents folder.
- [ ] Tests with a temporary folder: a spreadsheet makes no job, a PDF beside it is taken once, the counts of the folder, the question above 1,000 files.

## Out of scope

- The choice of what the downloads give: #28 decided it.
- The permission of macOS for the folders: #79.
- 1.0 watches a folder of the same name in the documents folder. Both apps read it and neither changes it, so it stays as decided (`knowledge/decision-folders.md`).
