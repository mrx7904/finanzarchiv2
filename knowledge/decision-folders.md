# Decision: watched folders and the inbox folder

**Decided:** 2026-11-26 (#27, FA-32; #28, FA-33), the inbox in the documents folder on the owner's word · applies to `src-tauri/src/folders.rs`, `src-tauri/src/downloads.rs`, the tables `watched_folders`, `seen_files`, `deleted_sources` (migrations 0016, 0017), the source `folder`

## Decision

- **The inbox folder** "Finanzarchiv Eingang" is made on the first start in the documents folder of the system (the owner chose Dokumente on 2026-11-26, as in 1.0), and made again at a start when it was deleted. It can be moved ("Verlegen …"), never removed. The old place is then no longer watched, and its files stay archived.
- **Watched folders** are added with "Ordner hinzufügen …" in "Ordner" (from "Dokumente"), with their subfolders, and can be removed. A folder inside the archive's own folder is refused, since it would read the archive back into itself.
- **Watching:**
  - A watcher of the system (`notify` 9.0.0) notes new and changed files.
  - A round every 0.7 s hands a file to the intake once its size and time of change have stood still for 2 s. A download still running (`.crdownload`, `.part` and the like), a hidden file or a system file is never taken.
  - At every start, and after every change of the list, each folder is read once, so a file saved while the app was closed is found.
  - A file handed in is a row of `seen_files` (path, size, time of change), so a start never hands it again, while a changed file is handed again (the intake knows its hash).
- A file comes in with the source `folder`. `documents` and `intake_jobs` were built anew to allow `folder` and `mail` (migration 0016). Nothing in a folder is moved, renamed or deleted, a document's original is a copy under its hash.
- **Deleted stays deleted.** A document the owner deletes leaves its hash in `deleted_sources`, and a watched folder or a mailbox does not bring it back ("Diese Datei hast du aus dem Archiv gelöscht …"). Taking it in by hand still works.
- A folder that is gone or does not answer is shown under its path ("Der Ordner ist nicht erreichbar."), never a failure of the app. "Öffnen" opens a watched folder in the file manager of the system, by its id, so the window can open no other path.

## The reports of the system (#83)

**Decided:** 2026-11-30. A report of the system only puts a file into the waiting list when it is not there yet; it never starts the wait of a file that already waits, since macOS reports a file written just before the watcher started, late. Whether a file settled is told by its size and time of change at each round of 0.7 s alone. A path reported in the resolved form of a watched folder reached through a link is taken in the folder's own spelling. The tests build the watcher without the system's reports and give them by `Watcher::reported`. Proved on the Mac on 2026-12-01: macOS reported a file written before the watcher started 50 to 400 ms after the start, each report found the file waiting, and the old callback restarted its wait; the paths came in the folder's own spelling, so the link was not the cause (#83).

## What a folder gives (#78)

**Decided:** 2026-11-30 · applies to `folders::readable`, `seen_files.taken` (migration 0030)

- **Only what the archive reads makes a job:** a PDF or an image by its first bytes, a CSV only when it reads as a statement. Any other file is noted as seen with "andere Art" and not looked at again until it changes. A file the owner drops or chooses still goes to the intake and is refused there with its reason.
- **Counted per folder:** taken and left out, the ones left out listed with their reason in "Ordner".
- **A large folder is asked about:** above 1,000 files "Ordner hinzufügen …" says how many there are and how many the archive reads before it watches.
- **The lock of the archive is held briefly:** the first reading runs on the watcher's thread, walks the disk without the lock and notes the files in portions of 100, one transaction each, with a pause between portions (measured: 31.8 ms the longest wait with 10,000 files).
- **A cloud placeholder is not read** (OneDrive's recall attributes on Windows, `SF_DATALESS` on the Mac) until it is on the disk. Since #208 the app asks for it, see "A file in the cloud is fetched".

## A file in the cloud is fetched (#208)

**Decided:** 2026-12-16 with the owner, whose invoices in a watched folder never came: iCloud kept them as placeholders and the watcher left them out without a word · applies to `folders/cloud.rs`, `folders::Watcher::ask_the_cloud`, `FolderRow.inCloud`

- **The app asks the cloud for the content** of a new file in a watched folder. A thread of its own asks every 5 s for what is still away, so a connection that was gone needs no start of the app.
- **On the Mac by `NSFileManager.startDownloadingUbiquitousItem`** (`objc2-foundation` 0.3.2, in the lock file already through Tauri, the newest on crates.io on 2026-12-16), not by reading the file. It answers at once. A read waits for the download, and on 2026-12-16 one that a change of the network cut off hung for 38 minutes while the other files came. Elsewhere the file is read, which makes the system fetch it; that was not run on Windows.
- **Only by its ending** (`documents::EXTENSIONS`): the type by the first bytes cannot be told of a placeholder, and a film is not downloaded to find out.
- **Seen stays seen.** A placeholder carries the size and the time of change of its file, so one handed in before is not fetched again when the cloud takes its content back from the disk. What lay in the downloads when they were switched on is noted and left there too.
- **"Ordner" says it:** "3 Dateien laden aus der Cloud" stands in place of "wird beobachtet" until they are there, read again every 5 s meanwhile. Without a connection the words stay.
- Measured on the Mac: a real placeholder asked for in 47 ms, on the disk after 1.2 s.

## The downloads folder (#28)

- **Off** until the owner switches it on in "Ordner". Then the downloads folder of the system is a watched folder (`is_downloads`), only at its top level, since its subfolders hold unpacked archives and programs rather than documents.
- **Only documents of money are taken.** `downloads::select` looks at a settled file before the intake sees it, outside the archive's lock:
  - A CSV is taken, since only a statement in Layout B is detected as one.
  - A PDF with text is taken when the signals of `kinds.rs` say invoice, payslip, receipt or statement. Where they say nothing, the local model is asked for the kind alone, from at most 80 lines. Without a model it stays out.
  - A PDF without text, an image or any other type stays out. A scan or a photo in the downloads is rarely a document of money, and the model cannot judge it without vision.
- The verdict is a German sentence in `seen_files.verdict`. A taken file shows it in the preview of its document ("Aus den Downloads übernommen (sieht aus wie eine Rechnung)."). A file left out counts as seen, so it is not looked at again until it changes.
- **What lay there is left alone.** Switching on notes each file there as `lag schon da`. "Vorhandene prüfen" forgets those notes, so the next round looks at them with the same rule. Switching off forgets the folder and its notes.

## Measured

Tests with a temporary folder:
- a file that lay there while the app was closed is taken once it stands still, and never again after a start;
- nothing in the folder is changed;
- a deleted document is refused from a folder and taken by hand.

On the owner's downloads folder, read only, counts only (2026-11-26, `measure --reader downloads`, gemma4:12b-it-qat, model unloaded afterwards):

| Files at the top level | Taken | Left out by the model | Other type | Images | Time |
|---|---|---|---|---|---|
| 95 | 1 (by code) | 20 | 68 | 6 | 72 s |

The 20 left out by the model were not looked at one by one. Whether an invoice is among them shows once the owner switches the downloads on and runs "Vorhandene prüfen".

## No file of a folder is lost without a word (#187, 2026-12-07)

- The marks and the verdicts of a portion are written in its transaction with its jobs, and an error of either rolls the portion back: no file gets its job without its mark. A portion that is lost, or meets an archive that is away, goes back into the waiting files and is tried in a later round, with a line of the log, instead of being forgotten until the folders are read again.
- A folder whose seen files cannot be read is left out of that reading of the folders with "Die gesehenen Dateien eines Ordners ließen sich nicht lesen". Counted as never seen, every file of it would be handed in again. Its new files still come by the reports of the system, the rest at the next reading.
- `downloads::switch_off` deletes the seen files and the folder in one transaction. `downloads::switch_on` answers `SwitchedOn`: on now with how many files were left, on already, or a folder of the owner, which the command refuses.

## A watched folder queues what it marks (#143, 2026-12-02)

Found in the bug hunt of the night:
- The portions of a first reading committed their marks of seen files, while the jobs came only after the last portion and an error of them was dropped: a file marked as seen but never queued was never handed in again. Each portion now writes its jobs in the same transaction as its marks (`jobs::enqueue` runs in a savepoint), and the intake is woken afterwards.
- Moving the inbox onto a folder already watched failed with an internal error on that folder's seen files. The folder becomes the inbox with what it saw.
- Switching the downloads on over a folder the owner watches, or the inbox, changed it to a downloads folder, and switching them off deleted it. Now the downloads are refused there with a reason, and only a folder that is the downloads alone is removed.
- A link to a folder above was walked again and again. Linked folders are not walked, in watched folders and in an import.
