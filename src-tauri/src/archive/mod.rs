//! The archive database: one SQLite file with strict tables, checked before the app works on it.

mod atomic;
pub mod counts;
pub mod migrations;
pub mod snapshots;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rusqlite::{Connection, ErrorCode, OpenFlags};

pub(crate) use atomic::{Atomic, atomic};
pub use snapshots::Snapshot;

pub const FILE_NAME: &str = "finanzarchiv.db";

/// A wait for the archive or a hold of it longer than this is a line of the log.
pub const SLOW_LOCK: Duration = Duration::from_millis(200);
/// A checkpoint may hold the file for a moment, so a reading connection waits this long before it gives up.
const READER_BUSY_LIMIT: Duration = Duration::from_secs(2);
/// The migration after which the stored lines of the search are mended once.
const MENDED_SEARCH: u32 = 41;

#[derive(Debug)]
pub struct Archive {
    conn: Connection,
    path: PathBuf,
}

impl Archive {
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// What the app found where its archive should be.
#[derive(Debug)]
pub enum Opened {
    Ready(Archive),
    /// The file exists and SQLite finds it damaged. It stays as it is, the owner restores a snapshot.
    Damaged {
        snapshots: Vec<Snapshot>,
    },
    /// There is no file, but snapshots lie beside its place. No new, empty archive hides them.
    Missing {
        snapshots: Vec<Snapshot>,
    },
    /// The app ended in order: the write-ahead log was written into the file and the connection closed.
    Closed,
}

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("Archiv: Datenbank")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Archiv: Dateisystem")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Migration(#[from] migrations::MigrationError),
    #[error(transparent)]
    Snapshot(#[from] snapshots::SnapshotError),
    #[error("Archiv: Protokoll nicht geleert")]
    CheckpointBusy,
}

/// Opens the archive at `path`: checks it, migrates it, brings what a migration left to do up to date and keeps its
/// snapshots.
pub fn open(path: &Path, now: Timestamp) -> Result<Opened, ArchiveError> {
    open_with(path, now, migrations::MIGRATIONS)
}

/// A seam for the tests of a migration: an archive with the migrations before `number` only, as an older version
/// left it.
#[cfg(test)]
pub fn open_before(path: &Path, now: Timestamp, number: u32) -> Result<Opened, ArchiveError> {
    let before: Vec<(u32, &'static str)> = migrations::MIGRATIONS
        .iter()
        .copied()
        .filter(|(at, _)| *at < number)
        .collect();
    open_with(path, now, &before)
}

fn open_with(
    path: &Path,
    now: Timestamp,
    all_migrations: &[(u32, &'static str)],
) -> Result<Opened, ArchiveError> {
    let file = File {
        path,
        existed: path.exists(),
    };
    let existed = file.existed;
    if let Some(unusable) = unusable(&file)? {
        return Ok(unusable);
    }
    let mut conn = connect(path)?;
    migrate(&mut conn, &file, all_migrations, now)?;
    crate::parties::seed_categories(&conn)?;
    crate::parties::add_shopping_once(&conn)?;
    crate::changes::watch(&conn)?;
    if existed && snapshots::daily_due(&snapshots::list(path)?, now) {
        snapshots::take(&conn, path, snapshots::Reason::Daily, now)?;
    }
    snapshots::prune(path)?;
    Ok(Opened::Ready(Archive {
        conn,
        path: path.to_path_buf(),
    }))
}

/// The file of the archive as the start found it, before a connection could make it.
struct File<'a> {
    path: &'a Path,
    existed: bool,
}

/// What stands in the place of an archive that must not be opened for writing, `None` when it may be.
fn unusable(file: &File<'_>) -> Result<Option<Opened>, ArchiveError> {
    let path = file.path;
    if !file.existed {
        let snapshots = snapshots::list(path)?;
        return Ok((!snapshots.is_empty()).then_some(Opened::Missing { snapshots }));
    }
    if is_whole(path)? {
        return Ok(None);
    }
    Ok(Some(Opened::Damaged {
        snapshots: snapshots::list(path)?,
    }))
}

fn connect(path: &Path) -> Result<Connection, ArchiveError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // The file stays whole on a power cut under WAL, at most the last commits are lost.
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(conn)
}

/// Applies what is pending of `all_migrations`, with a snapshot before it when the archive holds data.
fn migrate(
    conn: &mut Connection,
    file: &File<'_>,
    all_migrations: &[(u32, &'static str)],
    now: Timestamp,
) -> Result<(), ArchiveError> {
    let applied = migrations::applied(conn)?;
    let pending: Vec<_> = all_migrations
        .iter()
        .copied()
        .filter(|(number, _)| *number > applied)
        .collect();
    if file.existed && applied > 0 && !pending.is_empty() {
        snapshots::take(conn, file.path, snapshots::Reason::BeforeMigration, now)?;
    }
    migrations::apply_then(conn, &pending, &mend_search_after)?;
    Ok(())
}

/// The lines of the search are mended in the transaction of their migration, so an app that ends in between never
/// leaves them unmended for good.
fn mend_search_after(number: u32, tx: &Connection) -> rusqlite::Result<()> {
    if number == MENDED_SEARCH {
        crate::search::mend_all(tx)?;
    }
    Ok(())
}

/// `PRAGMA quick_check` on the file opened read-only, so a damaged file is never written to. A file its rights or a
/// lock keep out of reach is an error: it is not known to be damaged, and the start must not offer a snapshot in its
/// place.
fn is_whole(path: &Path) -> rusqlite::Result<bool> {
    let checked = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|conn| conn.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0)));
    match checked {
        Ok(result) => Ok(result == "ok"),
        Err(error) if is_out_of_reach(&error) => Err(error),
        Err(_) => Ok(false),
    }
}

fn is_out_of_reach(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(
            ErrorCode::CannotOpen
                | ErrorCode::PermissionDenied
                | ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
        )
    )
}

