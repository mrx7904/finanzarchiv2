//! What the tests of the first stage stand up: an invented archive with a current account and its statement,
//! parties, bookings, invoices and a depot, and the one check they share.

use jiff::civil::{Date, date};
use rusqlite::{Connection, params};

use super::tests::{changed, made};
use super::{Action, Actor, keep, undo};
use crate::hand::HandKind;
use crate::testing::{account_by_hand, every_row, t0};

/// Runs `change` as one change of the window, takes it back, and checks that every table stands as before, row by
/// row. Answers the change.
pub(super) fn taken_back_whole<T: std::fmt::Debug, E: std::fmt::Debug>(
    conn: &Connection,
    action: Action,
    change: impl FnOnce(&Connection) -> Result<T, E>,
) -> i64 {
    let before = every_row(conn);
    let kept = changed(keep(conn, made(action), change));
    assert_ne!(every_row(conn), before, "{action:?} changed nothing");
    undo(conn, kept, Actor::Window, t0()).unwrap();
    assert_eq!(every_row(conn), before, "{action:?} came back whole");
    kept
}

pub(super) fn party(conn: &Connection, name: &str) -> i64 {
    crate::parties::party_of(conn, name, None, t0())
        .unwrap()
        .unwrap()
}

/// The `nth` category of the list a new archive starts with.
pub(super) fn category(conn: &Connection, nth: i64) -> i64 {
    conn.query_row(
        "SELECT id FROM categories ORDER BY id LIMIT 1 OFFSET ?1",
        [nth],
        |row| row.get(0),
    )
    .unwrap()
}

/// A current account with one statement over the year 2026: its id and the statement's.
pub(super) fn giro(conn: &Connection) -> (i64, i64) {
    conn.execute(
        "INSERT INTO accounts (name, created_at) VALUES ('Probekonto', 'x')",
        [],
    )
    .unwrap();
    let account = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (printf('%064d', 900), 'pdf', 'statement', 'auszug.pdf', 1, 'dialog', 'x', 'filed')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'A', '2025-12-31', '2026-12-31', 0, 0, 0, 'x')",
        params![conn.last_insert_rowid(), account],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    crate::accounts::refresh_opening(conn, account).unwrap();
    (account, statement)
}

/// A booking of the statement, out with a negative amount, to or from `party`.
pub(super) fn booking(conn: &Connection, giro: (i64, i64), cents: i64, party: Option<i64>) -> i64 {
    let (account, statement) = giro;
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, other_side, purpose, party_id)
         VALUES (?1, ?2, 0, '2026-03-10', ?3, 'Lastschrift', (SELECT name FROM parties WHERE id = ?4), 'Probe', ?4)",
        params![account, statement, cents, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// A filed invoice of `party` from 2026-03-02 with its gross, as a reader read it.
pub(super) fn invoice(conn: &Connection, number: u32, party: i64, gross: i64) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', 'invoice', 'rechnung.pdf', ?2, 1, 'dialog', '2026-03-02T08:00:00Z', 'filed', ?3)",
        params![format!("{number:064x}"), format!("Rechnung {number}"), party],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    let gross = gross.to_string();
    for (field, value) in [
        ("sender", "Beispiel Handwerk"),
        ("invoice_date", "2026-03-02"),
        ("gross", gross.as_str()),
    ] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 'x')",
            params![document, field, value],
        )
        .unwrap();
    }
    document
}

pub(super) fn depot(conn: &Connection) -> i64 {
    account_by_hand(conn, "Probedepot", HandKind::Depot, day(1, 1))
}

pub(super) fn day(month: i8, day: i8) -> Date {
    date(2026, month, day)
}
