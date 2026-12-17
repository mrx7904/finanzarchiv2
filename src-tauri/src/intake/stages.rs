//! One job through the stages of the intake. A stage reads beside the archive what takes time, then writes what it
//! found and the next stage of the job in one transaction, so a job that is stopped anywhere goes on at the stage it
//! reached.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use jiff::Timestamp;
use rusqlite::Connection;

use super::jobs::{self, Job, Stage};
use crate::archive::{Archive, Opened};
use crate::changes::{self, Action};
use crate::documents::{self, FileType, Incoming, Outcome, Refusal, Source};
use crate::kinds::{self, Classified, Kind};
use crate::ollama::{LocalModel, ModelError};
use crate::pages;
use crate::pdf::Pdfium;
use crate::readers;
use crate::statements::layout_b;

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

/// Asked at every `Point` whether the worker stops there. The app passes one that never stops.
type Kill<'k> = &'k mut dyn FnMut(Point) -> bool;

/// Moves one job through its stages until it is done, the queue is paused, or `kill` says stop.
pub fn process(
    archive: &Mutex<Opened>,
    pdfium: Option<&Pdfium>,
    model: Option<&dyn LocalModel>,
    job: &Job,
    paused: &AtomicBool,
    kill: Kill<'_>,
) -> Result<Stage, Stopped> {
    #[cfg(test)]
    if job.name == super::tests::PANICS {
        panic!("a step that breaks, for the test of a job that panics");
    }
    #[cfg(test)]
    if job.name == super::tests::PANICS_LOCKED {
        let _held = crate::archive::lock(archive);
        panic!("a step that breaks while it holds the archive, for the test of a poisoned lock");
    }
    let step = Step {
        archive,
        pdfium,
        model,
        job,
    };
    let mut stage = job.stage;
    while !stage.is_final() && !paused.load(Ordering::SeqCst) {
        let _timed = Timed {
            step: timing_of(stage),
            since: Instant::now(),
        };
        stage = match stage {
            Stage::Queued => step.store(kill)?,
            Stage::Stored => step.read_text(kill)?,
            Stage::Text => step.classify(kill)?,
            Stage::Classified => step.read_values(kill)?,
            Stage::Read | Stage::Model => {
                let next = step.read_by_model(kill)?;
                if next == Stage::Model {
                    return Ok(next);
                }
                next
            }
            Stage::Checked => step.check(kill)?,
            _ => step.advance(stage, kill)?,
        };
    }
    Ok(stage)
}

fn timing_of(stage: Stage) -> &'static str {
    match stage {
        Stage::Queued => "intake.store",
        Stage::Stored => "intake.text",
        Stage::Text => "intake.classify",
        Stage::Classified => "intake.read",
        Stage::Read | Stage::Model => "intake.model",
        Stage::Checked => "intake.check",
        _ => "intake.advance",
    }
}

/// Writes how long a step took when it is dropped, so a step that stops early is timed too.
struct Timed {
    step: &'static str,
    since: Instant,
}

impl Drop for Timed {
    fn drop(&mut self) {
        crate::log::timing(self.step, self.since.elapsed());
    }
}

fn stopped_after_commit(kill: Kill<'_>) -> Result<(), Stopped> {
    if kill(Point::AfterCommit) {
        return Err(Stopped::Killed);
    }
    Ok(())
}

/// What every step of a job works with.
struct Step<'a> {
    archive: &'a Mutex<Opened>,
    pdfium: Option<&'a Pdfium>,
    model: Option<&'a dyn LocalModel>,
    job: &'a Job,
}

/// Where the document of a job lies and what it is.
struct Located {
    id: i64,
    path: PathBuf,
    file_type: FileType,
}

/// What the stage `text` found in a file.
struct Text {
    pages: Vec<pages::PageText>,
    /// What `documents.text_state` holds: "text", "scan", "table", "mail" or "image".
    state: &'static str,
    attachment: Option<readers::e_invoice::Attachment>,
}

