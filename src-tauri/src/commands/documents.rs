//! Commands of the document store (#04) and the intake queue (#05). The window never sends a
//! path: the core asks the system dialog itself or receives the dropped paths from the window event.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

use super::CommandError;
use crate::archive::Opened;
use crate::documents::{self, Source};
use crate::intake::{Intake, jobs};
use crate::previews;

/// What the dialog offers. A CSV is taken only when it reads as a statement (#21).
const EXTENSIONS: &[&str] = &["pdf", "png", "jpg", "jpeg", "webp", "csv"];

/// Files are dragged over the window (`over`), or left it or were dropped (#72): the window shows "Hier ablegen".
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Event)]
pub struct DropHover {
    pub over: bool,
}

/// What a drop put into the queue (#72), for the line after it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Event)]
pub struct Dropped {
    pub files: u32,
}

/// Sent whenever the queue changed: jobs were added, one moved on, or the pause was switched.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Event)]
pub struct IntakeChanged;

/// How many files an import put into the queue.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Queued {
    pub files: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobRow {
    pub id: u32,
    pub name: String,
    /// The stage as its code: queued, stored, text, classified, read, model, checked, failed.
    pub stage: String,
    /// Why a failed file was not taken, or why a job waits for the model, as a German sentence.
    pub error: Option<String>,
}

/// What the window shows under "Eingang".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntakeOverview {
    pub paused: bool,
    pub open: u32,
    /// The oldest open jobs, at most 50.
    pub running: Vec<JobRow>,
    pub failed: Vec<JobRow>,
    /// New documents of the last 24 hours.
    pub added_today: u32,
    /// Said once when PDFium is not bound, so the refused PDFs have their cause in one place (#82).
    pub pdf_missing: Option<String>,
    /// The open jobs that wait for the model, apart from those being read (#76).
    pub waiting_for_model: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRow {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub file_type: String,
    pub pages: Option<u32>,
    /// UTC, ISO 8601.
    pub imported_at: String,
    /// text, scan or image, null while the intake has not read it.
    pub text_state: Option<String>,
    /// open (not checked yet), filed or waiting (#16).
    pub state: String,
    /// The name of the file as it came in, which the preview keeps beside the name (#18).
    pub original_name: String,
    /// Whether the owner typed the name.
    pub name_by_owner: bool,
    /// Why the downloads folder took it (#28), null for every other way in.
    pub arrival: Option<String>,
    /// The other document of a pair of an invoice and its PayPal receipt (#32).
    pub paired: Option<PairedDocument>,
    /// The day of the document, ISO: the date of an invoice or a paper, the last day of a statement, the first of the
    /// month of a payslip (#62, #120).
    pub day: Option<String>,
    /// Its amount in cents, the gross or the netto, for sorting by amount.
    pub cents: Option<i32>,
    /// Who sent it and its number, for the quick search.
    pub sender: Option<String>,
    pub number: Option<String>,
    /// Of a filed invoice (#63): "paid", "open" or "overdue", "credited" for a credit note whose money came in
    /// (#167), null when no booking is to be expected.
    pub payment: Option<String>,
    /// The day paid, or the day due, ISO.
    pub payment_day: Option<String>,
    /// The person who paid the invoice for the owner (#166), with `payment` "paid".
    pub paid_by: Option<String>,
    /// What the owner transferred to that person for it, "250,00 €".
    pub own_share: Option<String>,
    /// Whether the owner said an account without statements paid it (#167), with `payment` "paid".
    pub paid_outside: bool,
}

/// A document found by the search of Dokumente (#62), with the line of a page that matched.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub document: u32,
    pub page: Option<u32>,
    pub line: Option<String>,
}

/// The search of Dokumente: by name, sender, number, amount and the text of the pages.
#[tauri::command(async)]
#[specta::specta]
pub fn search_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    text: String,
) -> Result<Vec<SearchHit>, CommandError> {
    super::read(&reading, &archive, |conn| {
        crate::search::documents(conn, &text, crate::search::MAX_DOCUMENTS)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|hit| {
                Ok(SearchHit {
                    document: u32::try_from(hit.document).map_err(|_| CommandError::internal())?,
                    page: hit.page,
                    line: hit.line,
                })
            })
            .collect()
    })
}

