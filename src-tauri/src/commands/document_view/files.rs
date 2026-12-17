//! Deleting a document and showing or opening its file in the system.

use std::sync::{Arc, Mutex};

use tauri::State;

use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::OrInternal;
use crate::commands::{CommandError, NO_DOCUMENT, change_on, with_archive, with_ready};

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
        crate::documents::deleting::of_chosen(conn, &chosen).or_internal()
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
            .or_internal()?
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
            .or_internal()?
            .map(|(path, _)| path)
            .filter(|path| path.starts_with(&root) && path.exists())
            .ok_or_else(|| CommandError::not_found(NO_DOCUMENT))
    })?;
    open_in_system(&path).or_internal()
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
    command.spawn().map(|_| ()).or_internal()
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
    let action = if documents.len() == 1 {
        Action::DeleteDocument
    } else {
        Action::DeleteDocuments
    };
    with_archive(archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        // One change for all of them: a failure in the middle leaves every document as it was. The files go to the
        // Papierkorb only once the rows are gone for good.
        let (_, gone) = change_on(ready.connection(), Actor::Window, action, |conn| {
            delete_rows_of(conn, &root, documents)
        })?;
        for one in gone {
            one.to_trash(&root);
        }
        Ok(())
    })
}

fn delete_rows_of(
    conn: &rusqlite::Connection,
    root: &std::path::Path,
    documents: &[u32],
) -> Result<Vec<crate::documents::Gone>, CommandError> {
    let mut gone = Vec::new();
    for document in documents {
        let id = i64::from(*document);
        crate::statements::forget(conn, id).or_internal()?;
        gone.push(crate::documents::delete_rows(conn, root, id).or_internal()?);
    }
    // What the deleted bookings were half of or paid is looked for again.
    let now = jiff::Timestamp::now();
    crate::moves::find(conn, now).or_internal()?;
    crate::links::find(conn, now).or_internal()?;
    crate::documents::twins::judge_again(conn, now).or_internal()?;
    Ok(gone)
}
