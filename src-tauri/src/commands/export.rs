//! The commands of the export. The window never sends a path: the core asks the system dialog itself and keeps the
//! folder it wrote to, for "Im Ordner zeigen" and for writing into a folder that was not empty once the owner agrees.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::money::BookingFilter;
use super::{CommandError, with_archive};
use crate::archive::Opened;
use crate::export::{self, ExportError, Written};

/// The folder of the last export, and the folder that waits for the owner's yes.
#[derive(Default)]
pub struct Exports {
    last: Mutex<Option<PathBuf>>,
    waiting: Mutex<Option<PathBuf>>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ExportOutcome {
    /// What was written, in one line.
    Written {
        line: String,
    },
    /// The folder holds files, the owner is asked.
    NotEmpty,
    Cancelled,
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
        .blocking_pick_folder();
    let Some(folder) = super::dialog::picked_path(picked)? else {
        return Ok(ExportOutcome::Cancelled);
    };
    tax_year_into(&archive, &exports, year, export::Target::empty_only(folder))
}

/// The owner's yes to a folder that was not empty.
#[tauri::command(async)]
#[specta::specta]
pub fn export_tax_year_anyway(
    archive: State<'_, Arc<Mutex<Opened>>>,
    exports: State<'_, Exports>,
    year: i32,
) -> Result<ExportOutcome, CommandError> {
    let folder = waiting_folder(&exports)?;
    tax_year_into(
        &archive,
        &exports,
        year,
        export::Target::even_if_not_empty(folder),
    )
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
    let Some(path) = save_as(&app, "Dokumente als Tabelle exportieren", "Dokumente.csv")? else {
        return Ok(ExportOutcome::Cancelled);
    };
    let ids: Vec<i64> = documents.into_iter().map(i64::from).collect();
    let written = with_ready(&archive, |conn, _| {
        export::documents(conn, &ids, &path).map_err(failed)
    })?;
    Ok(written_outcome(&exports, &written))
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
    let Some(path) = save_as(&app, "Umsätze als Tabelle exportieren", "Umsätze.csv")? else {
        return Ok(ExportOutcome::Cancelled);
    };
    let written = with_ready(&archive, |conn, _| {
        let ids: Vec<i64> = super::money::page::every_row(conn, &filter)?
            .iter()
            .map(|row| i64::from(row.id))
            .collect();
        export::bookings(conn, &ids, &path).map_err(failed)
    })?;
    Ok(written_outcome(&exports, &written))
}

#[tauri::command(async)]
#[specta::specta]
pub fn reveal_export(exports: State<'_, Exports>) -> Result<(), CommandError> {
    super::document_view::files::show_in_folder(&last_folder(&exports)?)
}

fn waiting_folder(exports: &Exports) -> Result<PathBuf, CommandError> {
    exports
        .waiting
        .lock()
        .ok()
        .and_then(|mut waiting| waiting.take())
        .ok_or_else(|| CommandError::not_found("Kein Ordner wartet auf den Export."))
}

fn last_folder(exports: &Exports) -> Result<PathBuf, CommandError> {
    exports
        .last
        .lock()
        .ok()
        .and_then(|last| last.clone())
        .ok_or_else(|| CommandError::not_found("Bisher wurde nichts exportiert."))
}

fn tax_year_into(
    archive: &Mutex<Opened>,
    exports: &Exports,
    year: i32,
    target: export::Target,
) -> Result<ExportOutcome, CommandError> {
    let result = with_ready(archive, |conn, root| {
        Ok(export::tax_year(conn, root, year, &target))
    })?;
    match result {
        Ok(written) => Ok(written_outcome(exports, &written)),
        Err(ExportError::NotEmpty) => {
            // A lock a broken command poisoned keeps no folder, and the owner's yes then finds none.
            if let Ok(mut waiting) = exports.waiting.lock() {
                *waiting = Some(target.folder);
            }
            Ok(ExportOutcome::NotEmpty)
        }
        Err(error) => Err(failed(error)),
    }
}

fn save_as(app: &AppHandle, title: &str, name: &str) -> Result<Option<PathBuf>, CommandError> {
    let named = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(name)
        .add_filter("Tabelle", &["csv"])
        .blocking_save_file();
    super::dialog::picked_path(named)
}

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection, &std::path::Path) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    with_archive(archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        run(ready.connection(), &root)
    })
}

/// Remembers the folder for "Im Ordner zeigen" and tells what was written.
fn written_outcome(exports: &Exports, written: &Written) -> ExportOutcome {
    // A lock a broken command poisoned keeps no folder, and "Im Ordner zeigen" then finds none.
    if let Ok(mut last) = exports.last.lock() {
        *last = written.table.parent().map(PathBuf::from);
    }
    ExportOutcome::Written {
        line: written_line(written),
    }
}

fn written_line(written: &Written) -> String {
    let name = written
        .table
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        // A table is written to a file, so it has a name.
        .unwrap_or_default();
    match written.files {
        0 => format!("{name} mit {} Zeilen geschrieben", written.rows),
        1 => format!("{name} und 1 Dokument geschrieben"),
        files => format!("{name} und {files} Dokumente geschrieben"),
    }
}

fn failed(error: ExportError) -> CommandError {
    match error {
        ExportError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_an_export_before_any_says_that_nothing_was_exported() {
        let error = last_folder(&Exports::default()).unwrap_err();
        assert_eq!(error.kind, crate::commands::ErrorKind::NotFound);
        assert!(error.message.contains("exportiert"), "{}", error.message);
    }

    #[test]
    fn a_yes_to_a_folder_that_was_not_empty_without_one_says_that_no_folder_waits() {
        let error = waiting_folder(&Exports::default()).unwrap_err();
        assert_eq!(error.kind, crate::commands::ErrorKind::NotFound);
        assert!(error.message.contains("Ordner"), "{}", error.message);
    }

    #[test]
    fn an_outcome_crosses_the_border_with_the_status_the_window_knew() {
        let written = ExportOutcome::Written {
            line: "Dokumente.csv mit 2 Zeilen geschrieben".into(),
        };
        assert_eq!(
            serde_json::to_value(written).unwrap(),
            serde_json::json!({ "status": "written", "line": "Dokumente.csv mit 2 Zeilen geschrieben" })
        );
        assert_eq!(
            serde_json::to_value(ExportOutcome::NotEmpty).unwrap(),
            serde_json::json!({ "status": "notEmpty" })
        );
        assert_eq!(
            serde_json::to_value(ExportOutcome::Cancelled).unwrap(),
            serde_json::json!({ "status": "cancelled" })
        );
    }
}
