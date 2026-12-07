//! Deleting a document and showing or opening its file in the system.

use std::sync::{Arc, Mutex};

use tauri::State;

use super::internal;
use crate::archive::Opened;
use crate::checks;
use crate::commands::{CommandError, NO_DOCUMENT, with_archive, with_ready};

/// "Löschen …": the document and every row about it go, a statement with its bookings. The file
/// goes to the Papierkorb of the archive.
#[tauri::command(async)]
#[specta::specta]
pub fn delete_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    delete_all(&archive, &[document])
}

/// "Löschen …" of several documents chosen at once: either all of them go or none.
#[tauri::command(async)]
#[specta::specta]
pub fn delete_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    documents: Vec<u32>,
) -> Result<(), CommandError> {
    delete_all(&archive, &documents)
}

/// What goes and what stays when the chosen documents are deleted, for the dialog that asks first.
#[tauri::command(async)]
#[specta::specta]
pub fn delete_consequences(
    archive: State<'_, Arc<Mutex<Opened>>>,
    documents: Vec<u32>,
) -> Result<crate::documents::deleting::Consequences, CommandError> {
    let chosen: Vec<i64> = documents.into_iter().map(i64::from).collect();
    with_ready(&archive, |conn| {
        crate::documents::deleting::of_chosen(conn, &chosen).map_err(internal)
    })
}

/// "Datei im Ordner zeigen": the file manager of the system opens with the file chosen.
#[tauri::command(async)]
#[specta::specta]
pub fn reveal_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    let path = with_archive(&archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        crate::documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(internal)?
            .map(|(path, _)| path)
            .ok_or_else(|| CommandError::not_found(NO_DOCUMENT))
    })?;
    show_in_folder(&path)
}

/// "Protokoll im Ordner zeigen" of Einstellungen › Archiv: the log of the core, chosen in its folder.
#[tauri::command(async)]
#[specta::specta]
pub fn reveal_log() -> Result<(), CommandError> {
    let path = crate::log::file()
        .ok_or_else(|| CommandError::not_found("Das Protokoll hat keinen Ort."))?;
    if !path.exists() {
        // An empty log is a good sign; the folder opens with nothing chosen.
        return show_in_folder(path.parent().unwrap_or(&path));
    }
    show_in_folder(&path)
}

/// "Öffnen": the original in the program of the system. The core resolves the path from the archive itself, the
/// window sends only the number of the document, so nothing outside the archive folder can be opened this way, and the
/// window needs no opener permission at all.
#[tauri::command(async)]
#[specta::specta]
pub fn open_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    let path = with_archive(&archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        crate::documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(internal)?
            .map(|(path, _)| path)
            .filter(|path| path.starts_with(&root) && path.exists())
            .ok_or_else(|| CommandError::not_found(NO_DOCUMENT))
    })?;
    open_in_system(&path).map_err(internal)
}

/// The file manager of the system with `path` chosen.
pub(crate) fn show_in_folder(path: &std::path::Path) -> Result<(), CommandError> {
    let mut command = match std::env::consts::OS {
        "windows" => {
            let mut command = std::process::Command::new("explorer");
            command.arg(format!("/select,{}", path.display()));
            command
        }
        "macos" => {
            let mut command = std::process::Command::new("open");
            command.arg("-R").arg(path);
            command
        }
        _ => {
            let mut command = std::process::Command::new("xdg-open");
            command.arg(path.parent().unwrap_or(path));
            command
        }
    };
    command.spawn().map(|_| ()).map_err(internal)
}

/// A file in the program the system opens it with, a folder in its file manager.
pub(crate) fn open_in_system(path: &std::path::Path) -> std::io::Result<()> {
    let program = match std::env::consts::OS {
        "windows" => "explorer",
        "macos" => "open",
        _ => "xdg-open",
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
}

pub(super) fn delete_all(archive: &Mutex<Opened>, documents: &[u32]) -> Result<(), CommandError> {
    with_archive(archive, |ready| {
        let conn = ready.connection();
        let root = crate::documents::archive_root(ready.path());
        // One change for all of them: a failure in the middle leaves every document as it was.
        let gone = crate::documents::in_savepoint(conn, || {
            let mut gone = Vec::new();
            for document in documents {
                let id = i64::from(*document);
                crate::statements::forget(conn, id)?;
                gone.push(crate::documents::delete_rows(conn, &root, id)?);
            }
            Ok(gone)
        })
        .map_err(internal)?;
        for one in gone {
            one.to_trash(&root);
        }
        // What the deleted bookings were half of or paid is looked for again.
        crate::moves::find(conn, jiff::Timestamp::now()).map_err(internal)?;
        crate::links::find(conn, jiff::Timestamp::now()).map_err(internal)?;
        judge_twins_again(conn)
    })
}

/// A document that waited as the twin of a deleted one is judged again.
fn judge_twins_again(conn: &rusqlite::Connection) -> Result<(), CommandError> {
    let twins: Vec<i64> = conn
        .prepare("SELECT DISTINCT document_id FROM field_checks WHERE check_id = ?1 AND passed = 0")
        .map_err(internal)?
        .query_map([checks::DUPLICATE], |row| row.get(0))
        .map_err(internal)?
        .collect::<rusqlite::Result<_>>()
        .map_err(internal)?;
    for twin in twins {
        checks::decide(conn, twin, jiff::Timestamp::now()).map_err(internal)?;
    }
    Ok(())
}
