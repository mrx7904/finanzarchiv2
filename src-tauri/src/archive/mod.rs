//! The archive database: one SQLite file with strict tables, checked before the app works on it (FA-04).

pub mod migrations;
pub mod snapshots;

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rusqlite::{Connection, OpenFlags};

pub use snapshots::Snapshot;

pub const FILE_NAME: &str = "finanzarchiv.db";

/// An open, checked and migrated archive.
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
    /// Ended in order at the end of the app (#77): the log was written into the file and the connection closed.
    Closed,
}

/// Ends the archive in order (#77): what the write-ahead log holds goes into `finanzarchiv.db`, the log is emptied and
/// the connection closed, so the one file holds everything and a copy of it alone is whole.
pub fn close(opened: &mut Opened) -> rusqlite::Result<()> {
    if let Opened::Ready(ready) = &*opened {
        checkpoint(ready.connection())?;
    }
    if matches!(opened, Opened::Ready(_)) {
        *opened = Opened::Closed;
    }
    Ok(())
}

/// Writes the write-ahead log into the file and empties it.
pub fn checkpoint(conn: &Connection) -> rusqlite::Result<()> {
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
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
}

/// Opens the archive at `path`: checks it, migrates it and keeps its snapshots.
/// The archive for a moment. A panic while another thread held it does not end the app (#77): SQLite rolls back what
/// that thread left unfinished when its transaction is dropped, so the archive is taken on as it is.
///
/// Since #161 a wait for the archive and a hold of it over `SLOW_LOCK` are written to the log as timings, so the log
/// says when one part of the core kept the others waiting.
pub fn lock(archive: &std::sync::Mutex<Opened>) -> Held<'_> {
    let asked = std::time::Instant::now();
    let guard = archive
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let waited = asked.elapsed();
    if waited > SLOW_LOCK {
        crate::log::timing("lock.wait", waited);
    }
    Held {
        guard,
        since: std::time::Instant::now(),
    }
}

/// From this long on a wait for the archive or a hold of it is worth a line in the log (#161).
pub const SLOW_LOCK: std::time::Duration = std::time::Duration::from_millis(200);

/// The archive while one part of the core holds it. It is free again when this is dropped.
pub struct Held<'a> {
    guard: std::sync::MutexGuard<'a, Opened>,
    since: std::time::Instant,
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

/// A connection that only reads, for the commands of the window (#60). In WAL mode it reads beside a writer, so a list
/// never waits for the intake that writes the next document. It cannot write: a command that tries fails.
pub fn open_reader(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.pragma_update(None, "query_only", "ON")?;
    // A checkpoint may hold the file for a moment.
    conn.busy_timeout(std::time::Duration::from_secs(2))?;
    Ok(conn)
}

/// The migration that brought the search over mended lines (#158).
const MENDED_SEARCH: u32 = 41;

pub fn open(path: &Path, now: Timestamp) -> Result<Opened, ArchiveError> {
    open_with(path, now, migrations::MIGRATIONS)
}

/// An archive with the migrations before `number` only, as an archive of an older version was (tests of a migration).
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
    let existed = path.exists();
    if !existed {
        let snapshots = snapshots::list(path)?;
        if !snapshots.is_empty() {
            return Ok(Opened::Missing { snapshots });
        }
    } else if !is_whole(path) {
        return Ok(Opened::Damaged {
            snapshots: snapshots::list(path)?,
        });
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut conn = Connection::open(path)?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // The file stays whole on a power cut under WAL, at most the last commits are lost.
    conn.pragma_update(None, "synchronous", "NORMAL")?;

    let applied = migrations::applied(&conn)?;
    let pending: Vec<_> = all_migrations
        .iter()
        .copied()
        .filter(|(number, _)| *number > applied)
        .collect();
    if existed && applied > 0 && !pending.is_empty() {
        snapshots::take(&conn, path, snapshots::Reason::BeforeMigration, now)?;
    }
    migrations::apply(&mut conn, &pending)?;
    // #158: the lines stored before the search read mended text are mended once, in one transaction.
    if existed && pending.iter().any(|(number, _)| *number == MENDED_SEARCH) {
        let mending = conn.transaction()?;
        crate::search::mend_all(&mending)?;
        mending.commit()?;
    }
    // The categories of #25 start with their list once, in a new archive and in one of before.
    crate::parties::seed_categories(&conn)?;
    // #121: an archive of before gets "Einkäufe und Elektronik" once, before the rules of a start use it.
    crate::parties::add_shopping_once(&conn)?;
    if existed && snapshots::daily_due(&snapshots::list(path)?, now) {
        snapshots::take(&conn, path, snapshots::Reason::Daily, now)?;
    }
    snapshots::prune(path)?;
    Ok(Opened::Ready(Archive {
        conn,
        path: path.to_path_buf(),
    }))
}