/// The day, amount, sender and number of every document in one query: the owner's value first, else the first read.
fn row_facts(
    conn: &rusqlite::Connection,
) -> Result<std::collections::HashMap<(i64, String), String>, CommandError> {
    let mut facts = std::collections::HashMap::new();
    let rows: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT document_id, field, value FROM field_values
             WHERE field IN ('sender', 'employer', 'invoice_number', 'invoice_date', 'date', 'period_to', 'period', 'gross', 'netto')
             ORDER BY reader = 'owner' DESC, id",
        )
        .and_then(|mut statement| {
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<_>>()
        })
        .map_err(|_| CommandError::internal())?;
    for (document, field, value) in rows {
        facts.entry((document, field)).or_insert(value);
    }
    Ok(facts)
}

/// The invoice of a PayPal receipt, or the PayPal receipt of an invoice.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairedDocument {
    pub document: u32,
    pub name: String,
    /// Whether the other document is the invoice, this one its receipt.
    pub invoice: bool,
}

/// One result of a check, as "Warum?" shows it.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CheckRow {
    /// The stable id, for example `check:agree`.
    pub check: String,
    pub field: Option<String>,
    pub passed: bool,
    /// The German sentence of the result.
    pub detail: Option<String>,
}

/// The checks of a document and the decision that filed it.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChecks {
    pub state: String,
    /// The rule that filed it, null when it waits or was never checked.
    pub rule: Option<String>,
    /// UTC, ISO 8601.
    pub decided_at: Option<String>,
    /// The failed checks first.
    pub checks: Vec<CheckRow>,
}

fn enqueue(intake: &Intake, paths: &[PathBuf], source: Source) -> Result<Queued, CommandError> {
    if paths.is_empty() {
        return Ok(Queued { files: 0 });
    }
    intake
        .enqueue(paths, source)
        .map(|files| Queued { files })
        .map_err(|_| CommandError::archive_not_ready())
}

/// Puts dropped files into the queue. Called by the window event, not by the window.
pub fn enqueue_dropped(intake: &Intake, paths: &[PathBuf]) -> u32 {
    match enqueue(intake, paths, Source::Drop) {
        Ok(queued) => queued.files,
        Err(_) => {
            crate::log::problem("Gezogene Dateien konnten nicht in den Eingang");
            0
        }
    }
}

/// Asks for files in the dialog of the system and puts them into the queue.
#[tauri::command]
#[specta::specta]
pub async fn import_files(
    app: AppHandle,
    intake: State<'_, Arc<Intake>>,
) -> Result<Queued, CommandError> {
    let picked = app
        .dialog()
        .file()
        .set_title("Dokumente importieren")
        .add_filter("Dokumente", EXTENSIONS)
        .blocking_pick_files();
    let paths: Vec<PathBuf> = picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|file| file.into_path().ok())
        .collect();
    enqueue(&intake, &paths, Source::Dialog)
}

/// Asks for a folder in the dialog of the system and puts everything in it into the queue.
#[tauri::command]
#[specta::specta]
pub async fn import_folder(
    app: AppHandle,
    intake: State<'_, Arc<Intake>>,
) -> Result<Queued, CommandError> {
    let picked = app
        .dialog()
        .file()
        .set_title("Ordner importieren")
        .blocking_pick_folder();
    let paths: Vec<PathBuf> = picked
        .and_then(|folder| folder.into_path().ok())
        .into_iter()
        .collect();
    enqueue(&intake, &paths, Source::Dialog)
}

fn job_row(job: jobs::ListedJob) -> Result<JobRow, CommandError> {
    Ok(JobRow {
        id: u32::try_from(job.id).map_err(|_| CommandError::internal())?,
        name: job.name,
        stage: job.stage.code().to_owned(),
        error: job.error,
    })
}

