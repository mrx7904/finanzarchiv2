//! The intake queue: every way in creates jobs, workers move them through the stages, and a
//! restart resumes each job at the stage it reached (FA-09, knowledge/decision-intake.md).

pub mod jobs;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use jiff::Timestamp;

use crate::archive::Opened;
use crate::documents::{self, Outcome, Refusal, Source};
use crate::kinds;
use crate::ollama::LocalModel;
use crate::pages;
use crate::pdf::Pdfium;
use crate::readers;
pub use jobs::{Job, Stage};

/// The places where a test may stop a worker as if the app had been killed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Point {
    /// The file was read and checked, nothing was written.
    Prepared,
    /// The file lies under its hash, the transaction with its row and the job is not committed.
    BeforeCommit,
    /// The store is committed.
    AfterCommit,
    /// A pass-through stage is committed.
    Advanced,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// A test killed the worker at a `Point`.
    Killed,
    /// The archive could not be written. The job keeps its stage and is tried again.
    Database,
    /// The archive is not open, nothing can be done.
    NotReady,
}

/// Writes how long a stage took when it is dropped (#161), so a stage that stops early is timed too.
struct Timed(&'static str, Instant);

impl Drop for Timed {
    fn drop(&mut self) {
        crate::log::timing(self.0, self.1.elapsed());
    }
}

/// Moves one job through its stages until it is done, the queue is paused, or `kill` says stop.
/// `kill` is asked at every `Point`. The app passes one that never stops.
pub fn process(
    archive: &Mutex<Opened>,
    pdfium: Option<&Pdfium>,
    model: Option<&dyn LocalModel>,
    job: &Job,
    paused: &AtomicBool,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    #[cfg(test)]
    if job.name == tests::PANICS {
        panic!("a step that breaks, for the test of #70");
    }
    #[cfg(test)]
    if job.name == tests::PANICS_LOCKED {
        let _held = crate::archive::lock(archive);
        panic!("a step that breaks while it holds the archive, for the test of #77");
    }
    let mut stage = job.stage;
    while !stage.is_final() && !paused.load(Ordering::SeqCst) {
        let since = Instant::now();
        let step = match stage {
            Stage::Queued => "intake.store",
            Stage::Stored => "intake.text",
            Stage::Text => "intake.classify",
            Stage::Classified => "intake.read",
            Stage::Read | Stage::Model => "intake.model",
            Stage::Checked => "intake.check",
            _ => "intake.advance",
        };
        // How long each stage of a job took (#161), also when it stopped: the guard writes at the end of the turn.
        let _timed = Timed(step, since);
        stage = match stage {
            Stage::Queued => store(archive, pdfium, job, kill)?,
            Stage::Stored => read_text(archive, pdfium, job, kill)?,
            Stage::Text => classify(archive, job, kill)?,
            Stage::Classified => read_values(archive, job, kill)?,
            Stage::Read | Stage::Model => {
                let next = read_by_model(archive, pdfium, model, job, kill)?;
                if next == Stage::Model {
                    return Ok(next);
                }
                next
            }
            Stage::Checked => check(archive, job, kill)?,
            _ => advance(archive, job, stage, kill)?,
        };
    }
    Ok(stage)
}

fn store(
    archive: &Mutex<Opened>,
    pdfium: Option<&Pdfium>,
    job: &Job,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    // Reading and checking need no database, so several workers do them at once.
    let prepared = fs::read(&job.path)
        .map_err(|_| Refusal::Unreadable)
        .and_then(|bytes| documents::prepare(pdfium, &bytes).map(|prepared| (prepared, bytes)));
    if kill(Point::Prepared) {
        return Err(Stopped::Killed);
    }
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        return Err(Stopped::NotReady);
    };
    let root = documents::archive_root(ready.path());
    let now = Timestamp::now();
    let tx = ready
        .connection()
        .unchecked_transaction()
        .map_err(|_| Stopped::Database)?;
    let outcome = match prepared {
        Ok((prepared, bytes)) => {
            documents::store(&tx, &root, &prepared, &bytes, &job.name, job.source, now)
                .unwrap_or_else(Outcome::Refused)
        }
        Err(refusal) => Outcome::Refused(refusal),
    };
    let stage = jobs::record_store(&tx, job.id, &outcome, now).map_err(|_| Stopped::Database)?;
    if kill(Point::BeforeCommit) {
        return Err(Stopped::Killed);
    }
    tx.commit().map_err(|_| Stopped::Database)?;
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(stage)
}