impl Text {
    /// A table or a mail keeps each of its lines as a line of one page without a size.
    fn of_lines(lines: Vec<pages::Line>, state: &'static str) -> Self {
        let page = pages::PageText {
            number: 1,
            width: 0.0,
            height: 0.0,
            lines,
        };
        Self {
            pages: vec![page],
            state,
            attachment: None,
        }
    }
}

/// What the model step needs of a document, read under the lock.
struct Asked {
    id: i64,
    kind: Kind,
    /// The fields of the kind the model is asked for.
    fields: Vec<readers::model::Field>,
    lines: Vec<readers::Line>,
    /// The fields a reader by code found.
    found: Vec<String>,
    scan: bool,
    /// The owner chose the kind, so the image is read in it and never asked for another.
    owner_kind: bool,
    stored: Option<(PathBuf, FileType)>,
}

impl Step<'_> {
    fn with_archive<T>(
        &self,
        run: impl FnOnce(&Archive) -> rusqlite::Result<T>,
    ) -> Result<T, Stopped> {
        let guard = crate::archive::lock(self.archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        run(ready).map_err(|_| Stopped::Database)
    }

    /// Runs `write` in one transaction and commits it, unless `kill` stops the worker before the commit. What it
    /// writes is a change of the log made by the rule `rule`.
    fn in_transaction<T>(
        &self,
        rule: &'static str,
        kill: Kill<'_>,
        write: impl FnOnce(&Connection, &Archive) -> rusqlite::Result<T>,
    ) -> Result<T, Stopped> {
        let guard = crate::archive::lock(self.archive);
        let Opened::Ready(ready) = &*guard else {
            return Err(Stopped::NotReady);
        };
        let tx = crate::archive::atomic(ready.connection()).map_err(|_| Stopped::Database)?;
        let written = changes::by_rule(&tx, Action::ReadDocument, rule, |tx| write(tx, ready))
            .map_err(|_| Stopped::Database)?;
        if kill(Point::BeforeCommit) {
            return Err(Stopped::Killed);
        }
        tx.commit().map_err(|_| Stopped::Database)?;
        Ok(written)
    }

    fn store(&self, kill: Kill<'_>) -> Result<Stage, Stopped> {
        // Reading and checking need no database, so several workers do them at once.
        let prepared = fs::read(&self.job.path)
            .map_err(|_| Refusal::Unreadable)
            .and_then(|bytes| {
                documents::prepare(self.pdfium, &bytes).map(|prepared| (prepared, bytes))
            });
        if kill(Point::Prepared) {
            return Err(Stopped::Killed);
        }
        let stage = self.in_transaction("intake.store", kill, |tx, ready| {
            let now = Timestamp::now();
            let outcome = match &prepared {
                Ok((prepared, bytes)) => {
                    let incoming = Incoming {
                        bytes,
                        original_name: &self.job.name,
                        source: self.job.source,
                        now,
                    };
                    let root = documents::archive_root(ready.path());
                    documents::store(tx, &root, prepared, &incoming)
                        .unwrap_or_else(Outcome::Refused)
                }
                Err(refusal) => Outcome::Refused(refusal.clone()),
            };
            jobs::record_store(tx, self.job.id, &outcome, now)
        })?;
        stopped_after_commit(kill)?;
        Ok(stage)
    }

    /// The stage `text`: the lines of every page with their place, or the mark that a PDF is a scan
    /// or the file an image.
    fn read_text(&self, kill: Kill<'_>) -> Result<Stage, Stopped> {
        // A job without its document (it cannot happen after a store) goes on without text.
        let Some(located) = self.located()? else {
            return self.advance(Stage::Stored, kill);
        };
        let text = self.text_of(&located);
        if kill(Point::Prepared) {
            return Err(Stopped::Killed);
        }
        self.in_transaction("intake.text", kill, |tx, _| {
            if let Some(text) = &text {
                documents::save_pages(tx, located.id, &text.pages, text.state)?;
                readers::e_invoice::save_attachment(tx, located.id, text.attachment.as_ref())?;
            }
            jobs::set_stage(tx, self.job.id, Stage::Text, Timestamp::now())
        })?;
        stopped_after_commit(kill)?;
        Ok(Stage::Text)
    }

    fn located(&self) -> Result<Option<Located>, Stopped> {
        self.with_archive(|ready| {
            let Some(id) = jobs::document_of(ready.connection(), self.job.id)? else {
                return Ok(None);
            };
            let root = documents::archive_root(ready.path());
            let stored = documents::stored_of(ready.connection(), &root, id)?;
            Ok(stored.map(|(path, file_type)| Located {
                id,
                path,
                file_type,
            }))
        })
    }

    /// `None` for a file that cannot be read or a PDF without PDFium: the job goes on without text.
    fn text_of(&self, located: &Located) -> Option<Text> {
        match (located.file_type, self.pdfium) {
            (FileType::Pdf, Some(pdfium)) => {
                let bytes = fs::read(&located.path).ok()?;
                let pages = pages::read(pdfium, &bytes).ok()?;
                let state = if pages::is_scan(&pages) {
                    "scan"
                } else {
                    "text"
                };
                Some(Text {
                    pages,
                    state,
                    attachment: readers::e_invoice::attachment(pdfium, &bytes),
                })
            }
            (FileType::Pdf, None) => None,
            (FileType::Csv, _) => {
                let table = layout_b::decode(&fs::read(&located.path).ok()?);
                Some(Text::of_lines(layout_b::lines_of(&table), "table"))
            }
            (FileType::Mail, _) => {
                let bytes = fs::read(&located.path).ok()?;
                let file = String::from_utf8_lossy(&bytes);
                let body: String = file.lines().skip(1).collect::<Vec<_>>().join("\n");
                Some(Text::of_lines(layout_b::lines_of(&body), "mail"))
            }
            _ => Some(Text {
                pages: Vec::new(),
                state: "image",
                attachment: None,
            }),
        }
    }

    /// The stage `classified`: the kind of the document from the lines the stage `text` stored, with
    /// the signals it rests on.
    fn classify(&self, kill: Kill<'_>) -> Result<Stage, Stopped> {
        self.in_transaction("intake.classify", kill, |tx, _| {
            if let Some(id) = jobs::document_of(tx, self.job.id)? {
                let found = self.kind_of(tx, id)?;
                documents::set_kind(tx, id, found.kind, &found.signals)?;
            }
            jobs::set_stage(tx, self.job.id, Stage::Classified, Timestamp::now())
        })?;
        stopped_after_commit(kill)?;
        Ok(Stage::Classified)
    }

    fn kind_of(&self, conn: &Connection, id: i64) -> rusqlite::Result<Classified> {
        let lines = documents::lines_of(conn, id)?;
        // A CSV statement is known by its layout, a table has no sentences to count.
        let by_text = if layout_b::looks_like(&lines.join("\n")) {
            Classified {
                kind: Kind::Statement,
                signals: vec!["umsatzanzeige"],
            }
        } else {
            kinds::classify(lines.iter().map(String::as_str))
        };
        let from_mail = self.job.source == Source::Mail;
        if from_mail && is_paypal_payment(conn, id)? {
            return Ok(Classified {
                kind: Kind::Receipt,
                signals: vec!["paypal"],
            });
        }
        if from_mail
            && matches!(by_text.kind, Kind::Other | Kind::Unknown)
            && let Some(kind) = crate::mail::reader::hint_for(conn, &self.job.path)?
        {
            return Ok(Classified {
                kind,
                signals: vec![crate::mail::reader::HINT_SIGNAL],
            });
        }
        Ok(by_text)
    }

    /// The stage `read`: the readers that fit the kind fill `field_values`.
    fn read_values(&self, kill: Kill<'_>) -> Result<Stage, Stopped> {
        self.in_transaction("intake.read", kill, |tx, _| {
            if let Some(id) = jobs::document_of(tx, self.job.id)? {
                let kind = documents::kind_of(tx, id)?;
                readers::read_document(tx, id, kind, Timestamp::now())?;
            }
            jobs::set_stage(tx, self.job.id, Stage::Read, Timestamp::now())
        })?;
        stopped_after_commit(kill)?;
        Ok(Stage::Read)
    }

    fn advance(&self, stage: Stage, kill: Kill<'_>) -> Result<Stage, Stopped> {
        let next = stage.next();
        self.with_archive(|ready| {
            jobs::set_stage(ready.connection(), self.job.id, next, Timestamp::now())
        })?;
        if kill(Point::Advanced) {
            return Err(Stopped::Killed);
        }
        Ok(next)
    }

    /// The stage after `read`: the local model reads the fields code left empty, from the text, and a
    /// scan or a decisive value still missing from the page image. Asking runs beside the
    /// database. Without an answer the job waits in the stage `model` with the reason and is asked
    /// again later. A document without anything to ask, or an app without a model, goes on at once.
    fn read_by_model(&self, kill: Kill<'_>) -> Result<Stage, Stopped> {
        let asked = self.asked()?;
        let without_model = self.reads_without_model()?;
        let (Some(model), Some(asked), false) = (self.model, asked, without_model) else {
            return self.advance(Stage::Read, kill);
        };
        let from_text = match ask_text(model, &asked) {
            Ok(read) => read,
            Err(waiting) => return self.hold_for_model(&waiting),
        };
        let from_image = match self.ask_image(model, &asked, from_text.as_ref()) {
            Ok(read) => read,
            Err(waiting) => return self.hold_for_model(&waiting),
        };
        if kill(Point::Prepared) {
            return Err(Stopped::Killed);
        }
        self.in_transaction("intake.model", kill, |tx, _| {
            let now = Timestamp::now();
            let name = model.name();
            if let Some(read) = &from_text {
                read.save(tx, asked.id, &name, now)?;
            }
            if let Some(read) = &from_image {
                if let Some(kind) = read.kind {
                    documents::set_kind(tx, asked.id, kind, &["image"])?;
                }
                read.save(tx, asked.id, &name, now)?;
            }
            jobs::set_stage(tx, self.job.id, Stage::Checked, now)
        })?;
        stopped_after_commit(kill)?;
        Ok(Stage::Checked)
    }

    fn asked(&self) -> Result<Option<Asked>, Stopped> {
        self.with_archive(|ready| {
            let Some(id) = jobs::document_of(ready.connection(), self.job.id)? else {
                return Ok(None);
            };
            let root = documents::archive_root(ready.path());
            asked_of(ready.connection(), &root, id).map(Some)
        })
    }

    /// "Ohne Modell lesen": the document goes on as if there were no model, so a decisive value without its second
    /// reader becomes a question in "Prüfen" and nothing is filed on less proof.
    fn reads_without_model(&self) -> Result<bool, Stopped> {
        self.with_archive(|ready| readers::model::without_model(ready.connection()))
    }

    /// What the model read from the page images of a scan, or of a document whose text left a decisive value open.
    /// `None` where no image is asked about.
    fn ask_image(
        &self,
        model: &dyn LocalModel,
        asked: &Asked,
        from_text: Option<&readers::model::Read>,
    ) -> Result<Option<readers::image::Read>, ModelError> {
        let mut found = asked.found.clone();
        found.extend(
            from_text
                .iter()
                .flat_map(|read| read.values.iter().map(|value| value.field.to_owned())),
        );
        let lacking = readers::image::missing_decisive(asked.kind, &found);
        let pictured = !matches!(asked.stored, Some((_, FileType::Mail)));
        if !pictured || (!asked.scan && lacking.is_empty()) {
            return Ok(None);
        }
        let pngs = match (&asked.stored, self.pdfium) {
            // A file that cannot be read has no page to show.
            (Some((path, file_type)), Some(pdfium)) => fs::read(path)
                .map(|bytes| {
                    readers::image::pages_of(pdfium, &bytes, *file_type, readers::image::WIDTH)
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let kind = (!asked.scan || asked.owner_kind).then_some(asked.kind);
        let read = kept_or_waiting(
            readers::image::ask(model, kind, &lacking, &pngs),
            |finding| readers::image::Read {
                findings: vec![finding],
                ..readers::image::Read::default()
            },
        )?;
        Ok(Some(read))
    }

    /// Holds the job in the stage `model` with the German reason why the model gave no answer.
    fn hold_for_model(&self, waiting: &ModelError) -> Result<Stage, Stopped> {
        self.with_archive(|ready| {
            jobs::hold_for_model(
                ready.connection(),
                self.job.id,
                &waiting.to_string(),
                Timestamp::now(),
            )
        })?;
        Ok(Stage::Model)
    }

    /// The stage `checked`: the checks decide whether the document is filed by itself or waits for the owner with
    /// its reasons.
    fn check(&self, kill: Kill<'_>) -> Result<Stage, Stopped> {
        let next = self.in_transaction("intake.check", kill, |tx, _| {
            let next = match jobs::document_of(tx, self.job.id)? {
                Some(id) if !crate::checks::decide(tx, id, Timestamp::now())?.filed() => {
                    Stage::Waiting
                }
                _ => Stage::Filed,
            };
            jobs::set_stage(tx, self.job.id, next, Timestamp::now())?;
            Ok(next)
        })?;
        stopped_after_commit(kill)?;
        Ok(next)
    }
}

/// A mail of PayPal that tells a whole payment is a receipt by code.
fn is_paypal_payment(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    let lines = readers::lines_of(conn, id)?;
    Ok(readers::paypal::read_payment(&lines).is_some_and(|payment| payment.complete()))
}

fn asked_of(conn: &Connection, root: &std::path::Path, id: i64) -> rusqlite::Result<Asked> {
    let (kind, state, signals): (String, Option<String>, Option<String>) = conn.query_row(
        "SELECT kind, text_state, kind_signals FROM documents WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let kind = Kind::from_code(&kind);
    let found: Vec<String> = conn
        .prepare("SELECT DISTINCT field FROM field_values WHERE document_id = ?1 AND reader NOT LIKE 'model:%' AND reader NOT LIKE 'image:%'")?
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // A payslip whose code values add up needs no model: the sum is its second reader.
    let proved = kind == Kind::Payslip && crate::checks::payslip_adds_up_by_code(conn, id)?;
    let fields: Vec<readers::model::Field> = readers::model::fields_of(kind)
        .iter()
        .copied()
        .filter(|_| !proved)
        // The decisive values are asked even when code found them: two independent readers.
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

/// What the model read from the text, `None` where the text has nothing to ask.
fn ask_text(
    model: &dyn LocalModel,
    asked: &Asked,
) -> Result<Option<readers::model::Read>, ModelError> {
    if asked.scan || asked.fields.is_empty() || asked.lines.is_empty() {
        return Ok(None);
    }
    let answer = readers::model::ask(model, asked.kind, &asked.fields, &asked.lines);
    let read = kept_or_waiting(answer, |finding| readers::model::Read {
        values: Vec::new(),
        findings: vec![finding],
    })?;
    Ok(Some(read))
}

/// An answer of the model as the job keeps it. An error that is worth a wait is handed on, so the job waits for the
/// model. Any other error is kept as a finding of the whole answer, built into a read by `spoiled`.
fn kept_or_waiting<T>(
    answer: Result<T, ModelError>,
    spoiled: impl FnOnce(readers::model::Finding) -> T,
) -> Result<T, ModelError> {
    match answer {
        Err(error) if error.should_wait() => Err(error),
        Err(error) => Ok(spoiled(readers::model::Finding {
            field: "",
            detail: error.to_string(),
        })),
        Ok(read) => Ok(read),
    }
}
