//! Watched folders and the inbox folder (FA-32, #27): a file saved into a watched folder goes through
//! the intake as if it was dropped, once its size has stood still. Nothing in a folder is moved,
//! renamed or deleted (knowledge/decision-folders.md).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use crate::archive::Opened;
use crate::documents::Source;
use crate::intake::Intake;

/// The name of the inbox folder in the documents folder of the system (the owner, 2026-11-26).
pub const INBOX_NAME: &str = "Finanzarchiv Eingang";
/// How long a file's size and time of change must stand still before it is taken.
pub const SETTLE: Duration = Duration::from_secs(2);
/// The verdict of a file whose type the archive does not read (#78): it makes no job.
pub const OTHER_KIND: &str = "andere Art";
/// Above this many files "Ordner hinzufügen …" asks first (#78).
pub const ASK_ABOVE: usize = 1_000;
/// How many settled files one hold of the lock of the archive looks at (#78), so no command waits long.
pub const PORTION: usize = 100;
/// A CSV larger than this is no statement of a bank and is not read to tell.
const LARGEST_CSV: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: i64,
    pub path: PathBuf,
    pub is_inbox: bool,
    pub recursive: bool,
    pub problem: Option<String>,
    /// The downloads of the system: only what looks like a document of money is taken (#28).
    pub is_downloads: bool,
    /// The files handed to the intake and those left out (#78).
    pub taken: u32,
    pub left_out: u32,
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

/// Forgets the files of watched folders that the intake refused because PDFium was missing (#82), so a start that has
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

/// The files of a folder left out, with their reason (#78), by path.
pub fn left_out(conn: &Connection, folder: i64) -> rusqlite::Result<Vec<(String, String)>> {
    conn.prepare(
        "SELECT path, coalesce(verdict, '') FROM seen_files WHERE folder_id = ?1 AND taken = 0 ORDER BY path",
    )?
    .query_map([folder], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

/// Whether the archive reads the file, by its first bytes as the intake tells a type, never by its name alone (#78):
/// a PDF or an image, or a CSV that reads as a statement.
pub fn readable(path: &Path) -> bool {
    use std::io::Read as _;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = vec![0_u8; 1024];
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
            crate::documents::FileType::detect(&head),
            Some(
                crate::documents::FileType::Pdf
                    | crate::documents::FileType::Png
                    | crate::documents::FileType::Jpeg
                    | crate::documents::FileType::Webp
            )
        );
    }
    let small = std::fs::metadata(path).is_ok_and(|meta| meta.len() <= LARGEST_CSV);
    small
        && std::fs::read(path).is_ok_and(|bytes| {
            crate::documents::FileType::detect(&bytes) == Some(crate::documents::FileType::Csv)
        })
}

/// How many files a folder holds and how many of them the archive reads, for the question before adding it (#78).
pub fn count(path: &Path, recursive: bool) -> (usize, usize) {
    let folder = Folder {
        id: 0,
        path: path.to_owned(),
        is_inbox: false,
        recursive,
        problem: None,
        is_downloads: false,
        taken: 0,
        left_out: 0,
    };
    let files = files_in(&folder);
    let readable = files.iter().filter(|file| readable(file)).count();
    (files.len(), readable)
}

/// What a watched folder says when the system refuses it (#79): the way to allow it, in at most three steps.
pub const REFUSED: &str = if cfg!(target_os = "macos") {
    "macOS erlaubt den Zugriff auf diesen Ordner nicht: Systemeinstellungen › Datenschutz & Sicherheit › Dateien und Ordner, dort Finanzarchiv erlauben, dann „Erneut prüfen“."
} else {
    "Das System erlaubt den Zugriff auf diesen Ordner nicht. Erlaube ihn in den Einstellungen des Ordners, dann „Erneut prüfen“."
};
/// What a watched folder says when it is gone or cannot be reached otherwise.
pub const GONE: &str = "Der Ordner ist nicht erreichbar.";

