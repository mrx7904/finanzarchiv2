//! The intake queue: every way in creates jobs, workers move them through the stages, and a
//! restart resumes each job at the stage it reached (knowledge/decision-intake.md).

pub mod jobs;
mod stages;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use jiff::Timestamp;

use crate::archive::{Archive, Opened};
use crate::documents::Source;
use crate::ollama::{LocalModel, ModelError};
use crate::pdf::Pdfium;
pub use jobs::{Job, Stage};
pub use stages::{Point, Stopped, process};

/// Why a job failed whose step panicked. The intake line shows it.
pub const BROKEN: &str = "Beim Einlesen brach etwas ab.";
/// How long the jobs in the stage `model` rest after Ollama gave no answer.
pub const MODEL_REST: Duration = Duration::from_secs(30);
/// How often the model may run out of time on one job. Then the job goes on without it, to "Prüfen" with the
/// values code read, instead of being asked again and again.
pub const MODEL_TIMEOUTS: u32 = 3;
/// How long a worker rests after the archive refused a write, so a full disk does not make it spin.
pub const DATABASE_REST: Duration = Duration::from_secs(10);
/// A worker without a job looks again after this long, also when nobody woke it.
const IDLE_LOOK: Duration = Duration::from_secs(2);
const END_LOOKS_EVERY: Duration = Duration::from_millis(20);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum IntakeError {
    #[error("Eingang: Archiv nicht bereit")]
    NotReady,
    /// The jobs could not be written into the queue.
    #[error("Eingang: Datenbank")]
    Queue,
}

/// The queue of the running app: its workers, the pause and who hears about changes.
///
/// A lock of its own that a panic poisoned is skipped wherever it is asked for: what it guards is a count, a rest or
/// a set of claims, and going on without it is better than ending the worker.
pub struct Intake {
    archive: Arc<Mutex<Opened>>,
    paused: AtomicBool,
    claimed: Mutex<HashSet<i64>>,
    /// The workers sleep on `woken` under this lock until there may be work.
    asleep: Mutex<()>,
    woken: Condvar,
    on_change: Box<dyn Fn() + Send + Sync>,
    model: OnceLock<Arc<dyn LocalModel>>,
    model_rests_until: Mutex<Option<Instant>>,
    /// The model is not installed: its jobs rest until "Erneut prüfen", a new choice or the next start, rather than
    /// asking every `MODEL_REST` without an end.
    model_missing: AtomicBool,
    database_rest: Mutex<Duration>,
    /// How often a worker took a job, for the test of the rest.
    attempts: AtomicUsize,
    /// How often the model ran out of time on a job, while the app runs.
    timeouts: Mutex<HashMap<i64, u32>>,
    /// Held while the queue has work, so the model stays loaded between the jobs.
    working: Mutex<Option<crate::ollama::AtWork>>,
}

impl Intake {
    pub fn new(archive: Arc<Mutex<Opened>>, on_change: Box<dyn Fn() + Send + Sync>) -> Arc<Self> {
        Arc::new(Self {
            archive,
            paused: AtomicBool::new(false),
            claimed: Mutex::new(HashSet::new()),
            asleep: Mutex::new(()),
            woken: Condvar::new(),
            on_change,
            model: OnceLock::new(),
            model_rests_until: Mutex::new(None),
            model_missing: AtomicBool::new(false),
            database_rest: Mutex::new(DATABASE_REST),
            attempts: AtomicUsize::new(0),
            timeouts: Mutex::new(HashMap::new()),
            working: Mutex::new(None),
        })
    }

    pub fn archive(&self) -> &Mutex<Opened> {
        &self.archive
    }

    /// Starts the workers. Each runs until the app ends.
    pub fn start(self: &Arc<Self>, workers: usize, pdfium: Option<&'static Pdfium>) {
        for _ in 0..workers.max(1) {
            let intake = Arc::clone(self);
            std::thread::spawn(move || intake.work(pdfium));
        }
    }

    pub fn enqueue(&self, paths: &[PathBuf], source: Source) -> Result<u32, IntakeError> {
        let count = self
            .with_archive(|ready| {
                jobs::enqueue(ready.connection(), paths, source, Timestamp::now())
            })
            .ok_or(IntakeError::NotReady)?
            .map_err(|_| IntakeError::Queue)?;
        self.wake();
        Ok(count)
    }

