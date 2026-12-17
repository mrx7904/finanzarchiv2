//! The commands of "Ordner": the watched folders, the inbox, adding, removing and opening.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::{CommandError, change_on, with_archive, with_change, with_ready};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::folders::{self, FolderError, Watcher};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderRow {
    pub id: u32,
    pub path: String,
    pub is_inbox: bool,
    /// Why the folder is not watched right now, in German.
    pub problem: Option<String>,
    /// The files handed to the intake and those left out.
    pub taken: u32,
    pub left_out: u32,
    /// The files whose content still comes from a cloud.
    pub in_cloud: u32,
}

/// A file a watched folder holds that made no job, with its reason.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LeftOutRow {
    pub name: String,
    pub reason: String,
}

/// What "Ordner hinzufügen …" did: the folders, or the question before a folder of more than 1,000 files.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AddedFolder {
    pub folders: Vec<FolderRow>,
    /// The files of the folder and how many of them the archive reads, when the owner is asked first.
    pub ask: Option<FolderCount>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderCount {
    pub files: u32,
    pub readable: u32,
}

/// The folder that waits for the owner's "Beobachten".
#[derive(Default)]
pub struct PendingFolder(pub Mutex<Option<PathBuf>>);

#[tauri::command(async)]
#[specta::specta]
pub fn list_folders(
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
) -> Result<Vec<FolderRow>, CommandError> {
    rows(&archive, &watcher)
}

/// Asks for a folder and watches it. A folder of more than 1,000 files is counted first and the owner asked.
#[tauri::command]
#[specta::specta]
pub async fn add_folder(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
    pending: State<'_, PendingFolder>,
) -> Result<AddedFolder, CommandError> {
    let Some(path) = pick(&app, "Ordner beobachten")? else {
        return Ok(AddedFolder {
            folders: rows(&archive, &watcher)?,
            ask: None,
        });
    };
    let folders::FileCount { files, readable } = folders::count(&path, true);
    if files > folders::ASK_ABOVE {
        // A lock a broken command poisoned keeps no folder, and "Beobachten" then finds none.
        if let Ok(mut waiting) = pending.0.lock() {
            *waiting = Some(path);
        }
        return Ok(AddedFolder {
            folders: rows(&archive, &watcher)?,
            ask: Some(FolderCount {
                // More files than the type holds show as the largest count.
                files: u32::try_from(files).unwrap_or(u32::MAX),
                readable: u32::try_from(readable).unwrap_or(u32::MAX),
            }),
        });
    }
    Ok(AddedFolder {
        folders: watch(&archive, &watcher, &path)?,
        ask: None,
    })
}

/// "Beobachten": the owner's yes to the large folder counted before.
#[tauri::command(async)]
#[specta::specta]
pub fn add_folder_anyway(
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
    pending: State<'_, PendingFolder>,
) -> Result<Vec<FolderRow>, CommandError> {
    let path = waiting_folder(&pending)?;
    watch(&archive, &watcher, &path)
}