/// The stage `text`: the lines of every page with their place, or the mark that a PDF is a scan
/// or the file an image. Reading runs beside the database, saving is one transaction with the stage.
fn read_text(
    archive: &Mutex<Opened>,
    pdfium: Option<&Pdfium>,
    job: &Job,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    let located = {
        let guard = crate::archive::lock(archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        let root = documents::archive_root(ready.path());
        let document =
            jobs::document_of(ready.connection(), job.id).map_err(|_| Stopped::Database)?;
        match document {
            Some(id) => documents::stored_of(ready.connection(), &root, id)
                .map_err(|_| Stopped::Database)?
                .map(|(path, file_type)| (id, path, file_type)),
            None => None,
        }
    };
    // A job without its document (it cannot happen after a store) goes on without text.
    let Some((id, path, file_type)) = located else {
        return advance(archive, job, Stage::Stored, kill);
    };
    let read = match (file_type, pdfium) {
        (documents::FileType::Pdf, Some(pdfium)) => fs::read(&path).ok().and_then(|bytes| {
            let read = pages::read(pdfium, &bytes).ok()?;
            let state = if pages::is_scan(&read) {
                "scan"
            } else {
                "text"
            };
            Some((read, state, readers::e_invoice::attachment(pdfium, &bytes)))
        }),
        (documents::FileType::Pdf, None) => None,
        // A CSV statement keeps each line of its table as a line of one page (#21).
        (documents::FileType::Csv, _) => fs::read(&path).ok().map(|bytes| {
            let text = crate::statements::layout_b::decode(&bytes);
            let page = pages::PageText {
                number: 1,
                width: 0.0,
                height: 0.0,
                lines: crate::statements::layout_b::lines_of(&text),
            };
            (vec![page], "table", None)
        }),
        // A mail keeps each line of its prepared text as a line of one page (#31).
        (documents::FileType::Mail, _) => fs::read(&path).ok().map(|bytes| {
            let text = String::from_utf8_lossy(&bytes);
            let body: String = text.lines().skip(1).collect::<Vec<_>>().join("\n");
            let page = pages::PageText {
                number: 1,
                width: 0.0,
                height: 0.0,
                lines: crate::statements::layout_b::lines_of(&body),
            };
            (vec![page], "mail", None)
        }),
        _ => Some((Vec::new(), "image", None)),
    };
    if kill(Point::Prepared) {
        return Err(Stopped::Killed);
    }
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        return Err(Stopped::NotReady);
    };
    let tx = ready
        .connection()
        .unchecked_transaction()
        .map_err(|_| Stopped::Database)?;
    if let Some((read, state, attachment)) = read {
        documents::save_pages(&tx, id, &read, state).map_err(|_| Stopped::Database)?;
        readers::e_invoice::save_attachment(&tx, id, attachment.as_ref())
            .map_err(|_| Stopped::Database)?;
    }
    jobs::set_stage(&tx, job.id, Stage::Text, Timestamp::now()).map_err(|_| Stopped::Database)?;
    if kill(Point::BeforeCommit) {
        return Err(Stopped::Killed);
    }
    tx.commit().map_err(|_| Stopped::Database)?;
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(Stage::Text)
}

