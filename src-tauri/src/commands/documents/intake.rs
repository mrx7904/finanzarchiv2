//! The intake queue: importing through the dialog of the system or a drop, its state for "Eingang" and its pause.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

use crate::commands::ErrorKind;
use crate::commands::OrInternal;
use crate::commands::{CommandError, with_ready};
use crate::documents::Source;
use crate::intake::jobs::{self, Stage};
use crate::intake::{Intake, IntakeError};

/// What the dialog offers. A CSV is taken only when it reads as a statement.
const EXTENSIONS: &[&str] = &["pdf", "png", "jpg", "jpeg", "webp", "csv"];
const QUEUE_NOT_WRITTEN: &str =
    "Die Dateien ließen sich nicht in den Eingang legen. Bitte starte Finanzarchiv neu.";

const MAX_RUNNING_SHOWN: u32 = 50;
const MAX_FAILED_SHOWN: u32 = 200;

/// Files are dragged over the window (`over`), or left it or were dropped: the window shows "Hier ablegen".
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Event)]
pub struct DropHover {
    pub over: bool,
}

/// What a drop put into the queue, for the line after it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Event)]
pub struct Dropped {
    pub files: u32,
}

/// Sent whenever the queue changed: jobs were added, one moved on, or the pause was switched.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Event)]
pub struct IntakeChanged;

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
    pub stage: Stage,
    /// Why a failed file was not taken, or why a job waits for the model, as a German sentence.
    pub error: Option<String>,
}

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
    /// Said once when PDFium is not bound, so the refused PDFs have their cause in one place.
    pub pdf_missing: Option<String>,
    /// The open jobs that wait for the model, apart from those being read.
    pub waiting_for_model: u32,
    /// The open jobs being read: those that wait for the model are not.
    pub reading: u32,
}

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

/// Everything in the folder the owner picks goes into the queue.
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

#[tauri::command(async)]
#[specta::specta]
pub fn intake_overview(intake: State<'_, Arc<Intake>>) -> Result<IntakeOverview, CommandError> {
    with_ready(intake.archive(), |conn| {
        let day_ago = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24);
        Ok(IntakeOverview {
            paused: intake.is_paused(),
            open: jobs::count_open(conn).or_internal()?,
            running: jobs::listed_open(conn, MAX_RUNNING_SHOWN)
                .or_internal()?
                .into_iter()
                .map(job_row)
                .collect::<Result<_, _>>()?,
            failed: jobs::listed_failed(conn, MAX_FAILED_SHOWN)
                .or_internal()?
                .into_iter()
                .map(job_row)
                .collect::<Result<_, _>>()?,
            added_today: jobs::count_added_since(conn, day_ago).or_internal()?,
            pdf_missing: crate::pdf::engine()
                .is_err()
                .then(|| crate::pdf::MISSING_LINE.to_owned()),
            waiting_for_model: jobs::count_waiting_for_model(conn).or_internal()?,
            reading: jobs::count_busy(conn).or_internal()?,
        })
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
    with_ready(intake.archive(), |conn| {
        jobs::dismiss_failed(conn).map_err(|_| CommandError::internal())
    })?;
    intake.set_paused(intake.is_paused());
    Ok(())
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

pub(super) fn enqueue(
    intake: &Intake,
    paths: &[PathBuf],
    source: Source,
) -> Result<Queued, CommandError> {
    if paths.is_empty() {
        return Ok(Queued { files: 0 });
    }
    intake
        .enqueue(paths, source)
        .map(|files| Queued { files })
        .map_err(|error| match error {
            IntakeError::NotReady => CommandError::archive_not_ready(),
            IntakeError::Queue => queue_not_written(),
        })
}

/// The archive is open, but the jobs of the files could not be written: the owner reads what failed, the log has
/// the cause and its place.
#[track_caller]
fn queue_not_written() -> CommandError {
    crate::log::problem_of(
        "Dateien ließen sich nicht in den Eingang legen",
        "Datenbank",
    );
    CommandError {
        kind: ErrorKind::Internal,
        message: QUEUE_NOT_WRITTEN.into(),
    }
}

fn job_row(job: jobs::ListedJob) -> Result<JobRow, CommandError> {
    Ok(JobRow {
        id: u32::try_from(job.id).map_err(|_| CommandError::internal())?,
        name: job.name,
        stage: job.stage,
        error: job.error,
    })
}
