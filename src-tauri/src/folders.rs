//! Watched folders and the inbox folder: a file saved into a watched folder goes through
//! the intake as if it was dropped, once its size has stood still. Nothing in a folder is moved,
//! renamed or deleted (knowledge/decision-folders.md).

mod watcher;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

pub use watcher::{Watcher, own_spelling};

pub const INBOX_NAME: &str = "Finanzarchiv Eingang";
/// How long a file's size and time of change must stand still before it is taken.
pub const SETTLE: Duration = Duration::from_secs(2);
/// The verdict of a file whose type the archive does not read: it makes no job.
pub const OTHER_KIND: &str = "andere Art";
/// Above this many files "Ordner hinzufügen …" asks first.
pub const ASK_ABOVE: usize = 1_000;
/// How many settled files one hold of the lock of the archive looks at, so no command waits long.
pub const PORTION: usize = 100;
/// A CSV larger than this is no statement of a bank and is not read to tell.
const LARGEST_CSV: u64 = 20 * 1024 * 1024;
/// The type of a file that is no CSV is told by this many of its first bytes.
const HEAD_BYTES: usize = 1024;
const UNFINISHED_DOWNLOAD_ENDINGS: [&str; 6] = [
    ".crdownload",
    ".part",
    ".partial",
    ".download",
    ".tmp",
    ".opdownload",
];
/// What a watched folder says when the system refuses it: the way to allow it, in at most three steps.
pub const REFUSED: &str = if cfg!(target_os = "macos") {
    "macOS erlaubt den Zugriff auf diesen Ordner nicht: Systemeinstellungen › Datenschutz & Sicherheit › Dateien und Ordner, dort Finanzarchiv erlauben, dann „Erneut prüfen“."
} else {
    "Das System erlaubt den Zugriff auf diesen Ordner nicht. Erlaube ihn in den Einstellungen des Ordners, dann „Erneut prüfen“."
};
/// What a watched folder says when it is gone or cannot be reached otherwise.
pub const GONE: &str = "Der Ordner ist nicht erreichbar.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: i64,
    pub path: PathBuf,
    pub is_inbox: bool,
    pub recursive: bool,
    pub problem: Option<String>,
    /// The downloads of the system: only what looks like a document of money is taken.
    pub is_downloads: bool,
    /// How many files were handed to the intake.
    pub taken: u32,
    pub left_out: u32,
}

impl Folder {
    /// A folder that is walked before the archive lists it, or without a row of its own.
    pub fn unlisted(path: &Path, recursive: bool) -> Self {
        Self {
            id: 0,
            path: path.to_owned(),
            is_inbox: false,
            recursive,
            problem: None,
            is_downloads: false,
            taken: 0,
            left_out: 0,
        }
    }
}

/// Why a change of the folders was not taken. German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FolderError {
    #[error("Der Ordner wird schon beobachtet.")]
    Known,
    #[error("Den Eingangsordner kann man verlegen, aber nicht entfernen.")]
    Inbox,
    #[error("Der Ordner liegt im Archiv selbst und kann nicht beobachtet werden.")]
    InsideArchive,
    #[error("Die Datenbank des Archivs antwortet nicht.")]
    Database,
}

impl From<rusqlite::Error> for FolderError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

/// What identifies a version of a file, as `seen_files` keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    size_bytes: i64,
    /// The time of change in milliseconds since 1970, as text.
    modified: String,
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Folder>> {
    conn.prepare(
        "SELECT f.id, f.path, f.is_inbox, f.recursive, f.problem, f.is_downloads,
                (SELECT count(*) FROM seen_files s WHERE s.folder_id = f.id AND s.taken = 1),
                (SELECT count(*) FROM seen_files s WHERE s.folder_id = f.id AND s.taken = 0)
         FROM watched_folders f ORDER BY f.is_inbox DESC, f.is_downloads DESC, f.path",
    )?
    .query_map([], |row| {
        Ok(Folder {
            id: row.get(0)?,
            path: PathBuf::from(row.get::<_, String>(1)?),
            is_inbox: row.get(2)?,
            recursive: row.get(3)?,
            problem: row.get(4)?,
            is_downloads: row.get(5)?,
            taken: row.get(6)?,
            left_out: row.get(7)?,
        })
    })?
    .collect()
}

