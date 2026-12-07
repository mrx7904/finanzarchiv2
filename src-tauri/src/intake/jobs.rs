//! The jobs of the intake queue in the database. Every function runs on the connection
//! of the archive, the worker decides when.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use crate::documents::{self, Outcome, Source};

pub const WORKERS_SETTING: &str = "intake.workers";
/// Measured, see knowledge/decision-intake.md.
pub const DEFAULT_WORKERS: usize = 2;
/// The most workers the owner can set in Einstellungen.
pub const MOST_WORKERS: usize = 4;
const ENDED_STAGES_IN_SQL: &str = "('filed', 'waiting', 'failed')";
const JOB_COLUMNS: &str = "id, source, path, name, stage, document_id";

/// The fixed stages of a job, in order. `Queued` waits for the store, `Filed`, `Waiting` and
/// `Failed` end a job. `Model` holds a job while the local model does not answer. Stored as its code, and sent to
/// the window as that code: `serde` writes each case in lower case, which is the code.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, specta::Type,
)]
#[serde(rename_all = "lowercase", rename = "JobStage")]
pub enum Stage {
    Queued,
    Stored,
    Text,
    Classified,
    Read,
    Model,
    Checked,
    Filed,
    Waiting,
    Failed,
}

impl Stage {
    const ALL: [Self; 10] = [
        Self::Queued,
        Self::Stored,
        Self::Text,
        Self::Classified,
        Self::Read,
        Self::Model,
        Self::Checked,
        Self::Filed,
        Self::Waiting,
        Self::Failed,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Stored => "stored",
            Self::Text => "text",
            Self::Classified => "classified",
            Self::Read => "read",
            Self::Model => "model",
            Self::Checked => "checked",
            Self::Filed => "filed",
            Self::Waiting => "waiting",
            Self::Failed => "failed",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|stage| stage.code() == code)
    }

    pub fn is_final(self) -> bool {
        matches!(self, Self::Filed | Self::Waiting | Self::Failed)
    }

    pub fn next(self) -> Self {
        match self {
            Self::Queued => Self::Stored,
            Self::Stored => Self::Text,
            Self::Text => Self::Classified,
            Self::Classified => Self::Read,
            Self::Read | Self::Model => Self::Checked,
            Self::Checked | Self::Filed => Self::Filed,
            Self::Waiting => Self::Waiting,
            Self::Failed => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: i64,
    pub source: Source,
    pub path: PathBuf,
    pub name: String,
    pub stage: Stage,
    /// The document the job stored, once it did.
    pub document: Option<i64>,
}

/// One job per file below the paths, folders walked through, system files left out.
pub fn enqueue(
    conn: &Connection,
    paths: &[PathBuf],
    source: Source,
    now: Timestamp,
) -> rusqlite::Result<u32> {
    let files: Vec<PathBuf> = documents::expand(paths)
        .into_iter()
        .filter(|path| !documents::is_hidden(path))
        .collect();
    // A savepoint, so a watched folder can write the jobs with its marks in one change.
    documents::in_savepoint(conn, || {
        let mut insert = conn.prepare(
            "INSERT INTO intake_jobs (source, path, name, stage, created_at, updated_at) VALUES (?1, ?2, ?3, 'queued', ?4, ?4)",
        )?;
        for file in &files {
            insert.execute(params![
                source.code(),
                file.to_string_lossy(),
                file_name(file),
                now.to_string()
            ])?;
        }
        Ok(())
    })?;
    Ok(u32::try_from(files.len()).unwrap_or(u32::MAX))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The jobs that are not done, oldest first.
pub fn open_jobs(conn: &Connection) -> rusqlite::Result<Vec<Job>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {JOB_COLUMNS} FROM intake_jobs WHERE stage NOT IN {ENDED_STAGES_IN_SQL} ORDER BY id"
    ))?;
    let rows = statement.query_map([], job_of_row)?;
    rows.collect()
}

/// The job as it stands now, `None` once it ended or is gone.
pub fn open_job(conn: &Connection, id: i64) -> rusqlite::Result<Option<Job>> {
    conn.query_row(
        &format!(
            "SELECT {JOB_COLUMNS} FROM intake_jobs WHERE id = ?1 AND stage NOT IN {ENDED_STAGES_IN_SQL}"
        ),
        [id],
        job_of_row,
    )
    .optional()
}

fn job_of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    let source: String = row.get(1)?;
    let path: String = row.get(2)?;
    let stage: String = row.get(4)?;
    Ok(Job {
        id: row.get(0)?,
        // The `CHECK` of the table lets no source and no stage in that the code does not know.
        source: Source::from_code(&source).unwrap_or(Source::Dialog),
        path: PathBuf::from(path),
        name: row.get(3)?,
        stage: Stage::from_code(&stage).unwrap_or(Stage::Queued),
        document: row.get(5)?,
    })
}

/// Moves a job on and clears the reason it waited for.
pub fn set_stage(conn: &Connection, id: i64, stage: Stage, now: Timestamp) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE intake_jobs SET stage = ?2, error = NULL, updated_at = ?3 WHERE id = ?1",
        params![id, stage.code(), now.to_string()],
    )?;
    Ok(())
}