/// The daily snapshot of an archive that stays open, such as an app running in the background for days (#71). Returns
/// whether one was taken.
pub fn daily(archive: &Archive, now: Timestamp) -> Result<bool, snapshots::SnapshotError> {
    if !snapshots::daily_due(&snapshots::list(&archive.path)?, now) {
        return Ok(false);
    }
    snapshots::take(&archive.conn, &archive.path, snapshots::Reason::Daily, now)?;
    snapshots::prune(&archive.path)?;
    Ok(true)
}

/// `PRAGMA quick_check` on the file opened read-only, so a damaged file is never written to.
fn is_whole(path: &Path) -> bool {
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return false;
    };
    conn.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0))
        .is_ok_and(|result| result == "ok")
}

#[cfg(test)]
mod end_tests {
    use super::*;
    use crate::testing;

    fn documents_in(path: &Path) -> i64 {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        // A copy without the log may lack even the tables.
        conn.query_row("SELECT count(*) FROM documents", [], |row| row.get(0))
            .unwrap_or(0)
    }

    fn write_documents(conn: &Connection, count: u32) {
        for number in 0..count {
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
                 VALUES (?1, 'pdf', 'invoice', 'a.pdf', 1, 'dialog', 'x', 'filed')",
                [format!("{number:064x}")],
            )
            .unwrap();
        }
    }

    /// A copy of the one file holds every row once the archive ended in order (#77). Without the end the rows stood
    /// only in the log beside it, as on the Mac on 2026-11-28.
    #[test]
    fn a_copy_of_the_file_alone_is_whole_after_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let mut opened = open(&path, testing::t0()).unwrap();
        let Opened::Ready(ready) = &opened else {
            panic!("not ready")
        };
        write_documents(ready.connection(), 40);

        let copies = tempfile::tempdir().unwrap();
        let before = copies.path().join("vorher.db");
        fs::copy(&path, &before).unwrap();
        assert!(
            documents_in(&before) < 40,
            "the rows stood in the log, not yet in the file"
        );

        close(&mut opened).unwrap();
        assert!(matches!(opened, Opened::Closed));
        let after = copies.path().join("nachher.db");
        fs::copy(&path, &after).unwrap();
        assert_eq!(documents_in(&after), 40);
        let log = path.with_extension("db-wal");
        assert!(!log.exists() || fs::metadata(&log).unwrap().len() == 0);
    }

    #[test]
    fn a_snapshot_writes_the_log_into_the_file_too() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let opened = open(&path, testing::t0()).unwrap();
        let Opened::Ready(ready) = &opened else {
            panic!("not ready")
        };
        write_documents(ready.connection(), 20);
        let log = path.with_extension("db-wal");
        assert!(fs::metadata(&log).unwrap().len() > 0);
        snapshots::take(
            ready.connection(),
            &path,
            snapshots::Reason::Daily,
            testing::t0(),
        )
        .unwrap();
        assert_eq!(fs::metadata(&log).unwrap().len(), 0);
        let copy = dir.path().join("kopie.db");
        fs::copy(&path, &copy).unwrap();
        assert_eq!(documents_in(&copy), 20);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::SignedDuration;
    use std::fs::OpenOptions;

    fn t0() -> Timestamp {
        "2026-11-25T08:00:00Z".parse().unwrap()
    }

    fn later(hours: i64) -> Timestamp {
        t0() + SignedDuration::from_hours(hours)
    }

    fn ready(path: &Path, now: Timestamp) -> Archive {
        match open(path, now).unwrap() {
            Opened::Ready(archive) => archive,
            other => panic!("expected a ready archive, got {other:?}"),
        }
    }

    #[test]
    fn an_archive_open_for_days_takes_its_daily_snapshot_once_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let archive = ready(&path, t0());
        assert!(daily(&archive, t0()).unwrap(), "a new archive has none yet");
        assert!(!daily(&archive, later(23)).unwrap());
        assert!(daily(&archive, later(25)).unwrap());
        assert_eq!(snapshots::list(&path).unwrap().len(), 2);
    }

    fn fill(archive: &Archive, rows: usize) {
        let value = "x".repeat(500);
        for index in 0..rows {
            archive
                .connection()
                .execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                    (format!("k{index}"), &value),
                )
                .unwrap();
        }
    }

    fn schema(archive: &Archive) -> Vec<String> {
        let mut statement = archive
            .connection()
            // The FTS5 index of #62 and its shadow tables are SQLite's own, they cannot be STRICT.
            .prepare("SELECT sql FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'page_lines_fts%' AND name NOT LIKE 'page_lines_mended_fts%' ORDER BY name")
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn a_new_archive_is_strict_with_foreign_keys_and_wal() {
        let dir = tempfile::tempdir().unwrap();
        let archive = ready(&dir.path().join(FILE_NAME), t0());
        let conn = archive.connection();
        assert_eq!(
            migrations::applied(conn).unwrap() as usize,
            migrations::MIGRATIONS.len()
        );
        let tables: Vec<String> = schema(&archive);
        assert!(!tables.is_empty());
        assert!(
            tables.iter().all(|sql| sql.trim_end().ends_with("STRICT")),
            "{tables:?}"
        );
        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        assert!(
            snapshots::list(archive.path()).unwrap().is_empty(),
            "a new archive needs no snapshot"
        );
    }

    #[test]
    fn opening_again_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let first = schema(&ready(&path, t0()));
        let again = ready(&path, later(1));
        assert_eq!(schema(&again), first);
        assert_eq!(
            migrations::applied(again.connection()).unwrap() as usize,
            migrations::MIGRATIONS.len()
        );
    }

    #[test]
    fn a_truncated_file_is_damaged_never_empty_and_stays_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let archive = ready(&path, t0());
        fill(&archive, 400);
        drop(archive);
        let snapshot_count = snapshots::list(&path).unwrap().len();
        let length = fs::metadata(&path).unwrap().len();
        OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(length / 2)
            .unwrap();
        let before = fs::read(&path).unwrap();

        match open(&path, later(30)).unwrap() {
            Opened::Damaged { snapshots } => assert_eq!(snapshots.len(), snapshot_count),
            other => panic!("expected a damaged archive, got {other:?}"),
        }
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "the damaged file must stay as it was"
        );
    }

    #[test]
    fn a_missing_file_beside_snapshots_is_reported_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fill(&ready(&path, t0()), 3);
        drop(ready(&path, later(1)));
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", path.display()));
        }
        match open(&path, later(2)).unwrap() {
            Opened::Missing { snapshots } => assert_eq!(snapshots.len(), 1),
            other => panic!("expected a missing archive, got {other:?}"),
        }
        assert!(
            !path.exists(),
            "no new archive may be created over the snapshots"
        );
    }

    #[test]
    fn one_snapshot_a_day_and_the_newest_ten_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fill(&ready(&path, t0()), 3);
        drop(ready(&path, later(1)));
        drop(ready(&path, later(2)));
        assert_eq!(snapshots::list(&path).unwrap().len(), 1);
        drop(ready(&path, later(25)));
        assert_eq!(snapshots::list(&path).unwrap().len(), 2);
        for day in 2..14 {
            drop(ready(&path, later(day * 24 + 1)));
        }
        let kept = snapshots::list(&path).unwrap();
        assert_eq!(kept.len(), snapshots::KEEP);
        assert_eq!(kept[0].taken_at, later(13 * 24 + 1));
    }

    #[test]
    fn a_snapshot_restores_the_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fill(&ready(&path, t0()), 5);
        drop(ready(&path, later(1)));
        let snapshot = snapshots::list(&path).unwrap().remove(0);
        let copy = Connection::open(&snapshot.path).unwrap();
        let rows: i64 = copy
            .query_row(
                "SELECT count(*) FROM settings WHERE key LIKE 'k%'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows, 5, "the rows filled come back");
    }

    /// #166: an archive of the schema before migration 39 keeps every document, link and booking, and gets `paid_by`.
    #[test]
    fn the_migration_of_paid_by_keeps_every_document_link_and_booking() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let before: Vec<(u32, &'static str)> = migrations::MIGRATIONS
            .iter()
            .copied()
            .filter(|(number, _)| *number < 39)
            .collect();
        let counts = |conn: &Connection| -> Vec<i64> {
            ["documents", "bookings", "links", "parties", "field_values"]
                .iter()
                .map(|table| {
                    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })
                    .unwrap()
                })
                .collect()
        };
        let filled = {
            let Opened::Ready(old) = open_with(&path, t0(), &before).unwrap() else {
                panic!("not ready")
            };
            let conn = old.connection();
            assert!(
                conn.prepare("SELECT 1 FROM paid_by").is_err(),
                "the schema before has no payer"
            );
            conn.execute_batch(
                "INSERT INTO parties (name, created_at) VALUES ('Erika Beispiel', 'x'), ('Beispiel Reisen', 'x');
                 INSERT INTO accounts (name, created_at) VALUES ('Girokonto', 'x');
                 INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
                 VALUES ('0000000000000000000000000000000000000000000000000000000000000001', 'pdf', 'invoice', 'r1.pdf', 1, 'dialog', '2026-03-02T08:00:00Z', 'filed', 2),
                        ('0000000000000000000000000000000000000000000000000000000000000002', 'pdf', 'invoice', 'r2.pdf', 1, 'dialog', '2026-03-04T08:00:00Z', 'filed', 2);
                 INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (1, 'gross', '480,00', '48000', 'code:5', 'x');
                 INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id)
                 VALUES (1, 0, '2026-03-10', -48000, 'Lastschrift', 'Beispiel Reisen GmbH', 'R-1', 2),
                        (1, 1, '2026-03-20', -20000, 'Überweisung', 'Erika Beispiel', 'Reise', 1);
                 INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (1, 1, -48000, 'link.party-amount:1', '{}', 'x');",
            )
            .unwrap();
            counts(conn)
        };
        assert_eq!(filled, [2, 2, 1, 2, 1]);

        let archive = ready(&path, later(1));
        let conn = archive.connection();
        assert!(migrations::applied(conn).unwrap() >= 39);
        assert_eq!(counts(conn), filled);
        let link: (i64, i64, i64, String, Option<String>) = conn
            .query_row(
                "SELECT document_id, booking_id, cents, rule, undone_at FROM links",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            link,
            (1, 1, -48_000, "link.party-amount:1".to_owned(), None)
        );
        let payers: i64 = conn
            .query_row("SELECT count(*) FROM paid_by", [], |row| row.get(0))
            .unwrap();
        assert_eq!(payers, 0, "nobody is a payer before the owner says so");
        // The new table takes a decision on the documents of before.
        conn.execute(
            "INSERT INTO paid_by (document_id, party_id, rule, inputs, decided_at) VALUES (2, 1, 'paid-by.owner:1', '{}', 'x')",
            [],
        )
        .unwrap();
        assert!(
            conn.execute(
                "INSERT INTO paid_by (document_id, party_id, rule, inputs, decided_at) VALUES (2, 1, 'paid-by.owner:1', '{}', 'x')",
                [],
            )
            .is_err(),
            "one payer at a time"
        );
    }

    /// #167: an archive of the schema before migration 40 keeps every document, link and payer, and gets
    /// `paid_outside`.
    #[test]
    fn the_migration_of_paid_outside_keeps_every_document_link_and_payer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let before: Vec<(u32, &'static str)> = migrations::MIGRATIONS
            .iter()
            .copied()
            .filter(|(number, _)| *number < 40)
            .collect();
        let counts = |conn: &Connection| -> Vec<i64> {
            ["documents", "bookings", "links", "paid_by", "field_values"]
                .iter()
                .map(|table| {
                    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })
                    .unwrap()
                })
                .collect()
        };
        let filled = {
            let Opened::Ready(old) = open_with(&path, t0(), &before).unwrap() else {
                panic!("not ready")
            };
            let conn = old.connection();
            assert!(
                conn.prepare("SELECT 1 FROM paid_outside").is_err(),
                "the schema before has no such decision"
            );
            conn.execute_batch(
                "INSERT INTO parties (name, created_at) VALUES ('Erika Beispiel', 'x'), ('Muster Pension', 'x');
                 INSERT INTO accounts (name, created_at) VALUES ('Girokonto', 'x');
                 INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
                 VALUES ('0000000000000000000000000000000000000000000000000000000000000001', 'pdf', 'invoice', 'r1.pdf', 1, 'dialog', '2026-03-02T08:00:00Z', 'filed', 2),
                        ('0000000000000000000000000000000000000000000000000000000000000002', 'pdf', 'invoice', 'r2.pdf', 1, 'dialog', '2026-03-04T08:00:00Z', 'filed', 2),
                        ('0000000000000000000000000000000000000000000000000000000000000003', 'pdf', 'invoice', 'r3.pdf', 1, 'dialog', '2026-03-06T08:00:00Z', 'filed', 2);
                 INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (3, 'gross', '180,00', '18000', 'code:5', 'x');
                 INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id)
                 VALUES (1, 0, '2026-03-10', -48000, 'Lastschrift', 'Muster Pension', 'R-1', 2);
                 INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (1, 1, -48000, 'link.party-amount:1', '{}', 'x');
                 INSERT INTO paid_by (document_id, party_id, rule, inputs, decided_at) VALUES (2, 1, 'paid-by.owner:1', '{}', 'x');",
            )
            .unwrap();
            counts(conn)
        };
        assert_eq!(filled, [3, 1, 1, 1, 1]);

        let archive = ready(&path, later(1));
        let conn = archive.connection();
        assert!(migrations::applied(conn).unwrap() >= 40);
        assert_eq!(counts(conn), filled);
        let marked: i64 = conn
            .query_row("SELECT count(*) FROM paid_outside", [], |row| row.get(0))
            .unwrap();
        assert_eq!(
            marked, 0,
            "nothing is paid outside before the owner says so"
        );
        // The new table takes a decision on a document of before, one at a time, and no amount of nothing.
        let insert = "INSERT INTO paid_outside (document_id, cents, day, rule, inputs, decided_at) VALUES (3, ?1, '2026-03-06', 'paid-outside.owner:1', '{}', 'x')";
        assert!(conn.execute(insert, [0]).is_err(), "an amount above zero");
        conn.execute(insert, [18_000]).unwrap();
        assert!(
            conn.execute(insert, [18_000]).is_err(),
            "one decision at a time"
        );
    }

    #[test]
    fn a_migration_of_an_archive_with_data_takes_a_snapshot_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let first: &[(u32, &str)] = &[(1, "CREATE TABLE a (x INTEGER) STRICT;")];
        let both: &[(u32, &str)] = &[first[0], (2, "CREATE TABLE b (y INTEGER) STRICT;")];
        assert!(matches!(
            open_with(&path, t0(), first).unwrap(),
            Opened::Ready(_)
        ));
        // Within the same day, so only the migration can be the reason for a snapshot.
        let opened = open_with(&path, later(1), both).unwrap();
        assert!(matches!(opened, Opened::Ready(_)));
        let names: Vec<String> = snapshots::list(&path)
            .unwrap()
            .iter()
            .filter_map(|s| {
                s.path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_owned)
            })
            .collect();
        assert!(
            names.iter().any(|n| n.ends_with("-vor-migration.db")),
            "{names:?}"
        );
    }
}
