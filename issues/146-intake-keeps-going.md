# #146 The intake keeps going and counts right

**Goal:** The intake takes a poisoned lock on, ends a job quietly whose document went, counts only new documents and shows the newest failures.
**Requirements**: FA-09, FA-70 · **Depends on**: #09, #70

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- Several places took the archive's lock in a way that stops for good after one panic, so settled files of watched folders were dropped and "Eingang" failed.
- A document deleted while the intake worked on it rested a worker 10 s and logged a false write failure.
- Documents queued again after an update counted as "heute aufgenommen".
- The list of failures showed the oldest 200.
- "PDFium fehlt" was logged before the log existed.
- A PDF of which one page's text could not be read got neither text nor image reading and was never read again.

## Done when

- [x] `archive::lock` everywhere.
- [x] A job whose document went ends quietly.
- [x] Requeued jobs count as known; the newest failures first.
- [x] The log starts before anything is logged.
- [x] The readable pages are kept, an unreadable page makes the document a scan.
- [x] Tests.

## Evidence

Built, 2026-12-02. `folders::tests::a_poisoned_lock_does_not_stop_a_watched_folder` and `intake::tests::the_failed_jobs_are_listed_newest_first`. Not tested on their own: the quiet end of a job whose document went, the count of requeued jobs, the order of the log at start and a page whose text PDFium refuses (no such file in the corpus). Counts of the check in the commit.