/// Holds a job in the stage `model` with the German reason why the model gave no answer.
pub fn hold_for_model(
    conn: &Connection,
    id: i64,
    reason: &str,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE intake_jobs SET stage = 'model', error = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, reason, now.to_string()],
    )?;
    Ok(())
}

/// The open jobs that are not waiting for the model: when none is left, an import is done.
pub fn count_busy(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row(
        "SELECT count(*) FROM intake_jobs WHERE stage NOT IN ('filed', 'waiting', 'failed', 'model')",
        [],
        |row| row.get(0),
    )
}

/// `None` until the job stored its document.
pub fn document_of(conn: &Connection, id: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT document_id FROM intake_jobs WHERE id = ?1",
        [id],
        |row| row.get(0),
    )
}

/// Returns the stage the job goes on with.
pub fn record_store(
    conn: &Connection,
    id: i64,
    outcome: &Outcome,
    now: Timestamp,
) -> rusqlite::Result<Stage> {
    let (stage, document, known, error) = match outcome {
        Outcome::Added { id } => (Stage::Stored, Some(*id), 0, None),
        Outcome::Known { id } => (Stage::Filed, Some(*id), 1, None),
        Outcome::Refused(refusal) => (Stage::Failed, None, 0, Some(refusal.to_string())),
    };
    conn.execute(
        "UPDATE intake_jobs SET stage = ?2, document_id = ?3, known = ?4, error = ?5, updated_at = ?6 WHERE id = ?1",
        params![id, stage.code(), document, known, error, now.to_string()],
    )?;
    Ok(stage)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedJob {
    pub id: i64,
    pub name: String,
    pub stage: Stage,
    pub error: Option<String>,
}

/// The open jobs in the order they run.
pub fn listed_open(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<ListedJob>> {
    listed(
        conn,
        &format!("stage NOT IN {ENDED_STAGES_IN_SQL}"),
        "id",
        limit,
    )
}

/// The failed jobs, the newest first, so the failures of a large import do not hide the ones after it.
pub fn listed_failed(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<ListedJob>> {
    listed(conn, "stage = 'failed'", "id DESC", limit)
}

fn listed(
    conn: &Connection,
    filter: &str,
    order: &str,
    limit: u32,
) -> rusqlite::Result<Vec<ListedJob>> {
    let mut statement = conn.prepare(&format!(
        "SELECT id, name, stage, error FROM intake_jobs WHERE {filter} ORDER BY {order} LIMIT ?1"
    ))?;
    let rows = statement.query_map([limit], |row| {
        let stage: String = row.get(2)?;
        Ok(ListedJob {
            id: row.get(0)?,
            name: row.get(1)?,
            stage: Stage::from_code(&stage).unwrap_or(Stage::Queued),
            error: row.get(3)?,
        })
    })?;
    rows.collect()
}

/// The reason a job waits or failed with.
pub fn reason_of(conn: &Connection, id: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT error FROM intake_jobs WHERE id = ?1", [id], |row| {
        row.get(0)
    })
}

/// Whether the job is still in the queue: deleting its document takes it out.
pub fn exists(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM intake_jobs WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

/// Ends a job as failed with its German reason, so it is not taken again.
pub fn fail(conn: &Connection, id: i64, reason: &str, now: Timestamp) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE intake_jobs SET stage = 'failed', error = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, reason, now.to_string()],
    )?;
    Ok(())
}

pub fn count_open(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row(
        &format!("SELECT count(*) FROM intake_jobs WHERE stage NOT IN {ENDED_STAGES_IN_SQL}"),
        [],
        |row| row.get(0),
    )
}

pub fn count_added_since(conn: &Connection, since: Timestamp) -> rusqlite::Result<u32> {
    conn.query_row(
        "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting') AND known = 0 AND updated_at >= ?1",
        [since.to_string()],
        |row| row.get(0),
    )
}

/// Takes the failed jobs off the list. Their files were never stored.
pub fn dismiss_failed(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM intake_jobs WHERE stage = 'failed'", [])
}

/// The owner's number of workers, 1 to `MOST_WORKERS`, `false` for any other. The default removes the setting. Counts
/// from the next start.
pub fn set_workers(conn: &Connection, count: usize) -> rusqlite::Result<bool> {
    if !(1..=MOST_WORKERS).contains(&count) {
        return Ok(false);
    }
    if count == DEFAULT_WORKERS {
        conn.execute("DELETE FROM settings WHERE key = ?1", [WORKERS_SETTING])?;
    } else {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            rusqlite::params![WORKERS_SETTING, count.to_string()],
        )?;
    }
    Ok(true)
}

pub fn count_waiting_for_model(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row(
        "SELECT count(*) FROM intake_jobs WHERE stage = 'model'",
        [],
        |row| row.get(0),
    )
}

/// The setting when the owner set one, else the default. A value the owner cannot set is the default too, a setting
/// that cannot be read is an error.
pub fn workers(conn: &Connection) -> rusqlite::Result<usize> {
    let stored = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [WORKERS_SETTING],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(stored
        .and_then(|value| value.parse().ok())
        .filter(|count| (1..=MOST_WORKERS).contains(count))
        .unwrap_or(DEFAULT_WORKERS))
}

#[cfg(test)]
mod tests;