/// Adds a folder to watch. A folder inside the archive's own folder is refused, it would read the
/// archive back into itself.
pub fn add(
    conn: &Connection,
    archive_dir: &Path,
    path: &Path,
    now: Timestamp,
) -> Result<i64, FolderError> {
    if path.starts_with(archive_dir) {
        return Err(FolderError::InsideArchive);
    }
    let text = path.to_string_lossy().into_owned();
    let known: Option<i64> = conn
        .query_row(
            "SELECT id FROM watched_folders WHERE path = ?1",
            [&text],
            |row| row.get(0),
        )
        .optional()?;
    if known.is_some() {
        return Err(FolderError::Known);
    }
    conn.execute(
        "INSERT INTO watched_folders (path, added_at) VALUES (?1, ?2)",
        params![text, now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Stops watching a folder. Its files stay in the archive, the inbox cannot be removed.
pub fn remove(conn: &Connection, id: i64) -> Result<(), FolderError> {
    let inbox: Option<bool> = conn
        .query_row(
            "SELECT is_inbox FROM watched_folders WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    if inbox == Some(true) {
        return Err(FolderError::Inbox);
    }
    conn.execute("DELETE FROM seen_files WHERE folder_id = ?1", [id])?;
    conn.execute("DELETE FROM watched_folders WHERE id = ?1", [id])?;
    Ok(())
}

/// The inbox folder: made on the first start in the documents folder of the system, made again
/// when the owner deleted it. Returns its path.
pub fn ensure_inbox(
    conn: &Connection,
    documents_dir: &Path,
    now: Timestamp,
) -> rusqlite::Result<PathBuf> {
    let kept: Option<String> = conn
        .query_row(
            "SELECT path FROM watched_folders WHERE is_inbox = 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let inbox = match kept {
        Some(kept) => PathBuf::from(kept),
        None => {
            let made = documents_dir.join(INBOX_NAME);
            conn.execute(
                "INSERT INTO watched_folders (path, is_inbox, added_at) VALUES (?1, 1, ?2)
                 ON CONFLICT (path) DO UPDATE SET is_inbox = 1, is_downloads = 0, recursive = 1",
                params![made.to_string_lossy(), now.to_string()],
            )?;
            made
        }
    };
    // A folder that cannot be made shows as not reachable in the list of the folders.
    let _ = std::fs::create_dir_all(&inbox);
    Ok(inbox)
}

/// Moves the inbox to another folder. The old one is no longer watched, its files stay archived.
pub fn move_inbox(conn: &Connection, archive_dir: &Path, path: &Path) -> Result<(), FolderError> {
    if path.starts_with(archive_dir) {
        return Err(FolderError::InsideArchive);
    }
    let tx = conn.unchecked_transaction()?;
    let inbox = path.to_string_lossy();
    tx.execute("DELETE FROM seen_files WHERE folder_id IN (SELECT id FROM watched_folders WHERE is_inbox = 1 AND path <> ?1)", [&inbox])?;
    tx.execute(
        "DELETE FROM watched_folders WHERE is_inbox = 1 AND path <> ?1",
        [&inbox],
    )?;
    // A folder watched already becomes the inbox with what it saw: its row cannot be deleted while it has seen files.
    tx.execute(
        "INSERT INTO watched_folders (path, is_inbox, added_at) VALUES (?1, 1, ?2)
         ON CONFLICT (path) DO UPDATE SET is_inbox = 1",
        params![inbox, Timestamp::now().to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Forgets the files of watched folders that the intake refused because PDFium was missing, so a start that has
/// it takes them again. Their failed jobs go with them. Returns how many.
pub fn forget_refused_without_pdf(conn: &Connection) -> rusqlite::Result<usize> {
    let reason = crate::documents::Refusal::PdfEngineMissing.to_string();
    let tx = conn.unchecked_transaction()?;
    let forgotten = tx.execute(
        "DELETE FROM seen_files WHERE path IN (SELECT path FROM intake_jobs WHERE source = 'folder' AND stage = 'failed' AND error = ?1)",
        [&reason],
    )?;
    tx.execute(
        "DELETE FROM intake_jobs WHERE source = 'folder' AND stage = 'failed' AND error = ?1",
        [&reason],
    )?;
    tx.commit()?;
    Ok(forgotten)
}

/// A file of a folder the archive left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub path: String,
    /// Empty where none was kept.
    pub reason: String,
}

/// The files of a folder left out, by path.
pub fn left_out(conn: &Connection, folder: i64) -> rusqlite::Result<Vec<LeftOut>> {
    conn.prepare(
        "SELECT path, coalesce(verdict, '') FROM seen_files WHERE folder_id = ?1 AND taken = 0 ORDER BY path",
    )?
    .query_map([folder], |row| {
        Ok(LeftOut {
            path: row.get(0)?,
            reason: row.get(1)?,
        })
    })?
    .collect()
}

/// How many files a folder holds and how many of them the archive reads, for the question before adding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileCount {
    pub files: usize,
    pub readable: usize,
}

pub fn count(path: &Path, recursive: bool) -> FileCount {
    let files = files_in(&Folder::unlisted(path, recursive));
    FileCount {
        readable: files.iter().filter(|file| readable(file)).count(),
        files: files.len(),
    }
}

/// Whether the archive reads the file, by its first bytes as the intake tells a type, never by its name alone:
/// a PDF or an image, or a CSV that reads as a statement.
pub fn readable(path: &Path) -> bool {
    use crate::documents::FileType;
    use std::io::Read as _;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = vec![0_u8; HEAD_BYTES];
    let Ok(read) = file.read(&mut head) else {
        return false;
    };
    head.truncate(read);
    let csv = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"));
    if !csv {
        return matches!(
            FileType::detect(&head),
            Some(FileType::Pdf | FileType::Png | FileType::Jpeg | FileType::Webp)
        );
    }
    let small = std::fs::metadata(path).is_ok_and(|meta| meta.len() <= LARGEST_CSV);
    small && std::fs::read(path).is_ok_and(|bytes| FileType::detect(&bytes) == Some(FileType::Csv))
}

/// Whether a file is one to take: not hidden, not a system file, not a download still running.
pub fn wanted(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    !crate::documents::is_hidden(path)
        && !name.starts_with("~$")
        && !UNFINISHED_DOWNLOAD_ENDINGS
            .iter()
            .any(|end| lower.ends_with(end))
}

/// Why a watched folder cannot be read, told apart by the kind of the error: the system refused it, or it is gone.
/// `None` when it can be read.
pub fn access_problem(path: &Path) -> Option<&'static str> {
    match std::fs::read_dir(path) {
        Ok(_) => None,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Some(REFUSED),
        Err(_) => Some(GONE),
    }
}

/// The files of a folder that are new or changed since they were handed to the intake.
pub fn new_files(conn: &Connection, folder: &Folder) -> rusqlite::Result<Vec<PathBuf>> {
    Ok(unseen(folder, &seen_of(conn, folder.id)?))
}

/// What `seen_files` holds of a folder, by path, in one query.
fn seen_of(conn: &Connection, folder: i64) -> rusqlite::Result<HashMap<String, Stamp>> {
    conn.prepare("SELECT path, size_bytes, modified FROM seen_files WHERE folder_id = ?1")?
        .query_map([folder], |row| {
            Ok((
                row.get(0)?,
                Stamp {
                    size_bytes: row.get(1)?,
                    modified: row.get(2)?,
                },
            ))
        })?
        .collect()
}

/// The files on disk of a folder that differ from what was seen. It walks the disk and needs no archive.
fn unseen(folder: &Folder, seen: &HashMap<String, Stamp>) -> Vec<PathBuf> {
    files_in(folder)
        .into_iter()
        .filter(|path| {
            stamp(path).is_some_and(|now| seen.get(path.to_string_lossy().as_ref()) != Some(&now))
        })
        .collect()
}

/// Notes a file as seen in the version it has now. A file that is gone or not on the disk is not noted.
pub fn mark_seen(
    conn: &Connection,
    folder: i64,
    path: &Path,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let Some(seen) = stamp(path) else {
        return Ok(());
    };
    conn.execute(
        "INSERT INTO seen_files (folder_id, path, size_bytes, modified, seen_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (folder_id, path) DO UPDATE SET size_bytes = excluded.size_bytes, modified = excluded.modified, seen_at = excluded.seen_at",
        params![folder, path.to_string_lossy(), seen.size_bytes, seen.modified, now.to_string()],
    )?;
    Ok(())
}

/// What `seen_files` keeps of a look at a file.
pub struct Noted<'a> {
    /// Why it was taken or left out, where a reason was told.
    pub reason: Option<&'a str>,
    /// Whether it was handed to the intake.
    pub taken: bool,
}

pub fn note_verdict(
    conn: &Connection,
    folder: i64,
    path: &Path,
    noted: &Noted<'_>,
) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE seen_files SET verdict = ?3, taken = ?4 WHERE folder_id = ?1 AND path = ?2",
        params![folder, path.to_string_lossy(), noted.reason, noted.taken],
    )
}