/// Why a watched folder cannot be read, told apart by the kind of the error: the system refused it, or it is gone.
/// `None` when it can be read.
pub fn access_problem(path: &Path) -> Option<&'static str> {
    match std::fs::read_dir(path) {
        Ok(_) => None,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Some(REFUSED),
        Err(_) => Some(GONE),
    }
}

/// Whether the content of a file lies on the disk. A placeholder of a cloud (iCloud Drive keeps a file "dataless",
/// OneDrive "recall on data access") is not read, since reading it would wait for the download (#78).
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
    let path: Option<String> = conn
        .query_row(
            "SELECT path FROM watched_folders WHERE is_inbox = 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let path = match path {
        Some(path) => PathBuf::from(path),
        None => {
            let path = documents_dir.join(INBOX_NAME);
            conn.execute(
                "INSERT INTO watched_folders (path, is_inbox, added_at) VALUES (?1, 1, ?2)
                 ON CONFLICT (path) DO UPDATE SET is_inbox = 1",
                params![path.to_string_lossy(), now.to_string()],
            )?;
            path
        }
    };
    let _ = std::fs::create_dir_all(&path);
    Ok(path)
}

/// Moves the inbox to another folder. The old one is no longer watched, its files stay archived.
pub fn move_inbox(conn: &Connection, archive_dir: &Path, path: &Path) -> Result<(), FolderError> {
    if path.starts_with(archive_dir) {
        return Err(FolderError::InsideArchive);
    }
    let tx = conn.unchecked_transaction()?;
    let path = path.to_string_lossy();
    tx.execute("DELETE FROM seen_files WHERE folder_id IN (SELECT id FROM watched_folders WHERE is_inbox = 1 AND path <> ?1)", [&path])?;
    tx.execute(
        "DELETE FROM watched_folders WHERE is_inbox = 1 AND path <> ?1",
        [&path],
    )?;
    // A folder watched already becomes the inbox with what it saw (#143); deleting it failed on its
    // seen files.
    tx.execute(
        "INSERT INTO watched_folders (path, is_inbox, added_at) VALUES (?1, 1, ?2)
         ON CONFLICT (path) DO UPDATE SET is_inbox = 1",
        params![path, Timestamp::now().to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Whether a file is one to take: not hidden, not a system file, not a download still running.
pub fn wanted(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    !crate::documents::is_hidden(path)
        && !name.starts_with("~$")
        && ![
            ".crdownload",
            ".part",
            ".partial",
            ".download",
            ".tmp",
            ".opdownload",
        ]
        .iter()
        .any(|end| lower.ends_with(end))
}

/// What identifies a version of a file: its size and its time of change.
fn stamp(path: &Path) -> Option<(u64, String)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || !on_disk(&meta) {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_millis());
    Some((meta.len(), modified.to_string()))
}

fn files_in(folder: &Folder) -> Vec<PathBuf> {
    fn walk(dir: &Path, recursive: bool, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            // A linked folder is not walked (#143): a link to a folder above walked it again and again.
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
    let mut found = Vec::new();
    walk(&folder.path, folder.recursive, &mut found);
    found.sort();
    found
}

/// What `seen_files` holds of a folder: the size and time of change of each path, in one query.
pub fn seen_of(conn: &Connection, folder: i64) -> rusqlite::Result<HashMap<String, (i64, String)>> {
    conn.prepare("SELECT path, size_bytes, modified FROM seen_files WHERE folder_id = ?1")?
        .query_map([folder], |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
        })?
        .collect()
}

/// The files on disk of a folder that differ from what was seen: walked without the archive (#78).
pub fn unseen(folder: &Folder, seen: &HashMap<String, (i64, String)>) -> Vec<PathBuf> {
    files_in(folder)
        .into_iter()
        .filter(|path| {
            stamp(path).is_some_and(|(size, modified)| {
                seen.get(path.to_string_lossy().as_ref())
                    != Some(&(i64::try_from(size).unwrap_or(i64::MAX), modified))
            })
        })
        .collect()
}

/// The files of a folder not handed to the intake in this version yet.
pub fn new_files(conn: &Connection, folder: &Folder) -> rusqlite::Result<Vec<PathBuf>> {
    Ok(unseen(folder, &seen_of(conn, folder.id)?))
}

pub fn mark_seen(
    conn: &Connection,
    folder: i64,
    path: &Path,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let Some((size, modified)) = stamp(path) else {
        return Ok(());
    };
    conn.execute(
        "INSERT INTO seen_files (folder_id, path, size_bytes, modified, seen_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (folder_id, path) DO UPDATE SET size_bytes = excluded.size_bytes, modified = excluded.modified, seen_at = excluded.seen_at",
        params![folder, path.to_string_lossy(), i64::try_from(size).unwrap_or(i64::MAX), modified, now.to_string()],
    )?;
    Ok(())
}

/// Marks a folder that is gone, or answers again.
fn set_problem(conn: &Connection, folder: i64, problem: Option<&str>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE watched_folders SET problem = ?2 WHERE id = ?1",
        params![folder, problem],
    )?;
    Ok(())
}

/// The folder a path lies in, of the watched ones.
fn folder_of<'a>(folders: &'a [Folder], path: &Path) -> Option<&'a Folder> {
    folders
        .iter()
        .filter(|folder| path.starts_with(&folder.path))
        .filter(|folder| folder.recursive || path.parent() == Some(folder.path.as_path()))
        .max_by_key(|folder| folder.path.components().count())
}