    /// Wakes the workers, also for jobs another part wrote into the queue in its own transaction.
    pub fn wake(&self) {
        self.woken.notify_all();
        (self.on_change)();
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
        self.wake();
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn model(&self) -> Option<Arc<dyn LocalModel>> {
        self.model.get().cloned()
    }

    /// The local model the workers ask for the fields code left empty. Set once, before `start`: a second one is not
    /// taken.
    pub fn set_model(&self, model: Arc<dyn LocalModel>) {
        let _ = self.model.set(model);
    }

    /// "Erneut prüfen", a new model or "Ohne Modell lesen": the jobs that wait for the model are taken again.
    pub fn recheck_model(&self) {
        self.model_missing.store(false, Ordering::SeqCst);
        self.end_model_rest();
    }

    /// Whether the jobs of the stage `model` rest because the model is not installed.
    pub fn model_missing(&self) -> bool {
        self.model_missing.load(Ordering::SeqCst)
    }

    /// The end of the app: no worker takes a new job, the step that runs ends or stops at its stage, waited for at
    /// most `wait`. Returns whether every worker was free in time.
    pub fn end(&self, wait: Duration) -> bool {
        self.paused.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + wait;
        let mut free = false;
        while !free && Instant::now() < deadline {
            free = self
                .claimed
                .lock()
                .map_or(true, |claimed| claimed.is_empty());
            if !free {
                std::thread::sleep(END_LOOKS_EVERY);
            }
        }
        if let Ok(mut working) = self.working.lock() {
            *working = None;
        }
        free
    }

    /// The rest after a model gave no answer ends now. `recheck_model` uses it, and a test that wants to see what
    /// rests for another reason.
    pub(crate) fn end_model_rest(&self) {
        if let Ok(mut until) = self.model_rests_until.lock() {
            *until = None;
        }
        self.woken.notify_all();
    }

    /// A seam for the tests: a shorter rest after a refused write.
    #[cfg(test)]
    pub fn set_rest(&self, rest: Duration) {
        if let Ok(mut set) = self.database_rest.lock() {
            *set = rest;
        }
    }

    /// A seam for the tests: how often a worker took a job.
    #[cfg(test)]
    pub fn attempts(&self) -> usize {
        self.attempts.load(Ordering::SeqCst)
    }

    /// `None` while the archive is not open.
    fn with_archive<T>(&self, run: impl FnOnce(&Archive) -> T) -> Option<T> {
        let guard = crate::archive::lock(&self.archive);
        match &*guard {
            Opened::Ready(ready) => Some(run(ready)),
            _ => None,
        }
    }

    fn work(&self, pdfium: Option<&'static Pdfium>) {
        loop {
            match self.claim() {
                Some(job) if !self.is_paused() => self.run(&job, pdfium),
                claimed_while_paused => {
                    if let Some(job) = claimed_while_paused {
                        self.release(&job);
                    }
                    self.rest_from_work();
                    self.sleep();
                }
            }
        }
    }

    /// The oldest open job no other worker holds, as it stands once it is held.
    fn claim(&self) -> Option<Job> {
        // An archive that is closed or cannot be read has no job for now.
        let open = self
            .with_archive(|ready| jobs::open_jobs(ready.connection()))?
            .ok()?;
        self.claim_of(open)
    }

    /// The first job of `open` no other worker holds. `open` was read before the job was held, so another worker may
    /// have moved the job on or ended it and let it go since: it is read again once it is held, and one that ended is
    /// passed over.
    fn claim_of(&self, open: Vec<Job>) -> Option<Job> {
        let held = self.hold_first(open)?;
        match self.with_archive(|ready| jobs::open_job(ready.connection(), held.id)) {
            Some(Ok(Some(job))) => Some(job),
            Some(Ok(None)) => {
                self.release(&held);
                self.claim()
            }
            _ => {
                self.release(&held);
                None
            }
        }
    }

    fn hold_first(&self, open: Vec<Job>) -> Option<Job> {
        let rests = self.model_rests() || self.model_missing();
        let given_up: HashSet<i64> = self
            .timeouts
            .lock()
            .map(|timeouts| {
                timeouts
                    .iter()
                    .filter(|(_, count)| **count >= MODEL_TIMEOUTS)
                    .map(|(job, _)| *job)
                    .collect()
            })
            .unwrap_or_default();
        let mut claimed = self.claimed.lock().ok()?;
        let job = open
            .into_iter()
            // A job that goes on without the model does not rest for it.
            .filter(|job| !(rests && job.stage == Stage::Model && !given_up.contains(&job.id)))
            .find(|job| !claimed.contains(&job.id))?;
        claimed.insert(job.id);
        Some(job)
    }

    fn release(&self, job: &Job) {
        if let Ok(mut claimed) = self.claimed.lock() {
            claimed.remove(&job.id);
        }
    }

    fn run(&self, job: &Job, pdfium: Option<&'static Pdfium>) {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        self.keep_model_loaded();
        let ended = self.process_caught(job, pdfium);
        self.note_end_of(job, &ended);
        // A stop for the database leaves the job where it was. A job whose document the owner deleted meanwhile
        // ended, it did not fail to write.
        let refused = ended == Err(Stopped::Database) && self.job_exists(job);
        self.release(job);
        self.snapshot_when_done();
        (self.on_change)();
        if refused {
            crate::log::problem("Der Eingang konnte nicht schreiben und ruht");
            let rest = self
                .database_rest
                .lock()
                .map_or(DATABASE_REST, |rest| *rest);
            std::thread::sleep(rest);
        }
    }

    fn keep_model_loaded(&self) {
        if let Ok(mut working) = self.working.lock()
            && working.is_none()
        {
            *working = Some(crate::ollama::at_work(self.model.get()));
        }
    }

    /// A panic of one job ends that job, not the worker: it is logged by the hook of the panic, the job fails, the
    /// lock it may have poisoned is cleared, and the queue goes on at once. Only an archive that refuses to fail the job
    /// is a refused write.
    fn process_caught(&self, job: &Job, pdfium: Option<&'static Pdfium>) -> Result<Stage, Stopped> {
        // A job the model ran out of time on too often goes on as if there were no model.
        let model = self
            .model
            .get()
            .map(|model| model.as_ref())
            .filter(|_| !self.gave_up_on_model(job));
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            process(&self.archive, pdfium, model, job, &self.paused, &mut |_| {
                false
            })
        }))
        .unwrap_or_else(|_| {
            self.archive.clear_poison();
            crate::log::problem("Ein Auftrag des Eingangs brach ab");
            if self.fail_broken(job) {
                Ok(Stage::Failed)
            } else {
                Err(Stopped::Database)
            }
        })
    }

    fn gave_up_on_model(&self, job: &Job) -> bool {
        self.timeouts.lock().is_ok_and(|timeouts| {
            timeouts
                .get(&job.id)
                .is_some_and(|count| *count >= MODEL_TIMEOUTS)
        })
    }

    /// What the end of a job means for the model, by the reason the job keeps: a job the model ran out of time on is
    /// counted, any other end forgets its count. A job that waits for the model rests it, and one that waits because
    /// the model is not installed rests it until the owner checks again. An Ollama out of reach is asked again after
    /// the rest.
    fn note_end_of(&self, job: &Job, ended: &Result<Stage, Stopped>) {
        let waits_for_model = *ended == Ok(Stage::Model);
        let reason = if waits_for_model {
            self.kept_reason(job)
        } else {
            None
        };
        let out_of_time = reason
            .as_ref()
            .is_some_and(|reason| *reason == ModelError::Timeout.to_string());
        if let Ok(mut timeouts) = self.timeouts.lock() {
            if out_of_time {
                *timeouts.entry(job.id).or_default() += 1;
            } else {
                timeouts.remove(&job.id);
            }
        }
        if waits_for_model {
            self.rest_model();
            if reason.is_some_and(|reason| ModelError::is_not_installed(&reason)) {
                self.model_missing.store(true, Ordering::SeqCst);
            }
        }
    }

    /// `None` also where the reason cannot be read: the job is then asked about again after the rest.
    fn kept_reason(&self, job: &Job) -> Option<String> {
        self.with_archive(|ready| jobs::reason_of(ready.connection(), job.id))?
            .ok()
            .flatten()
    }

    fn rest_model(&self) {
        if let Ok(mut until) = self.model_rests_until.lock() {
            *until = Some(Instant::now() + MODEL_REST);
        }
    }

    fn model_rests(&self) -> bool {
        self.model_rests_until
            .lock()
            .ok()
            .and_then(|until| *until)
            .is_some_and(|until| Instant::now() < until)
    }

    /// A job that cannot be asked about counts as gone only when the archive answered that it is.
    fn job_exists(&self, job: &Job) -> bool {
        self.with_archive(|ready| jobs::exists(ready.connection(), job.id).unwrap_or(false))
            .unwrap_or(true)
    }

    /// A job whose step panicked fails with a reason, so it is not taken again and again. `false` where the archive
    /// refused that write too: the job stays open, and the next turn breaks on it again.
    fn fail_broken(&self, job: &Job) -> bool {
        self.with_archive(|ready| jobs::fail(ready.connection(), job.id, BROKEN, Timestamp::now()))
            .is_some_and(|written| written.is_ok())
    }

    /// Once the queue is empty, a snapshot when many documents came in. Under the lock of
    /// the archive, so two workers that finish together take one snapshot.
    fn snapshot_when_done(&self) {
        self.with_archive(|ready| {
            if jobs::count_busy(ready.connection()).ok() != Some(0) {
                return;
            }
            if crate::archive::snapshots::after_import(
                ready.connection(),
                ready.path(),
                Timestamp::now(),
            )
            .is_err()
            {
                crate::log::problem("Der Sicherungspunkt nach dem Import schlug fehl");
            }
        });
    }

    /// The queue has nothing to do for any worker, so the model is not kept loaded for it. Checked under the lock a
    /// worker takes when it begins, so work that begins now is not ended here.
    fn rest_from_work(&self) {
        let Ok(mut working) = self.working.lock() else {
            return;
        };
        if self.claimed.lock().is_ok_and(|claimed| claimed.is_empty()) {
            *working = None;
        }
    }

    fn sleep(&self) {
        if let Ok(guard) = self.asleep.lock() {
            // Woken or not, the worker looks for a job next.
            let _ = self.woken.wait_timeout(guard, IDLE_LOOK);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod worker_tests;