/// The state of the queue for "Eingang".
#[tauri::command(async)]
#[specta::specta]
pub fn intake_overview(intake: State<'_, Arc<Intake>>) -> Result<IntakeOverview, CommandError> {
    let guard = crate::archive::lock(intake.archive());
    let Opened::Ready(ready) = &*guard else {
        return Err(CommandError::archive_not_ready());
    };
    let conn = ready.connection();
    let database = |_| CommandError::internal();
    let day_ago = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24);
    Ok(IntakeOverview {
        paused: intake.is_paused(),
        open: jobs::count_open(conn).map_err(database)?,
        running: jobs::listed_open(conn, 50)
            .map_err(database)?
            .into_iter()
            .map(job_row)
            .collect::<Result<_, _>>()?,
        failed: jobs::listed_failed(conn, 200)
            .map_err(database)?
            .into_iter()
            .map(job_row)
            .collect::<Result<_, _>>()?,
        added_today: jobs::count_added_since(conn, day_ago).map_err(database)?,
        pdf_missing: crate::pdf::engine()
            .is_err()
            .then(|| crate::pdf::MISSING_LINE.to_owned()),
        waiting_for_model: jobs::count_waiting_for_model(conn).map_err(database)?,
    })
}

/// Pauses the queue or lets it go on. A running job finishes its stage and keeps it.
#[tauri::command(async)]
#[specta::specta]
pub fn set_intake_paused(intake: State<'_, Arc<Intake>>, paused: bool) {
    intake.set_paused(paused);
}

/// Takes the failed files off the list under "Eingang".
#[tauri::command(async)]
#[specta::specta]
pub fn dismiss_failed(intake: State<'_, Arc<Intake>>) -> Result<(), CommandError> {
    {
        let guard = crate::archive::lock(intake.archive());
        let Opened::Ready(ready) = &*guard else {
            return Err(CommandError::archive_not_ready());
        };
        jobs::dismiss_failed(ready.connection()).map_err(|_| CommandError::internal())?;
    }
    intake.set_paused(intake.is_paused());
    Ok(())
}

/// The text of a mail kept as its text (#31), for the preview: its head and text, without the mark.
#[tauri::command(async)]
#[specta::specta]
pub fn mail_text(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<String, CommandError> {
    let original = {
        let opened = crate::archive::lock(&archive);
        let Opened::Ready(ready) = &*opened else {
            return Err(CommandError::archive_not_ready());
        };
        let root = documents::archive_root(ready.path());
        match documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(|_| CommandError::internal())?
        {
            Some((path, documents::FileType::Mail)) => path,
            _ => return Err(CommandError::not_found()),
        }
    };
    let bytes = std::fs::read(original).map_err(|_| CommandError::not_found())?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.lines().skip(1).collect::<Vec<_>>().join("\n"))
}

/// A page of a document as an image for the window: the path of the cached PNG for the asset protocol, or a data URL
/// when the cache could not be written. The width is rounded up to one of `previews::WIDTHS` (160 to 2560 px).
#[tauri::command(async)]
#[specta::specta]
pub fn page_image(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    page: u32,
    width: u32,
) -> Result<String, CommandError> {
    use base64::Engine;
    let (original, file_type, cache) = {
        let opened = crate::archive::lock(&archive);
        let Opened::Ready(ready) = &*opened else {
            return Err(CommandError::archive_not_ready());
        };
        let root = documents::archive_root(ready.path());
        let stored = documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(|_| CommandError::internal())?
            .ok_or_else(CommandError::not_found)?;
        (stored.0, stored.1, previews::folder_of(ready.path()))
    };
    let asked = previews::AskedPage {
        original: &original,
        page,
        width,
    };
    let png = previews::page_png(&cache, asked, file_type, crate::pdf::engine().ok())
        .map_err(|_| CommandError::not_found())?;
    // The window loads the cached file through the asset protocol, so no image travels as base64 inside JSON (#60).
    // Only a page whose cache could not be written comes as data.
    match previews::cached_path(&cache, asked).filter(|path| path.is_file()) {
        Some(path) => Ok(path.to_string_lossy().into_owned()),
        None => Ok(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        )),
    }
}