/// A file waiting for its size to stand still: what it was at the last look, and since when.
type Pending = (Option<(u64, String)>, Instant);

/// The watcher of the running app: the system's notifications of the folders, a list of files
/// waiting for their size to stand still, and a round that hands the settled ones to the intake.
pub struct Watcher {
    archive: Arc<Mutex<Opened>>,
    intake: Arc<Intake>,
    pending: Mutex<HashMap<PathBuf, Pending>>,
    pdfium: Option<&'static crate::pdf::Pdfium>,
    model: Option<Arc<dyn crate::ollama::LocalModel>>,
    system: Mutex<Option<notify::RecommendedWatcher>>,
    /// Whether the system's watcher runs; the tests give its reports themselves (#83).
    listens: bool,
    /// Each watched folder as kept and as the system resolves it (behind a link, as the temporary folder of macOS).
    roots: Mutex<Vec<(PathBuf, PathBuf)>>,
}

/// A reported path in the spelling of its watched folder: the system may report a folder reached through a link in
/// its resolved form, which `folder_of` and `seen_files` would not know (#83).
pub fn own_spelling(path: &Path, roots: &[(PathBuf, PathBuf)]) -> PathBuf {
    for (kept, resolved) in roots {
        if !path.starts_with(kept)
            && let Ok(rest) = path.strip_prefix(resolved)
        {
            return kept.join(rest);
        }
    }
    path.to_owned()
}

impl Watcher {
    pub fn new(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        pdfium: Option<&'static crate::pdf::Pdfium>,
        model: Option<Arc<dyn crate::ollama::LocalModel>>,
    ) -> Arc<Self> {
        Self::made(archive, intake, pdfium, model, true)
    }

    /// A watcher without the system's reports, for the tests (#83): a test gives them by [`Watcher::reported`].
    pub fn without_reports(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        pdfium: Option<&'static crate::pdf::Pdfium>,
        model: Option<Arc<dyn crate::ollama::LocalModel>>,
    ) -> Arc<Self> {
        Self::made(archive, intake, pdfium, model, false)
    }