/// Whether a file is new or changed since it was handed in. A row that cannot be read counts as none: the file is
/// handed in again, and the archive knows it by its hash.
fn is_new_or_changed(conn: &Connection, folder: &Folder, path: &Path) -> rusqlite::Result<bool> {
    let Some(now) = stamp(path) else {
        return Ok(false);
    };
    let seen: Option<Stamp> = conn
        .query_row(
            "SELECT size_bytes, modified FROM seen_files WHERE folder_id = ?1 AND path = ?2",
            params![folder.id, path.to_string_lossy()],
            |row| {
                Ok(Stamp {
                    size_bytes: row.get(0)?,
                    modified: row.get(1)?,
                })
            },
        )
        .optional()?;
    Ok(seen != Some(now))
}

/// `None` for a folder that answers again.
fn set_problem(conn: &Connection, folder: i64, problem: Option<&str>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE watched_folders SET problem = ?2 WHERE id = ?1",
        params![folder, problem],
    )?;
    Ok(())
}

/// The watched folder a path lies in, the deepest one where folders lie in each other.
fn folder_of<'a>(folders: &'a [Folder], path: &Path) -> Option<&'a Folder> {
    folders
        .iter()
        .filter(|folder| path.starts_with(&folder.path))
        .filter(|folder| folder.recursive || path.parent() == Some(folder.path.as_path()))
        .max_by_key(|folder| folder.path.components().count())
}

