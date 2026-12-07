# Decision: one intake queue in the database, worked by threads of the core

**Decided:** 2026-11-25 (#05) · applies to `src-tauri/src/intake/`, `migrations/0003_intake_jobs.sql`, the import commands, `src/intake/`

## Decision

- Every way in (dialog and drop now, folders and mail in stage 4) only creates jobs: one row of `intake_jobs` per file, folders walked through, system files left out. The import commands return how many files went into the queue, the window learns the rest from the queue.
- A job has a stage: `queued`, then `stored`, `text`, `classified`, `read`, `model` (only while the local model gives no answer, with the German reason in `error`, migration 0008), `checked`, and one of the ends `filed`, `waiting`, `failed`. Each stage is committed on its own, so a restart resumes at the stage a job reached. What `text` to `model` do stands in `decision-reading.md`.
- Storing a file is one transaction: the row of the document and the new stage of the job are committed together. The file is written under its hash before, and a file that a killed attempt left there is found and kept (its name is its content). So a kill at any moment leaves either both or neither, never a document without its job or a job that counts a file twice.
- A refused file ends `failed` with its German reason and stays listed under "Eingang" until the owner hides it. The same bytes a second time end `filed` with `known = 1` and point to the existing document.
- Workers are threads of the core. Reading and checking a file need no database and run side by side, writing goes through the one connection of the archive. Which worker takes which job is held in memory: the app runs once per data folder, and a restart frees every claim.
- Pausing stops a worker between two stages. The running job keeps the stage it reached.
- The number of workers is the setting `intake.workers`, default `DEFAULT_WORKERS = 2` in `intake/jobs.rs`, nowhere else. Since #67 the owner sets 1 to 4 on the page "Modell"; it counts at the next start, because the workers are threads started once (decided 2026-11-30).
- **The workers as stored (#187, 2026-12-07, on the owner's behalf).** `jobs::workers` takes 1 to `MOST_WORKERS` (4), the one range the owner can set; a stored value outside it is the default, as one that is not there. A query of the setting that fails is an error and never the default: at the start it starts no part on the archive, as a model that cannot be read does (`decision-model.md`, "A setting that cannot be read is no default"), with the line "Die Zahl der Arbeiter ließ sich nicht lesen, der Eingang ruht".
- **A job is read again once it is held (#187, 2026-12-07).** A worker reads the open jobs and then takes the first that no other worker holds. Between the two another worker can end that job or move it on and let it go, and the first then ran it again from its old stage: stored a second time as known, a document that waited taken as filed, the model skipped. `Intake::claim_of` reads the job again once it is held and passes over one that ended. This is the cause of the one run of `the_process_killed_at_random_moments_loses_nothing` that found 199 of 200 jobs filed or waiting with `known = 0` while all 200 documents were there: the one job was filed a second time with `known = 1`. The process test shows it only when a worker is held up at that moment, `intake::worker_tests::a_job_another_worker_ended_after_the_list_was_read_is_not_run_again` shows it every time.
- **A panic is no refused write (#187).** A job whose step panicked fails with `BROKEN` and the worker takes the next job at once. Only an archive that refuses to fail the job too makes the worker rest `DATABASE_REST`.
- The window hears `IntakeChanged` after every change and reloads at most every 150 ms (`useIntakeChanged`), so two hundred files mean a handful of reloads.

## Evidence

On 2026-11-25 on Windows 11:

- Thread kill test: three seeds, 200 files each (every tenth a PDF), a worker stopped at a random one of four points and the archive opened afresh, again and again. Each round ended with 200 documents, 200 files under their hash and 200 jobs filed as new, after more than ten kills.
- Process kill test: the test binary starts itself as a child that works the queue with two workers, and the parent kills that process (`Child::kill`) after 20 to 270 ms, until a child finishes. 6 kills, 7 starts, 200 of 200 once.
- Both tests were shown able to fail: with the document committed before the job, the thread test counted 195 of 200 and the process test 196, 192 and 196 in three runs.
- The release build resumed 200 queued jobs at its start and showed "Heute 200 aufgenommen".
- `measure_workers` (release, 200 files of a few hundred bytes, every tenth a PDF): 1 worker 386 ms, 2 workers 327 ms, 4 workers 310 ms. Storing small files is bound by the one database connection, and PDFium works one call at a time (`thread_safe`). Two workers take most of the gain. Measure again when stage 2 adds reading by the model, which waits on Ollama and will profit from more workers.

## Not verified

- Dropping files on the window (built on the window event, needs a real drag).
- Driving the folder dialog by UI Automation worked once in #04 and failed several times here: the dialog's name field was not found in time. The kill tests above replace that way of testing.

## The intake keeps going and counts right (#146, 2026-12-02)

Found in the bug hunt of the night:
- The watcher of folders, three helpers of the intake, "Eingang" and the start took the archive's lock in a way that stops for good after one panic of a command holding it: settled files were dropped and "Eingang" failed. Every place takes it with `archive::lock`, which takes a poisoned lock on.
- A job whose document the owner deleted while it was being read rested its worker 10 s and logged a false write failure; it now ends quietly.
- Documents queued again after an update (`requeue_unchecked`, the hints of mail) counted as "heute aufgenommen"; such jobs are known.
- The list of failures showed the oldest 200; it shows the newest first.
- "PDFium fehlt" was logged before the log existed; the log starts first.
- A PDF of which one page's text could not be read got neither text nor image reading and was never read again. The unreadable page stands without lines, the others keep theirs, and a document without readable text is a scan.

## A job the model always runs out of time on ends (#162, 2026-12-02)

A job whose call of the model ran out of time was held in the stage `model` and asked again every 30 s, 180 s each time, without an end. Now the worker counts, by the reason the job keeps, how often the model ran out of time on it (`Intake::timeouts`, `MODEL_TIMEOUTS` = 3). After the third time the job is taken again at once, without the rest, and goes on as if there were no model: the check decides on the values code read, so a decisive value without its second reader is a question in "Prüfen". The count lives in memory and is forgotten when the job ends in any other way. An Ollama out of reach or a model that is not installed is no timeout and waits as before. While the queue has a job in work the intake holds `ollama::AtWork`, so the model stays loaded between the jobs (`decision-model.md`).