/// The stage `classified`: the kind of the document from the lines the stage `text` stored, with
/// the signals it rests on, in one transaction with the stage.
fn classify(
    archive: &Mutex<Opened>,
    job: &Job,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    {
        let guard = crate::archive::lock(archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        let tx = ready
            .connection()
            .unchecked_transaction()
            .map_err(|_| Stopped::Database)?;
        if let Some(id) = jobs::document_of(&tx, job.id).map_err(|_| Stopped::Database)? {
            let lines = documents::lines_of(&tx, id).map_err(|_| Stopped::Database)?;
            // A CSV statement is known by its layout (#21), a table has no sentences to count.
            let found = if crate::statements::layout_b::looks_like(&lines.join("\n")) {
                kinds::Classified {
                    kind: kinds::Kind::Statement,
                    signals: vec!["umsatzanzeige"],
                }
            } else {
                kinds::classify(lines.iter().map(String::as_str))
            };
            // A mail of PayPal is a receipt by code (#32).
            let paypal = job.source == documents::Source::Mail
                && crate::readers::paypal::read_payment(
                    &crate::readers::lines_of(&tx, id).map_err(|_| Stopped::Database)?,
                )
                .is_some_and(|payment| payment.complete());
            let found = if paypal {
                kinds::Classified {
                    kind: kinds::Kind::Receipt,
                    signals: vec!["paypal"],
                }
            } else {
                found
            };
            // A file of a mail takes the kind the model gave its mail when code cannot tell (#31).
            let hinted = match found.kind {
                kinds::Kind::Other | kinds::Kind::Unknown
                    if job.source == documents::Source::Mail =>
                {
                    crate::mail::reader::hint_for(&tx, &job.path).map_err(|_| Stopped::Database)?
                }
                _ => None,
            };
            let found = match hinted {
                Some(kind) => kinds::Classified {
                    kind,
                    signals: vec![crate::mail::reader::HINT_SIGNAL],
                },
                None => found,
            };
            documents::set_kind(&tx, id, found.kind, &found.signals)
                .map_err(|_| Stopped::Database)?;
        }
        jobs::set_stage(&tx, job.id, Stage::Classified, Timestamp::now())
            .map_err(|_| Stopped::Database)?;
        if kill(Point::BeforeCommit) {
            return Err(Stopped::Killed);
        }
        tx.commit().map_err(|_| Stopped::Database)?;
    }
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(Stage::Classified)
}

/// The stage `read`: the readers that fit the kind fill `field_values`, in one transaction with
/// the stage. The model and the image reader join in #14 and #15.
fn read_values(
    archive: &Mutex<Opened>,
    job: &Job,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    {
        let guard = crate::archive::lock(archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        let tx = ready
            .connection()
            .unchecked_transaction()
            .map_err(|_| Stopped::Database)?;
        if let Some(id) = jobs::document_of(&tx, job.id).map_err(|_| Stopped::Database)? {
            let kind: String = tx
                .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .map_err(|_| Stopped::Database)?;
            readers::read_document(&tx, id, kinds::Kind::from_code(&kind), Timestamp::now())
                .map_err(|_| Stopped::Database)?;
        }
        jobs::set_stage(&tx, job.id, Stage::Read, Timestamp::now())
            .map_err(|_| Stopped::Database)?;
        if kill(Point::BeforeCommit) {
            return Err(Stopped::Killed);
        }
        tx.commit().map_err(|_| Stopped::Database)?;
    }
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(Stage::Read)
}

fn advance(
    archive: &Mutex<Opened>,
    job: &Job,
    stage: Stage,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    let next = stage.next();
    {
        let guard = crate::archive::lock(archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        jobs::set_stage(ready.connection(), job.id, next, Timestamp::now())
            .map_err(|_| Stopped::Database)?;
    }
    if kill(Point::Advanced) {
        return Err(Stopped::Killed);
    }
    Ok(next)
}

/// What the model step needs of a document, read under the lock: the kind, the fields of the kind
/// no reader found, the lines, whether it has text, and where the file lies.
struct Asked {
    id: i64,
    kind: kinds::Kind,
    fields: Vec<readers::model::Field>,
    lines: Vec<readers::Line>,
    found: Vec<String>,
    scan: bool,
    /// The owner chose the kind, so the image is read in it and never asked for another (#145).
    owner_kind: bool,
    stored: Option<(PathBuf, documents::FileType)>,
}

fn asked(conn: &rusqlite::Connection, root: &std::path::Path, id: i64) -> rusqlite::Result<Asked> {
    let (kind, state, signals): (String, Option<String>, Option<String>) = conn.query_row(
        "SELECT kind, text_state, kind_signals FROM documents WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let kind = kinds::Kind::from_code(&kind);
    let found: Vec<String> = conn
        .prepare("SELECT DISTINCT field FROM field_values WHERE document_id = ?1 AND reader NOT LIKE 'model:%' AND reader NOT LIKE 'image:%'")?
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // A payslip whose code values add up needs no model: the sum is its second reader (#109).
    let proved = kind == kinds::Kind::Payslip && crate::checks::payslip_adds_up_by_code(conn, id)?;
    let fields: Vec<readers::model::Field> = readers::model::fields_of(kind)
        .iter()
        .copied()
        .filter(|_| !proved)
        // The decisive values are asked even when code found them: two independent readers (#16).
        .filter(|field| {
            !found.iter().any(|f| f == field.name)
                || readers::image::decisive(kind).contains(&field.name)
        })
        .collect();
    Ok(Asked {
        id,
        kind,
        lines: if fields.is_empty() {
            Vec::new()
        } else {
            readers::lines_of(conn, id)?
        },
        fields,
        found,
        scan: matches!(state.as_deref(), Some("scan" | "image")),
        owner_kind: signals.is_some_and(|signals| signals.contains("\"owner\"")),
        stored: documents::stored_of(conn, root, id)?,
    })
}

/// The stage after `read`: the local model reads the fields code left empty, from the text, and a
/// scan or a decisive value still missing from the page image (#15). Asking runs beside the
/// database. Without an answer the job waits in the stage `model` with the reason and is asked
/// again later. A document without anything to ask, or an app without a model, goes on at once.
fn read_by_model(
    archive: &Mutex<Opened>,
    pdfium: Option<&Pdfium>,
    model: Option<&dyn LocalModel>,
    job: &Job,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    let asked = {
        let guard = crate::archive::lock(archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        let root = documents::archive_root(ready.path());
        match jobs::document_of(ready.connection(), job.id).map_err(|_| Stopped::Database)? {
            Some(id) => Some(asked(ready.connection(), &root, id).map_err(|_| Stopped::Database)?),
            None => None,
        }
    };
    // "Ohne Modell lesen" (#76): the document goes on as if there were no model, so a decisive value without its
    // second reader becomes a question in "Prüfen" and nothing is filed on less proof.
    let without = {
        let guard = crate::archive::lock(archive);
        match &*guard {
            Opened::Ready(ready) => readers::model::without_model(ready.connection()),
            _ => false,
        }
    };
    let (Some(model), Some(asked), false) = (model, asked, without) else {
        return advance(archive, job, Stage::Read, kill);
    };
    let wait = |error: &crate::ollama::ModelError| error.should_wait().then(|| error.to_string());
    let spoiled = |error: crate::ollama::ModelError| readers::model::Finding {
        field: "",
        detail: error.to_string(),
    };

    let mut text = None;
    if !asked.scan && !asked.fields.is_empty() && !asked.lines.is_empty() {
        match readers::model::ask(model, asked.kind, &asked.fields, &asked.lines) {
            Err(error) if wait(&error).is_some() => {
                return hold_for_model(archive, job, &error.to_string());
            }
            Err(error) => {
                text = Some(readers::model::Read {
                    values: Vec::new(),
                    findings: vec![spoiled(error)],
                });
            }
            Ok(read) => text = Some(read),
        }
    }
    let mut found = asked.found.clone();
    found.extend(
        text.iter()
            .flat_map(|read| read.values.iter().map(|value| value.field.to_owned())),
    );
    let lacking = readers::image::missing_decisive(asked.kind, &found);
    let mut image = None;
    let pictured = !matches!(asked.stored, Some((_, documents::FileType::Mail)));
    if pictured && (asked.scan || !lacking.is_empty()) {
        let pngs = match (&asked.stored, pdfium) {
            (Some((path, file_type)), Some(pdfium)) => fs::read(path)
                .map(|bytes| {
                    readers::image::pages_of(pdfium, &bytes, *file_type, readers::image::WIDTH)
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let kind = (!asked.scan || asked.owner_kind).then_some(asked.kind);
        match readers::image::ask(model, kind, &lacking, &pngs) {
            Err(error) if wait(&error).is_some() => {
                return hold_for_model(archive, job, &error.to_string());
            }
            Err(error) => {
                image = Some(readers::image::Read {
                    findings: vec![spoiled(error)],
                    ..readers::image::Read::default()
                });
            }
            Ok(read) => image = Some(read),
        }
    }
    if kill(Point::Prepared) {
        return Err(Stopped::Killed);
    }
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        return Err(Stopped::NotReady);
    };
    let tx = ready
        .connection()
        .unchecked_transaction()
        .map_err(|_| Stopped::Database)?;
    let now = Timestamp::now();
    let name = model.name();
    if let Some(read) = &text {
        read.save(&tx, asked.id, &name, now)
            .map_err(|_| Stopped::Database)?;
    }
    if let Some(read) = &image {
        if let Some(kind) = read.kind {
            documents::set_kind(&tx, asked.id, kind, &["image"]).map_err(|_| Stopped::Database)?;
        }
        read.save(&tx, asked.id, &name, now)
            .map_err(|_| Stopped::Database)?;
    }
    jobs::set_stage(&tx, job.id, Stage::Checked, now).map_err(|_| Stopped::Database)?;
    if kill(Point::BeforeCommit) {
        return Err(Stopped::Killed);
    }
    tx.commit().map_err(|_| Stopped::Database)?;
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(Stage::Checked)
}

/// The stage `checked`: the checks of #16 decide, in one transaction with the stage, whether the
/// document is filed by itself or waits for the owner with its reasons.
fn check(
    archive: &Mutex<Opened>,
    job: &Job,
    kill: &mut dyn FnMut(Point) -> bool,
) -> Result<Stage, Stopped> {
    let next = {
        let guard = crate::archive::lock(archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        let tx = ready
            .connection()
            .unchecked_transaction()
            .map_err(|_| Stopped::Database)?;
        let next = match jobs::document_of(&tx, job.id).map_err(|_| Stopped::Database)? {
            Some(id) => {
                let verdict = crate::checks::decide(&tx, id, Timestamp::now())
                    .map_err(|_| Stopped::Database)?;
                if verdict.filed() {
                    Stage::Filed
                } else {
                    Stage::Waiting
                }
            }
            None => Stage::Filed,
        };
        jobs::set_stage(&tx, job.id, next, Timestamp::now()).map_err(|_| Stopped::Database)?;
        if kill(Point::BeforeCommit) {
            return Err(Stopped::Killed);
        }
        tx.commit().map_err(|_| Stopped::Database)?;
        next
    };
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(next)
}

/// Holds the job in the stage `model` with the German reason the model gave none.
fn hold_for_model(archive: &Mutex<Opened>, job: &Job, reason: &str) -> Result<Stage, Stopped> {
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        return Err(Stopped::NotReady);
    };
    jobs::wait_for_model(ready.connection(), job.id, reason, Timestamp::now())
        .map_err(|_| Stopped::Database)?;
    Ok(Stage::Model)
}

/// How long the jobs in the stage `model` rest after Ollama gave no answer.
/// Why a job failed whose step panicked (#70). The intake line shows it.
pub const BROKEN: &str = "Beim Einlesen brach etwas ab.";
pub const MODEL_REST: Duration = Duration::from_secs(30);
/// How often the model may run out of time on one job (#162). Then the job goes on without it, to "Prüfen" with the
/// values code read, instead of being asked for 180 s again and again.
pub const MODEL_TIMEOUTS: u32 = 3;

/// The queue of the running app: its workers, the pause and who hears about changes.
pub struct Intake {
    archive: Arc<Mutex<Opened>>,
    paused: AtomicBool,
    claimed: Mutex<HashSet<i64>>,
    wake: (Mutex<()>, Condvar),
    on_change: Box<dyn Fn() + Send + Sync>,
    model: OnceLock<Arc<dyn LocalModel>>,
    model_rests_until: Mutex<Option<Instant>>,
    /// The model is not installed (#76): its jobs rest until "Erneut prüfen", a new choice or the next start, rather than
    /// asking every 30 seconds without an end.
    model_missing: AtomicBool,
    /// How long a worker rests after the archive refused a write, so a full disk does not make it spin (#77).
    rest: Mutex<Duration>,
    /// How often a worker took a job, for the test of the rest.
    attempts: std::sync::atomic::AtomicUsize,
    /// How often the model ran out of time on a job, while the app runs (#162).
    timeouts: Mutex<HashMap<i64, u32>>,
    /// Held while the queue has work, so the model stays loaded between the jobs (#162).
    working: Mutex<Option<crate::ollama::AtWork>>,
}

/// The rest after a refused write.
pub const DATABASE_REST: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
#[error("Eingang: Datenbank")]
pub struct IntakeError;

impl Intake {
    pub fn new(archive: Arc<Mutex<Opened>>, on_change: Box<dyn Fn() + Send + Sync>) -> Arc<Self> {
        Arc::new(Self {
            archive,
            paused: AtomicBool::new(false),
            claimed: Mutex::new(HashSet::new()),
            wake: (Mutex::new(()), Condvar::new()),
            on_change,
            model: OnceLock::new(),
            model_rests_until: Mutex::new(None),
            model_missing: AtomicBool::new(false),
            rest: Mutex::new(DATABASE_REST),
            attempts: std::sync::atomic::AtomicUsize::new(0),
            timeouts: Mutex::new(HashMap::new()),
            working: Mutex::new(None),
        })
    }

    /// For the tests: the rest of 30 s after a model gave no answer ends now, so a test sees what rests for another reason.
    #[cfg(test)]
    pub fn end_model_rest(&self) {
        if let Ok(mut until) = self.model_rests_until.lock() {
            *until = None;
        }
        self.wake.1.notify_all();
    }

    /// For the tests: a shorter rest after a refused write.
    pub fn set_rest(&self, rest: Duration) {
        if let Ok(mut set) = self.rest.lock() {
            *set = rest;
        }
    }

    /// How often a worker took a job.
    pub fn attempts(&self) -> usize {
        self.attempts.load(Ordering::SeqCst)
    }

    /// The end of the app (#77): no worker takes a new job, the step that runs ends or stops at its stage, waited for at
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
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        // The app ends: the model is not kept for the queue any longer (#162).
        if let Ok(mut working) = self.working.lock() {
            *working = None;
        }
        free
    }

    /// The local model, when one was set.
    pub fn model(&self) -> Option<Arc<dyn LocalModel>> {
        self.model.get().cloned()
    }

    /// The local model the workers ask for the fields code left empty. Set once, before `start`.
    pub fn set_model(&self, model: Arc<dyn LocalModel>) {
        let _ = self.model.set(model);
    }

    /// "Erneut prüfen", a new model or "Ohne Modell lesen" (#76): the jobs that wait for the model are taken again.
    pub fn recheck_model(&self) {
        self.model_missing.store(false, Ordering::SeqCst);
        if let Ok(mut until) = self.model_rests_until.lock() {
            *until = None;
        }
        self.wake.1.notify_all();
    }

    /// Whether the jobs of the stage `model` rest because the model is not installed.
    pub fn model_missing(&self) -> bool {
        self.model_missing.load(Ordering::SeqCst)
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
        let count = {
            let guard = crate::archive::lock(&self.archive);
            let Opened::Ready(ready) = &*guard else {
                return Err(IntakeError);
            };
            jobs::enqueue(ready.connection(), paths, source, Timestamp::now())
                .map_err(|_| IntakeError)?
        };
        self.wake.1.notify_all();
        (self.on_change)();
        Ok(count)
    }

    /// Wakes the workers for jobs another part wrote into the queue in its own transaction (#143).
    pub fn wake(&self) {
        self.wake.1.notify_all();
        (self.on_change)();
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
        self.wake.1.notify_all();
        (self.on_change)();
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    fn work(&self, pdfium: Option<&'static Pdfium>) {
        loop {
            match self.claim() {
                Some(job) if !self.is_paused() => {
                    // A stop for the database or a closed archive leaves the job where it was.
                    self.attempts.fetch_add(1, Ordering::SeqCst);
                    if let Ok(mut working) = self.working.lock()
                        && working.is_none()
                    {
                        *working = Some(crate::ollama::at_work(self.model.get()));
                    }
                    // A job the model ran out of time on too often goes on as if there were no model (#162).
                    let model = self
                        .model
                        .get()
                        .map(|model| model.as_ref())
                        .filter(|_| !self.gave_up_on_model(&job));
                    // A panic of one job ends that job, not the worker (#70): it is logged by the hook of the
                    // panic, the job fails, the lock it may have poisoned is cleared, and the queue goes on.
                    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        process(
                            &self.archive,
                            pdfium,
                            model,
                            &job,
                            &self.paused,
                            &mut |_| false,
                        )
                    }))
                    .unwrap_or_else(|_| {
                        self.archive.clear_poison();
                        crate::log::problem("Ein Auftrag des Eingangs brach ab");
                        self.fail_broken(&job);
                        Err(Stopped::Database)
                    });
                    self.count_timeout(&job, ended == Ok(Stage::Model));
                    if ended == Ok(Stage::Model) {
                        self.rest_model();
                        if self.waits_for_a_missing_model(&job) {
                            self.model_missing.store(true, Ordering::SeqCst);
                        }
                    }
                    // A job whose document the owner deleted meanwhile ended, it did not fail to write (#146).
                    let refused = ended == Err(Stopped::Database) && self.job_exists(&job);
                    if let Ok(mut claimed) = self.claimed.lock() {
                        claimed.remove(&job.id);
                    }
                    self.snapshot_when_done();
                    (self.on_change)();
                    if refused {
                        crate::log::problem("Der Eingang konnte nicht schreiben und ruht");
                        let rest = self.rest.lock().map_or(DATABASE_REST, |rest| *rest);
                        std::thread::sleep(rest);
                    }
                }
                claimed => {
                    if let (Some(job), Ok(mut set)) = (claimed, self.claimed.lock()) {
                        set.remove(&job.id);
                    }
                    self.rest_from_work();
                    self.sleep();
                }
            }
        }
    }

    /// The queue has nothing to do for any worker: the model is no longer kept for it (#162). Checked under the lock
    /// a worker takes when it begins, so work that begins now is not ended here.
    fn rest_from_work(&self) {
        let Ok(mut working) = self.working.lock() else {
            return;
        };
        if self.claimed.lock().is_ok_and(|claimed| claimed.is_empty()) {
            *working = None;
        }
    }

    /// Whether the model ran out of time on this job `MODEL_TIMEOUTS` times.
    fn gave_up_on_model(&self, job: &Job) -> bool {
        self.timeouts.lock().is_ok_and(|timeouts| {
            timeouts
                .get(&job.id)
                .is_some_and(|count| *count >= MODEL_TIMEOUTS)
        })
    }

    /// Counts a job the model ran out of time on, by the reason it keeps. Any other end forgets the count.
    fn count_timeout(&self, job: &Job, waits: bool) {
        let out_of_time = waits && {
            let guard = crate::archive::lock(&self.archive);
            match &*guard {
                Opened::Ready(ready) => ready
                    .connection()
                    .query_row(
                        "SELECT error FROM intake_jobs WHERE id = ?1",
                        [job.id],
                        |row| row.get::<_, Option<String>>(0),
                    )
                    .ok()
                    .flatten()
                    .is_some_and(|reason| reason == crate::ollama::ModelError::Timeout.to_string()),
                _ => false,
            }
        };
        if let Ok(mut timeouts) = self.timeouts.lock() {
            if out_of_time {
                *timeouts.entry(job.id).or_default() += 1;
            } else {
                timeouts.remove(&job.id);
            }
        }
    }

    /// Whether the job waits because the model is not installed, by the reason it keeps (#76). An Ollama out of reach
    /// is still asked again after the rest.
    fn waits_for_a_missing_model(&self, job: &Job) -> bool {
        let guard = crate::archive::lock(&self.archive);
        let Opened::Ready(ready) = &*guard else {
            return false;
        };
        ready
            .connection()
            .query_row(
                "SELECT error FROM intake_jobs WHERE id = ?1",
                [job.id],
                |row| row.get::<_, Option<String>>(0),
            )
            .ok()
            .flatten()
            .is_some_and(|reason| crate::ollama::ModelError::is_not_installed(&reason))
    }

    /// Whether the job is still in the queue: deleting its document takes it out.
    fn job_exists(&self, job: &Job) -> bool {
        let guard = crate::archive::lock(&self.archive);
        let Opened::Ready(ready) = &*guard else {
            return true;
        };
        ready
            .connection()
            .query_row("SELECT 1 FROM intake_jobs WHERE id = ?1", [job.id], |_| {
                Ok(())
            })
            .is_ok()
    }

    /// A job whose step panicked fails with a reason, so it is not taken again and again.
    fn fail_broken(&self, job: &Job) {
        if let Opened::Ready(ready) = &*crate::archive::lock(&self.archive) {
            let _ = ready.connection().execute(
                "UPDATE intake_jobs SET stage = 'failed', error = ?2, updated_at = ?3 WHERE id = ?1",
                rusqlite::params![job.id, BROKEN, Timestamp::now().to_string()],
            );
        }
    }

    /// Once the queue is empty, a snapshot when many documents came in (#19). Under the lock of
    /// the archive, so two workers that finish together take one snapshot.
    fn snapshot_when_done(&self) {
        let guard = crate::archive::lock(&self.archive);
        let Opened::Ready(ready) = &*guard else {
            return;
        };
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
    }

    /// The oldest open job no other worker holds.
    fn claim(&self) -> Option<Job> {
        let open = {
            let guard = crate::archive::lock(&self.archive);
            let Opened::Ready(ready) = &*guard else {
                return None;
            };
            jobs::open_jobs(ready.connection()).ok()?
        };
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

    fn sleep(&self) {
        if let Ok(guard) = self.wake.0.lock() {
            let _ = self.wake.1.wait_timeout(guard, Duration::from_secs(2));
        }
    }
}

#[cfg(test)]
mod tests;
