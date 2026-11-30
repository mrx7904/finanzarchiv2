//! The commands of the export (#69). The window never sends a path: the core asks the system dialog itself and keeps
//! the folder it wrote to, for "Im Ordner zeigen" and for writing into a folder that was not empty once the owner agrees.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::CommandError;
use super::money::BookingFilter;
use crate::archive::Opened;
use crate::export::{self, ExportError, Written};

/// The folder of the last export, and the folder that waits for the owner's yes.
#[derive(Default)]
pub struct Exports {
    last: Mutex<Option<PathBuf>>,
    waiting: Mutex<Option<PathBuf>>,
}

/// What an export did.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportOutcome {
    /// "written", "notEmpty" (the folder holds files, the owner is asked) or "cancelled".
    pub status: String,
    /// What was written, in one line.
    pub line: Option<String>,
}

fn outcome(status: &str, line: Option<String>) -> ExportOutcome {
    ExportOutcome {
        status: status.to_owned(),
        line,
    }
}

fn failed(error: ExportError) -> CommandError {
    match error {
        ExportError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

fn remember(exports: &Exports, written: &Written) {
    if let Ok(mut last) = exports.last.lock() {
        *last = written.table.parent().map(PathBuf::from);
    }
}

fn written_line(written: &Written) -> String {
    let name = written
        .table
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match written.files {
        0 => format!("{name} mit {} Zeilen geschrieben", written.rows),
        1 => format!("{name} und 1 Dokument geschrieben"),
        files => format!("{name} und {files} Dokumente geschrieben"),
    }
}

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection, &std::path::Path) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    let root = crate::documents::archive_root(ready.path());
    run(ready.connection(), &root)
}

fn tax_year_into(
    archive: &Mutex<Opened>,
    exports: &Exports,
    year: i32,
    folder: PathBuf,
    into_non_empty: bool,
) -> Result<ExportOutcome, CommandError> {
    let result = with_ready(archive, |conn, root| {
        Ok(export::tax_year(conn, root, year, &folder, into_non_empty))
    })?;
    match result {
        Ok(written) => {
            remember(exports, &written);
            Ok(outcome("written", Some(written_line(&written))))
        }
        Err(ExportError::NotEmpty) => {
            if let Ok(mut waiting) = exports.waiting.lock() {
                *waiting = Some(folder);
            }
            Ok(outcome("notEmpty", None))
        }
        Err(error) => Err(failed(error)),
    }
}

/// "Exportieren …" of Steuern: the owner picks a folder, it receives the table and the documents of the year.
#[tauri::command]
#[specta::specta]
pub async fn export_tax_year(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    exports: State<'_, Exports>,
    year: i32,
) -> Result<ExportOutcome, CommandError> {
    let picked = app
        .dialog()
        .file()
        .set_title(format!("Steuern {year} exportieren"))
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok());
    let Some(folder) = picked else {
        return Ok(outcome("cancelled", None));
    };
    tax_year_into(&archive, &exports, year, folder, false)
}

/// The owner's yes to a folder that was not empty.
#[tauri::command(async)]
#[specta::specta]
pub fn export_tax_year_anyway(
    archive: State<'_, Arc<Mutex<Opened>>>,
    exports: State<'_, Exports>,
    year: i32,
) -> Result<ExportOutcome, CommandError> {
    let folder = exports
        .waiting
        .lock()
        .ok()
        .and_then(|mut waiting| waiting.take())
        .ok_or_else(CommandError::not_found)?;
    tax_year_into(&archive, &exports, year, folder, true)
}

fn save_as(app: &AppHandle, title: &str, name: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title(title)
        .set_file_name(name)
        .add_filter("Tabelle", &["csv"])
        .blocking_save_file()
        .and_then(|file| file.into_path().ok())
}

/// "Als Tabelle exportieren …" of Dokumente: the documents the list shows, in its order.
#[tauri::command]
#[specta::specta]
pub async fn export_documents(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    exports: State<'_, Exports>,
    documents: Vec<u32>,
) -> Result<ExportOutcome, CommandError> {
    let Some(path) = save_as(&app, "Dokumente als Tabelle exportieren", "Dokumente.csv") else {
        return Ok(outcome("cancelled", None));
    };
    let ids: Vec<i64> = documents.into_iter().map(i64::from).collect();
    let written = with_ready(&archive, |conn, _| {
        export::documents(conn, &ids, &path).map_err(failed)
    })?;
    remember(&exports, &written);
    Ok(outcome("written", Some(written_line(&written))))
}

/// "Als Tabelle exportieren …" of Umsätze: every booking the filter leaves, not only the rows loaded.
#[tauri::command]
#[specta::specta]
pub async fn export_bookings(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    exports: State<'_, Exports>,
    filter: BookingFilter,
) -> Result<ExportOutcome, CommandError> {
    let Some(path) = save_as(&app, "Umsätze als Tabelle exportieren", "Umsätze.csv") else {
        return Ok(outcome("cancelled", None));
    };
    let written = with_ready(&archive, |conn, _| {
        let mut ids = Vec::new();
        let mut offset = 0;
        loop {
            let page = super::money::bookings_page(
                conn,
                &BookingFilter {
                    offset,
                    limit: 500,
                    around: None,
                    ..filter.clone()
                },
            )?;
            ids.extend(page.rows.iter().map(|row| i64::from(row.id)));
            offset += 500;
            if page.rows.len() < 500 {
                break;
            }
        }
        export::bookings(conn, &ids, &path).map_err(failed)
    })?;
    remember(&exports, &written);
    Ok(outcome("written", Some(written_line(&written))))
}

/// "Im Ordner zeigen" of the last export.
#[tauri::command(async)]
#[specta::specta]
pub fn reveal_export(exports: State<'_, Exports>) -> Result<(), CommandError> {
    let folder = exports
        .last
        .lock()
        .ok()
        .and_then(|last| last.clone())
        .ok_or_else(CommandError::not_found)?;
    super::document_view::show_in_folder(&folder)
}