/// A connection that only reads, for the commands of the window. In WAL mode it reads beside a writer, so a list
/// never waits for the intake that writes the next document. It cannot write: a command that tries fails.
pub fn open_reader(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.pragma_update(None, "query_only", "ON")?;
    conn.busy_timeout(READER_BUSY_LIMIT)?;
    Ok(conn)
}

/// The archive for a moment. A panic while another thread held it does not end the app: SQLite rolls back what that
/// thread left unfinished when its transaction is dropped, so the archive is taken on as it is.
///
/// A wait for the archive and a hold of it over `SLOW_LOCK` are written to the log as timings, so the log says when
/// one part of the core kept the others waiting.
pub fn lock(archive: &std::sync::Mutex<Opened>) -> Held<'_> {
    let asked = Instant::now();
    let guard = archive
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let waited = asked.elapsed();
    if waited > SLOW_LOCK {
        crate::log::timing("lock.wait", waited);
    }
    Held {
        guard,
        since: Instant::now(),
    }
}

/// The archive while one part of the core holds it. It is free again when this is dropped.
pub struct Held<'a> {
    guard: std::sync::MutexGuard<'a, Opened>,
    since: Instant,
}

impl std::ops::Deref for Held<'_> {
    type Target = Opened;

    fn deref(&self) -> &Opened {
        &self.guard
    }
}

impl std::ops::DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Opened {
        &mut self.guard
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let held = self.since.elapsed();
        if held > SLOW_LOCK {
            crate::log::timing("lock.hold", held);
        }
    }
}

/// The daily snapshot of an archive that stays open, such as an app running in the background for days. Returns
/// whether one was taken.
pub fn daily(archive: &Archive, now: Timestamp) -> Result<bool, snapshots::SnapshotError> {
    if !snapshots::daily_due(&snapshots::list(&archive.path)?, now) {
        return Ok(false);
    }
    snapshots::take(&archive.conn, &archive.path, snapshots::Reason::Daily, now)?;
    snapshots::prune(&archive.path)?;
    Ok(true)
}

/// Ends the archive in order: what the write-ahead log holds goes into `finanzarchiv.db`, the log is emptied and the
/// connection closed, so the one file holds everything and a copy of it alone is whole.
pub fn close(opened: &mut Opened) -> Result<(), ArchiveError> {
    if let Opened::Ready(ready) = &*opened {
        checkpoint(ready.connection())?;
        *opened = Opened::Closed;
    }
    Ok(())
}

/// Writes the write-ahead log into the file and empties it. A reader that still reads an older state keeps the
/// checkpoint from its end: SQLite answers that with a first column of 1, never with an error, so the column is read.
pub fn checkpoint(conn: &Connection) -> Result<(), ArchiveError> {
    let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
    if busy != 0 {
        return Err(ArchiveError::CheckpointBusy);
    }
    Ok(())
}

#[cfg(test)]
mod end_tests;

#[cfg(test)]
mod tests;
