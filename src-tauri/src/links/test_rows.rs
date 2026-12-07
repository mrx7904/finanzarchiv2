//! What the tests of the links stand up: an archive, its parties, documents and bookings, and what a question offers.

use rusqlite::{Connection, params};

use super::question;
use crate::archive::{self, Opened};
use crate::kinds::Kind;
use crate::testing;

pub(super) fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

pub(super) fn party(conn: &Connection, name: &str) -> i64 {
    crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap()
}

pub(super) fn document(
    conn: &Connection,
    number: u8,
    kind: Kind,
    party: i64,
    values: &[(&str, &str)],
) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', ?2, 'd.pdf', 1, 'dialog', 'x', 'filed', ?3)",
        params![format!("{number:064x}"), kind.code(), party],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

pub(super) fn booking(
    conn: &Connection,
    day: &str,
    cents: i64,
    party: Option<i64>,
    purpose: &str,
) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', ?4, ?5)",
        params![account, day, cents, purpose, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

pub(super) fn candidates_of(conn: &Connection, document: i64) -> Vec<i64> {
    question(conn, document)
        .unwrap()
        .unwrap_or_default()
        .iter()
        .map(|(id, ..)| *id)
        .collect()
}