#[tauri::command(async)]
#[specta::specta]
pub fn folder_left_out(
    archive: State<'_, Arc<Mutex<Opened>>>,
    folder: u32,
) -> Result<Vec<LeftOutRow>, CommandError> {
    with_ready(&archive, |conn| {
        Ok(folders::left_out(conn, i64::from(folder))
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|file| LeftOutRow {
                name: std::path::Path::new(&file.path)
                    .file_name()
                    .map_or(file.path.clone(), |name| {
                        name.to_string_lossy().into_owned()
                    }),
                reason: file.reason,
            })
            .collect())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn remove_folder(
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
    folder: u32,
) -> Result<Vec<FolderRow>, CommandError> {
    change(&archive, &watcher, Action::RemoveFolder, |conn, _| {
        folders::remove(conn, i64::from(folder))
    })
}

/// Asks for another place of the inbox.
#[tauri::command]
#[specta::specta]
pub async fn move_inbox(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
) -> Result<Vec<FolderRow>, CommandError> {
    let Some(path) = pick(&app, "Anderen Ort für den Eingang wählen")? else {
        return rows(&archive, &watcher);
    };
    change(
        &archive,
        &watcher,
        Action::MoveInbox,
        |conn, archive_dir| folders::move_inbox(conn, archive_dir, &path),
    )
}

/// Opens a watched folder in the file manager of the system. It takes the id, so the window can
/// open no other path.
#[tauri::command(async)]
#[specta::specta]
pub fn open_folder(
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
    folder: u32,
) -> Result<(), CommandError> {
    let path = rows(&archive, &watcher)?
        .into_iter()
        .find(|row| row.id == folder)
        .map(|row| PathBuf::from(row.path))
        .ok_or_else(|| CommandError::not_found("Dieser Ordner wird nicht beobachtet."))?;
    // A folder that cannot be made is told by the file manager, which then opens nothing.
    let _ = std::fs::create_dir_all(&path);
    super::document_view::files::open_in_system(&path).map_err(|_| CommandError::internal())
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsState {
    pub on: bool,
    pub taken: u32,
    pub left_out: u32,
    /// Files that lay there when the downloads were switched on, not looked at yet.
    pub lying: u32,
}

#[tauri::command(async)]
#[specta::specta]
pub fn downloads_state(
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<DownloadsState, CommandError> {
    downloads_state_of(&archive)
}

/// "Downloads beobachten": on watches the downloads of the system and leaves what lies there.
#[tauri::command(async)]
#[specta::specta]
pub fn set_downloads(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
    on: bool,
) -> Result<DownloadsState, CommandError> {
    use tauri::Manager;
    with_change(&archive, Actor::Window, Action::SetDownloads, |conn| {
        if !on {
            return crate::downloads::switch_off(conn).map_err(|_| CommandError::internal());
        }
        let dir = app
            .path()
            .download_dir()
            .map_err(|_| CommandError::not_found("Das System nennt keinen Download-Ordner."))?;
        match crate::downloads::switch_on(conn, &dir, jiff::Timestamp::now()) {
            Ok(crate::downloads::SwitchedOn::FolderOfOwner) => Err(CommandError::refused(
                "Der Download-Ordner wird schon beobachtet, als Ordner oder als Eingangsordner. Dort bleibt er so, wie er ist.".to_owned(),
            )),
            Ok(_) => Ok(()),
            Err(_) => Err(CommandError::internal()),
        }
    })?;
    watcher.refresh();
    downloads_state_of(&archive)
}

/// "Erneut prüfen" at a folder the system refused or that was gone: every folder is read again.
#[tauri::command(async)]
#[specta::specta]
pub fn recheck_folders(
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
) -> Result<Vec<FolderRow>, CommandError> {
    watcher.refresh();
    rows(&archive, &watcher)
}

/// "Vorhandene prüfen": the files that lay in the downloads are looked at with the same rule.
#[tauri::command(async)]
#[specta::specta]
pub fn recheck_downloads(
    archive: State<'_, Arc<Mutex<Opened>>>,
    watcher: State<'_, Arc<Watcher>>,
) -> Result<DownloadsState, CommandError> {
    with_change(&archive, Actor::Window, Action::RecheckDownloads, |conn| {
        crate::downloads::recheck(conn).map_err(|_| CommandError::internal())
    })?;
    watcher.refresh();
    downloads_state_of(&archive)
}

fn rows(archive: &Mutex<Opened>, watcher: &Watcher) -> Result<Vec<FolderRow>, CommandError> {
    with_ready(archive, |conn| {
        folders::list(conn)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|folder| {
                // More files than the type holds show as the largest count.
                let in_cloud = u32::try_from(watcher.in_cloud(&folder.path)).unwrap_or(u32::MAX);
                Ok(FolderRow {
                    id: u32::try_from(folder.id).map_err(|_| CommandError::internal())?,
                    path: folder.path.to_string_lossy().into_owned(),
                    is_inbox: folder.is_inbox,
                    problem: folder.problem,
                    taken: folder.taken,
                    left_out: folder.left_out,
                    in_cloud,
                })
            })
            .collect()
    })
}

fn watch(
    archive: &Mutex<Opened>,
    watcher: &Arc<Watcher>,
    path: &std::path::Path,
) -> Result<Vec<FolderRow>, CommandError> {
    change(archive, watcher, Action::AddFolder, |conn, archive_dir| {
        folders::add(conn, archive_dir, path, jiff::Timestamp::now()).map(|_| ())
    })
}

fn change(
    archive: &Mutex<Opened>,
    watcher: &Arc<Watcher>,
    action: Action,
    run: impl FnOnce(&rusqlite::Connection, &std::path::Path) -> Result<(), FolderError>,
) -> Result<Vec<FolderRow>, CommandError> {
    with_archive(archive, |ready| {
        // The archive is a file, so it lies in a folder.
        let archive_dir = ready.path().parent().map(PathBuf::from).unwrap_or_default();
        change_on(ready.connection(), Actor::Window, action, |conn| {
            run(conn, &archive_dir).map_err(refused)
        })
    })?;
    watcher.refresh();
    rows(archive, watcher)
}

fn pick(app: &AppHandle, title: &str) -> Result<Option<PathBuf>, CommandError> {
    super::dialog::picked_path(app.dialog().file().set_title(title).blocking_pick_folder())
}

fn waiting_folder(pending: &PendingFolder) -> Result<PathBuf, CommandError> {
    pending
        .0
        .lock()
        .ok()
        .and_then(|mut waiting| waiting.take())
        .ok_or_else(|| CommandError::not_found("Kein Ordner wartet auf „Beobachten“."))
}

fn downloads_state_of(archive: &Mutex<Opened>) -> Result<DownloadsState, CommandError> {
    with_ready(archive, |conn| {
        let on = crate::downloads::is_on(conn).map_err(|_| CommandError::internal())?;
        let crate::downloads::Counts {
            taken,
            left_out,
            lying,
        } = crate::downloads::counts(conn).map_err(|_| CommandError::internal())?;
        Ok(DownloadsState {
            on,
            taken,
            left_out,
            lying,
        })
    })
}

fn refused(error: FolderError) -> CommandError {
    match error {
        FolderError::Database => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beobachten_without_a_folder_that_waits_says_that_no_folder_waits() {
        let error = waiting_folder(&PendingFolder(Mutex::new(None))).unwrap_err();
        assert_eq!(error.kind, crate::commands::ErrorKind::NotFound);
        assert!(error.message.contains("Ordner"), "{}", error.message);
    }
}