    fn made(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        pdfium: Option<&'static crate::pdf::Pdfium>,
        model: Option<Arc<dyn crate::ollama::LocalModel>>,
        listens: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            archive,
            intake,
            pending: Mutex::new(HashMap::new()),
            pdfium,
            model,
            system: Mutex::new(None),
            listens,
            roots: Mutex::new(Vec::new()),
        })
    }

    /// What the system reports of new or changed files. A file already waiting keeps its wait: a late report must not
    /// start it again, the stamp of each round tells a real change (#83).
    pub fn reported(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let roots = self
            .roots
            .lock()
            .map(|roots| roots.clone())
            .unwrap_or_default();
        if let Ok(mut pending) = self.pending.lock() {
            for path in paths {
                let path = own_spelling(&path, &roots);
                if wanted(&path) {
                    pending.entry(path).or_insert((None, Instant::now()));
                }
            }
        }
    }

    fn folders(&self) -> Vec<Folder> {
        let Ok(guard) = self.archive.lock() else {
            return Vec::new();
        };
        let Opened::Ready(ready) = &*guard else {
            return Vec::new();
        };
        list(ready.connection()).unwrap_or_default()
    }

    /// Watches the folders as they are now: at start and after every change of the list. Every
    /// folder is read once, so what came while the app was closed is found too.
    pub fn refresh(self: &Arc<Self>) {
        let folders = self.folders();
        // What was seen of each folder, read in one short hold of the lock; the walk of the disk runs without it (#78).
        let seen: HashMap<i64, HashMap<String, (i64, String)>> = {
            let Ok(guard) = self.archive.lock() else {
                return;
            };
            let Opened::Ready(ready) = &*guard else {
                return;
            };
            folders
                .iter()
                .map(|folder| {
                    (
                        folder.id,
                        seen_of(ready.connection(), folder.id).unwrap_or_default(),
                    )
                })
                .collect()
        };
        if let Ok(mut roots) = self.roots.lock() {
            *roots = folders
                .iter()
                .filter_map(|folder| {
                    Some((
                        folder.path.clone(),
                        std::fs::canonicalize(&folder.path).ok()?,
                    ))
                })
                .collect();
        }
        let mut watcher = if self.listens {
            let me = Arc::clone(self);
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event
                    && (event.kind.is_create() || event.kind.is_modify())
                {
                    me.reported(event.paths);
                }
            })
            .ok()
        } else {
            None
        };
        let mut problems = Vec::new();
        for folder in &folders {
            let problem = access_problem(&folder.path);
            let reachable = problem.is_none();
            let watched = reachable
                && (!self.listens
                    || watcher.as_mut().is_some_and(|watcher| {
                        use notify::Watcher as _;
                        let mode = if folder.recursive {
                            notify::RecursiveMode::Recursive
                        } else {
                            notify::RecursiveMode::NonRecursive
                        };
                        watcher.watch(&folder.path, mode).is_ok()
                    }));
            problems.push((folder.id, problem.or((!watched).then_some(GONE))));
            if reachable {
                let files = unseen(folder, seen.get(&folder.id).unwrap_or(&HashMap::new()));
                if let Ok(mut pending) = self.pending.lock() {
                    for path in files {
                        pending.entry(path).or_insert((None, Instant::now()));
                    }
                }
            }
        }
        if let Ok(guard) = self.archive.lock()
            && let Opened::Ready(ready) = &*guard
        {
            for (folder, problem) in problems {
                let _ = set_problem(ready.connection(), folder, problem);
            }
        }
        if let Ok(mut system) = self.system.lock() {
            *system = watcher;
        }
    }

    /// One round: the files whose size and time stood still since the last round go to the intake.
    pub fn tick(&self) -> usize {
        let settled: Vec<PathBuf> = {
            let Ok(mut pending) = self.pending.lock() else {
                return 0;
            };
            let mut settled = Vec::new();
            pending.retain(|path, (last, since)| {
                let now = stamp(path);
                if now.is_none() {
                    return false;
                }
                if *last == now && since.elapsed() >= SETTLE {
                    settled.push(path.clone());
                    return false;
                }
                if *last != now {
                    *last = now;
                    *since = Instant::now();
                }
                true
            });
            settled
        };
        if settled.is_empty() {
            return 0;
        }
        let folders = self.folders();
        // The files are looked at first, outside the lock: reading a PDF or asking the model takes time. A file of a
        // type the archive does not read makes no job (#78); the downloads keep their own choice (#28).
        let verdicts: Vec<(PathBuf, Option<crate::downloads::Verdict>)> = settled
            .into_iter()
            .map(|path| {
                let verdict = match folder_of(&folders, &path) {
                    Some(folder) if folder.is_downloads => Some(crate::downloads::select(
                        self.pdfium,
                        self.model.as_deref(),
                        &path,
                    )),
                    _ if !readable(&path) => Some(crate::downloads::Verdict {
                        take: false,
                        reason: OTHER_KIND.to_owned(),
                    }),
                    _ => None,
                };
                (path, verdict)
            })
            .collect();
        let mut taken = 0;
        // In portions, so a first reading of many files never holds the archive long (#78).
        for portion in verdicts.chunks(PORTION) {
            let guard = crate::archive::lock(&self.archive);
            let Opened::Ready(ready) = &*guard else {
                break;
            };
            // One transaction per portion: a commit per file would wait for the disk each time.
            let Ok(tx) = ready.connection().unchecked_transaction() else {
                break;
            };
            let mut portion_taken = Vec::new();
            for (path, verdict) in portion {
                let Some(folder) = folder_of(&folders, path) else {
                    continue;
                };
                // A file handed in before and unchanged since is not handed again.
                if new_files_contains(&tx, folder, path) {
                    let _ = mark_seen(&tx, folder.id, path, Timestamp::now());
                    let take = verdict.as_ref().is_none_or(|verdict| verdict.take);
                    let _ = tx.execute(
                        "UPDATE seen_files SET verdict = ?3, taken = ?4 WHERE folder_id = ?1 AND path = ?2",
                        params![
                            folder.id,
                            path.to_string_lossy(),
                            verdict.as_ref().map(|verdict| verdict.reason.clone()),
                            take
                        ],
                    );
                    if take {
                        portion_taken.push(path.clone());
                    }
                }
            }
            // The jobs are written with the marks (#143): a file marked as seen always has its job, also
            // when the app ends before the last portion.
            if !portion_taken.is_empty()
                && crate::intake::jobs::enqueue(
                    &tx,
                    &portion_taken,
                    Source::Folder,
                    Timestamp::now(),
                )
                .is_err()
            {
                crate::log::problem("Dateien eines Ordners kamen nicht in den Eingang");
                continue;
            }
            if tx.commit().is_err() {
                crate::log::problem("Die gesehenen Dateien eines Ordners ließen sich nicht merken");
                continue;
            }
            taken += portion_taken.len();
            drop(guard);
            // The lock is not fair: taken again at once, a command that waits for it would lose every time.
            std::thread::sleep(Duration::from_millis(2));
        }
        if taken > 0 {
            self.intake.wake();
        }
        taken
    }

    /// Runs the rounds until the app ends.
    pub fn start(self: &Arc<Self>) {
        let me = Arc::clone(self);
        // The first reading runs on the watcher's own thread, so the first view never waits for it (#78).
        std::thread::spawn(move || {
            me.refresh();
            loop {
                std::thread::sleep(Duration::from_millis(700));
                me.tick();
            }
        });
    }
}

fn new_files_contains(conn: &Connection, folder: &Folder, path: &Path) -> bool {
    let Some((size, modified)) = stamp(path) else {
        return false;
    };
    let seen: Option<(i64, String)> = conn
        .query_row(
            "SELECT size_bytes, modified FROM seen_files WHERE folder_id = ?1 AND path = ?2",
            params![folder.id, path.to_string_lossy()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();
    seen != Some((i64::try_from(size).unwrap_or(i64::MAX), modified))
}

#[cfg(test)]
mod tests;
