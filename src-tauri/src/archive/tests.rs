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
        // The FTS5 index and its shadow tables are SQLite's own, they cannot be STRICT.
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
fn a_file_another_holds_locked_is_an_error_and_never_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let holder = Connection::open(&path).unwrap();
    holder
        .execute_batch(
            "CREATE TABLE t (x INTEGER); PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; INSERT INTO t VALUES (1);",
        )
        .unwrap();

    let opened = open(&path, t0());

    assert!(opened.is_err(), "expected an error, got {opened:?}");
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

fn settings_kept(conn: &Connection) -> Vec<String> {
    let mut statement = conn
        .prepare("SELECT key FROM settings WHERE key LIKE 'probe-%' ORDER BY key")
        .unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn put(conn: &Connection, key: &str) {
    conn.execute("INSERT INTO settings (key, value) VALUES (?1, 'x')", [key])
        .unwrap();
}

#[test]
fn an_atomic_that_commits_keeps_its_rows() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(&dir.path().join(FILE_NAME), t0());
    let conn = archive.connection();
    let change = atomic(conn).unwrap();
    put(&change, "probe-a");
    change.commit().unwrap();
    assert!(
        conn.is_autocommit(),
        "the outermost guard ends its transaction"
    );
    assert_eq!(settings_kept(conn), ["probe-a"]);
}

#[test]
fn a_dropped_atomic_keeps_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(&dir.path().join(FILE_NAME), t0());
    let conn = archive.connection();
    {
        let change = atomic(conn).unwrap();
        put(&change, "probe-a");
    }
    assert!(conn.is_autocommit());
    assert!(settings_kept(conn).is_empty());
}

#[test]
fn an_inner_atomic_that_fails_leaves_the_outer_one_whole() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(&dir.path().join(FILE_NAME), t0());
    let conn = archive.connection();
    let outer = atomic(conn).unwrap();
    put(&outer, "probe-outer");
    {
        let inner = atomic(&outer).unwrap();
        put(&inner, "probe-inner");
    }
    put(&outer, "probe-after");
    outer.commit().unwrap();
    assert!(conn.is_autocommit());
    assert_eq!(settings_kept(conn), ["probe-after", "probe-outer"]);
}

#[test]
fn an_atomic_nests_inside_another() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(&dir.path().join(FILE_NAME), t0());
    let conn = archive.connection();
    conn.execute(
        "INSERT INTO parties (name, created_at) VALUES ('Probe Laden', 'x')",
        [],
    )
    .unwrap();
    let party = conn.last_insert_rowid();
    let corrections = |conn: &Connection| -> i64 {
        conn.query_row("SELECT count(*) FROM corrections", [], |row| row.get(0))
            .unwrap()
    };
    {
        let outer = atomic(conn).unwrap();
        crate::parties::overview::set_category(&outer, party, None, t0()).unwrap();
        assert_eq!(
            corrections(&outer),
            1,
            "the inner change commits into the outer one"
        );
    }
    assert_eq!(
        corrections(conn),
        0,
        "the outer one dropped takes the inner one back"
    );
    let outer = atomic(conn).unwrap();
    crate::parties::overview::set_category(&outer, party, None, t0()).unwrap();
    outer.commit().unwrap();
    assert_eq!(corrections(conn), 1);
}
