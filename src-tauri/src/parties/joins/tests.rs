use super::*;
use crate::parties::assign;
use crate::parties::tests::{bookings, party, ready};
use crate::testing;

/// Two parties of a bakery, each with a booking, that the reading keeps apart.
fn two_bakeries(conn: &Connection) -> (i64, i64) {
    let ids = bookings(
        conn,
        &[
            ("Muster Bäckerei", "Brot"),
            ("Bäckerei Muster Filiale 2", "Brot"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    (party(conn, ids[1]).unwrap(), party(conn, ids[0]).unwrap())
}

/// What a party holds besides its spellings, bookings and documents.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    paid_by: Vec<i64>,
    move_rules: Vec<i64>,
    needs_no_document: i64,
    recurring_none: Vec<String>,
}

fn what_the_owner_said(conn: &Connection, party: i64) -> Held {
    let ids = |sql: &str| -> Vec<i64> {
        conn.prepare(sql)
            .unwrap()
            .query_map([party], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let needs: i64 = conn
        .query_row(
            "SELECT needs_no_document FROM parties WHERE id = ?1",
            [party],
            |row| row.get(0),
        )
        .unwrap();
    let none: Vec<String> = conn
        .prepare("SELECT incoming || ' ' || rhythm || ' ' || since FROM recurring_none WHERE party_id = ?1 ORDER BY 1")
        .unwrap()
        .query_map([party], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    Held {
        paid_by: ids("SELECT id FROM paid_by WHERE party_id = ?1 ORDER BY id"),
        move_rules: ids("SELECT id FROM move_rules WHERE party_id = ?1 ORDER BY id"),
        needs_no_document: needs,
        recurring_none: none,
    }
}

#[test]
fn rueckgaengig_of_a_join_gives_back_all_the_join_took() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (from, into) = two_bakeries(conn);
    conn.execute_batch(&format!(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at)
             VALUES (printf('%064d', 1), 'pdf', 'invoice', 'a', 1, 'dialog', 'x');
         INSERT INTO paid_by (document_id, party_id, rule, inputs, decided_at)
             VALUES (last_insert_rowid(), {from}, 'owner', '{{}}', 'x');
         INSERT INTO move_rules (account_id, party_id, since_day, created_at)
             VALUES ((SELECT min(account_id) FROM bookings), {from}, '2026-01-01', 'x');
         UPDATE parties SET needs_no_document = 1 WHERE id = {from};
         INSERT INTO recurring_none (party_id, incoming, rhythm, since, decided_at)
             VALUES ({from}, 0, 'monthly', '2026-01-01', 'x'), ({into}, 1, 'yearly', '2025-01-01', 'x');"
    ))
    .unwrap();
    let (from_before, into_before) = (
        what_the_owner_said(conn, from),
        what_the_owner_said(conn, into),
    );

    let merged = merge(conn, from, into, testing::t0()).unwrap();
    assert_ne!(what_the_owner_said(conn, into), into_before);
    undo(conn, merged, testing::t0()).unwrap();

    assert_eq!(what_the_owner_said(conn, from), from_before);
    assert_eq!(what_the_owner_said(conn, into), into_before);
}

#[test]
fn a_join_whose_record_cannot_be_read_is_not_taken_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (from, into) = two_bakeries(conn);
    let merged = merge(conn, from, into, testing::t0()).unwrap();
    conn.execute(
        "UPDATE corrections SET detail = 'kein JSON' WHERE id = ?1",
        [merged],
    )
    .unwrap();

    assert!(undo(conn, merged, testing::t0()).is_err());
    let undone: Option<String> = conn
        .query_row(
            "SELECT undone_at FROM corrections WHERE id = ?1",
            [merged],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(undone, None);
}