fn files_in(folder: &Folder) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(&folder.path, folder.recursive, &mut found);
    found.sort();
    found
}

fn walk(dir: &Path, recursive: bool, found: &mut Vec<PathBuf>) {
    // A folder or an entry that cannot be read holds no file to take. The list of the folders says when the
    // watched folder itself cannot be read.
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        // A linked folder is not walked: a link to a folder above would be walked again and again.
        if entry.file_type().is_ok_and(|kind| kind.is_symlink()) && path.is_dir() {
            continue;
        }
        if path.is_dir() {
            if recursive && wanted(&path) {
                walk(&path, recursive, found);
            }
        } else if wanted(&path) {
            found.push(path);
        }
    }
}

/// `None` for what is no file, is gone or does not lie on the disk.
fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || !on_disk(&meta) {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_millis());
    Some(Stamp {
        // No file is larger than an `i64` counts.
        size_bytes: i64::try_from(meta.len()).unwrap_or(i64::MAX),
        modified: modified.to_string(),
    })
}

/// Whether the content of a file lies on the disk. A placeholder of a cloud (iCloud Drive keeps a file "dataless",
/// OneDrive "recall on data access") is not read, since reading it would wait for the download.
fn on_disk(meta: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt as _;
        const SF_DATALESS: u32 = 0x4000_0000;
        meta.st_flags() & SF_DATALESS == 0
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_OPEN: u32 = 0x4_0000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
        meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) == 0
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = meta;
        true
    }
}

#[cfg(test)]
mod tests;
