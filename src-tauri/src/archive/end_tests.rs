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

#[test]
fn a_checkpoint_a_reader_keeps_from_its_end_is_no_whole_close() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let mut opened = open(&path, testing::t0()).unwrap();
    let Opened::Ready(ready) = &opened else {
        panic!("not ready")
    };
    write_documents(ready.connection(), 5);
    let reader = open_reader(&path).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    let _: i64 = reader
        .query_row("SELECT count(*) FROM documents", [], |row| row.get(0))
        .unwrap();
    let Opened::Ready(ready) = &opened else {
        panic!("not ready")
    };
    ready
        .connection()
        .execute("DELETE FROM documents", [])
        .unwrap();

    assert!(close(&mut opened).is_err());
    assert!(matches!(opened, Opened::Ready(_)), "the archive stays open");
}