/// A document as Start names it.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FiledDocument {
    pub id: u32,
    pub name: String,
}

/// What Start and the empty "Prüfen" show of the filed documents: their count and the newest since a day, without the
/// whole list of Dokumente (#60).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FiledSummary {
    pub filed: u32,
    /// Filed and imported since the day asked for, newest first, at most 20.
    pub recent: Vec<FiledDocument>,
}

#[tauri::command(async)]
#[specta::specta]
pub fn filed_summary(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    since: String,
) -> Result<FiledSummary, CommandError> {
    super::read(&reading, &archive, |conn| filed_of(conn, &since))
}

pub fn filed_of(conn: &rusqlite::Connection, since: &str) -> Result<FiledSummary, CommandError> {
    let filed: u32 = conn
        .query_row(
            "SELECT count(*) FROM documents WHERE state = 'filed'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| CommandError::internal())?;
    let recent = conn
        .prepare(
            "SELECT id, coalesce(name, original_name) FROM documents WHERE state = 'filed' AND imported_at >= ?1
             ORDER BY imported_at DESC, id DESC LIMIT 20",
        )
        .and_then(|mut statement| {
            statement
                .query_map([since], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .map_err(|_| CommandError::internal())?
        .into_iter()
        .map(|(id, name)| {
            Ok(FiledDocument {
                id: u32::try_from(id).map_err(|_| CommandError::internal())?,
                name,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    Ok(FiledSummary { filed, recent })
}

/// How many invoices are overdue (#63), for the step of Start.
#[tauri::command(async)]
#[specta::specta]
pub fn overdue_invoices(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<u32, CommandError> {
    super::read(&reading, &archive, |conn| {
        crate::invoices::overdue(conn, super::recurring::today())
            .map_err(|_| CommandError::internal())
    })
}

/// The documents of the archive, newest first.
#[tauri::command(async)]
#[specta::specta]
pub fn list_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<DocumentRow>, CommandError> {
    match super::read(&reading, &archive, document_rows) {
        Err(error) if error.kind == super::ErrorKind::ArchiveNotReady => Ok(Vec::new()),
        other => other,
    }
}

/// The rows of Dokumente, each with its pair (#32). Measured on the owner's archive (#46).
pub fn document_rows(conn: &rusqlite::Connection) -> Result<Vec<DocumentRow>, CommandError> {
    let rows = documents::list(conn).map_err(|_| CommandError::internal())?;
    let names: std::collections::HashMap<i64, String> =
        rows.iter().map(|row| (row.id, row.name.clone())).collect();
    let pairs = crate::payments::pairs(conn).map_err(|_| CommandError::internal())?;
    let facts = row_facts(conn)?;
    let fact = |document: i64, field: &str| facts.get(&(document, field.to_owned())).cloned();
    let payments = crate::invoices::payments(conn, super::recurring::today())
        .map_err(|_| CommandError::internal())?;
    rows.into_iter()
        .map(|row| {
            let payment = payments.get(&row.id);
            let paired = pairs.get(&row.id).copied().and_then(|(other, is_receipt)| {
                Some(PairedDocument {
                    document: u32::try_from(other).ok()?,
                    name: names.get(&other)?.clone(),
                    invoice: is_receipt,
                })
            });
            Ok(DocumentRow {
                id: u32::try_from(row.id).map_err(|_| CommandError::internal())?,
                name: row.name,
                kind: row.kind,
                file_type: row.file_type,
                pages: row.pages.and_then(|pages| u32::try_from(pages).ok()),
                imported_at: row.imported_at,
                text_state: row.text_state,
                state: row.state,
                original_name: row.original_name,
                name_by_owner: row.name_by_owner,
                arrival: row.arrival,
                paired,
                // The date the name carries (`naming::filling`), so the row and its name agree (#120).
                day: fact(row.id, "invoice_date")
                    .or_else(|| fact(row.id, "date"))
                    .or_else(|| fact(row.id, "period_to"))
                    .or_else(|| fact(row.id, "period").map(|month| format!("{month}-01"))),
                cents: fact(row.id, "gross")
                    .or_else(|| fact(row.id, "netto"))
                    .and_then(|cents| cents.parse::<i64>().ok())
                    .and_then(|cents| i32::try_from(cents).ok()),
                sender: fact(row.id, "sender").or_else(|| fact(row.id, "employer")),
                number: fact(row.id, "invoice_number"),
                payment: payment
                    .and_then(|payment| payment.code())
                    .map(str::to_owned),
                payment_day: payment
                    .and_then(crate::invoices::Payment::day)
                    .map(|day| day.to_string()),
                paid_by: payment
                    .and_then(crate::invoices::Payment::payer)
                    .map(|(name, _)| name.to_owned()),
                own_share: payment
                    .and_then(crate::invoices::Payment::payer)
                    .map(|(_, share)| crate::money::Cents::new(share).to_string()),
                paid_outside: payment.is_some_and(crate::invoices::Payment::outside),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_gets_the_count_and_the_newest_filed_without_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let crate::archive::Opened::Ready(ready) = crate::archive::open(
            &dir.path().join(crate::archive::FILE_NAME),
            crate::testing::t0(),
        )
        .unwrap() else {
            panic!("not ready")
        };
        let conn = ready.connection();
        for (number, state, day) in [
            (1, "filed", "2026-11-01"),
            (2, "filed", "2026-11-25"),
            (3, "waiting", "2026-11-26"),
            (4, "filed", "2026-11-27"),
        ] {
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
                 VALUES (?1, 'pdf', 'invoice', ?2, 1, 'dialog', ?3, ?4)",
                rusqlite::params![format!("{number:064x}"), format!("d{number}.pdf"), day, state],
            )
            .unwrap();
        }
        let summary = filed_of(conn, "2026-11-20").unwrap();
        assert_eq!(summary.filed, 3);
        assert_eq!(
            summary
                .recent
                .iter()
                .map(|one| one.name.as_str())
                .collect::<Vec<_>>(),
            ["d4.pdf", "d2.pdf"]
        );
    }

    #[test]
    fn a_row_carries_the_date_its_name_carries_never_the_day_it_came() {
        let dir = tempfile::tempdir().unwrap();
        let crate::archive::Opened::Ready(ready) = crate::archive::open(
            &dir.path().join(crate::archive::FILE_NAME),
            crate::testing::t0(),
        )
        .unwrap() else {
            panic!("not ready")
        };
        let conn = ready.connection();
        for (number, kind, field, value) in [
            (1, "invoice", "invoice_date", "2026-03-02"),
            (2, "statement", "period_to", "2025-02-28"),
            (3, "notice", "date", "2025-07-14"),
            (4, "payslip", "period", "2026-01"),
            (5, "other", "", ""),
        ] {
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
                 VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', '2026-12-01T08:00:00Z', 'filed')",
                rusqlite::params![format!("{number:064x}"), kind, format!("d{number}.pdf")],
            )
            .unwrap();
            if !field.is_empty() {
                conn.execute(
                    "INSERT INTO field_values (document_id, field, printed, value, reader, read_at)
                     VALUES (?1, ?2, ?3, ?3, 'code:1', '2026-12-01T08:00:00Z')",
                    rusqlite::params![number, field, value],
                )
                .unwrap();
            }
        }
        let mut days: Vec<(String, Option<String>)> = document_rows(conn)
            .unwrap()
            .into_iter()
            .map(|row| (row.original_name, row.day))
            .collect();
        days.sort();
        assert_eq!(
            days,
            [
                ("d1.pdf".to_owned(), Some("2026-03-02".to_owned())),
                ("d2.pdf".to_owned(), Some("2025-02-28".to_owned())),
                ("d3.pdf".to_owned(), Some("2025-07-14".to_owned())),
                ("d4.pdf".to_owned(), Some("2026-01-01".to_owned())),
                ("d5.pdf".to_owned(), None),
            ]
        );
    }

    #[test]
    fn nothing_is_queued_into_an_archive_that_is_not_ready() {
        let archive = Arc::new(Mutex::new(Opened::Damaged {
            snapshots: Vec::new(),
        }));
        let intake = Intake::new(archive, Box::new(|| {}));
        let error = enqueue(&intake, &[PathBuf::from("egal.pdf")], Source::Drop).unwrap_err();
        assert!(error.message.contains("nicht bereit"));
    }

    #[test]
    fn an_empty_pick_queues_nothing() {
        let archive = Arc::new(Mutex::new(Opened::Damaged {
            snapshots: Vec::new(),
        }));
        let intake = Intake::new(archive, Box::new(|| {}));
        assert_eq!(
            enqueue(&intake, &[], Source::Dialog).unwrap(),
            Queued { files: 0 }
        );
    }
}

fn checks_of(conn: &rusqlite::Connection, document: i64) -> Result<DocumentChecks, CommandError> {
    let shown = crate::checks::shown(conn, document).map_err(|error| match error {
        rusqlite::Error::QueryReturnedNoRows => CommandError::not_found(),
        _ => CommandError::internal(),
    })?;
    Ok(DocumentChecks {
        state: shown.state,
        rule: shown.rule,
        decided_at: shown.decided_at,
        checks: shown
            .outcomes
            .into_iter()
            .map(|(check, field, passed, detail)| CheckRow {
                check,
                field,
                passed,
                detail,
            })
            .collect(),
    })
}

/// The checks of a document for "Warum?" (#16).
#[tauri::command(async)]
#[specta::specta]
pub fn document_checks(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentChecks, CommandError> {
    let opened = crate::archive::lock(&archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    checks_of(ready.connection(), i64::from(document))
}

/// "Rückgängig": the document that was filed by itself waits for the owner again.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_filing(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentChecks, CommandError> {
    let opened = crate::archive::lock(&archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    crate::checks::undo(
        ready.connection(),
        i64::from(document),
        jiff::Timestamp::now(),
    )
    .map_err(|_| CommandError::internal())?;
    checks_of(ready.connection(), i64::from(document))
}

/// A hit of the quick search (#80): what it is called, one line beside it, and its number.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuickHit {
    pub id: u32,
    pub name: String,
    pub detail: Option<String>,
}

/// The hits of the quick search, at most 20 per group.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuickHits {
    pub documents: Vec<QuickHit>,
    pub accounts: Vec<QuickHit>,
    pub parties: Vec<QuickHit>,
    pub bookings: Vec<QuickHit>,
}

fn quick_hits(found: Vec<crate::search::quick::Named>) -> Result<Vec<QuickHit>, CommandError> {
    found
        .into_iter()
        .map(|hit| {
            Ok(QuickHit {
                id: u32::try_from(hit.id).map_err(|_| CommandError::internal())?,
                name: hit.name,
                detail: hit.detail,
            })
        })
        .collect()
}

/// The quick search asks the core (#80): the folded text of new bookings is kept first on the writing connection, then
/// the search runs on the reading one.
#[tauri::command(async)]
#[specta::specta]
pub fn quick_search(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    text: String,
) -> Result<QuickHits, CommandError> {
    {
        let opened = crate::archive::lock(&archive);
        if let Opened::Ready(ready) = &*opened
            && crate::search::quick::fill(ready.connection()).is_err()
        {
            crate::log::problem("Der Text neuer Buchungen ließ sich für die Suche nicht merken");
        }
    }
    super::read(&reading, &archive, |conn| {
        let found =
            crate::search::quick::search(conn, &text).map_err(|_| CommandError::internal())?;
        Ok(QuickHits {
            documents: quick_hits(found.documents)?,
            accounts: quick_hits(found.accounts)?,
            parties: quick_hits(found.parties)?,
            bookings: quick_hits(found.bookings)?,
        })
    })
}
