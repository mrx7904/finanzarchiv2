//! A document that waited as the twin of another is judged again once the other is gone.

use jiff::Timestamp;
use rusqlite::Connection;

use crate::checks;

/// Every document whose check of a twin failed is decided again.
pub fn judge_again(conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
    let twins: Vec<i64> = conn
        .prepare(
            "SELECT DISTINCT document_id FROM field_checks WHERE check_id = ?1 AND passed = 0",
        )?
        .query_map([checks::DUPLICATE], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for twin in twins {
        checks::decide(conn, twin, now)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::testing;

    fn failed(conn: &Connection, number: u8, check: &str) -> i64 {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
             VALUES (?1, 'pdf', 'other', ?2, 1, 'dialog', 'x', 'waiting')",
            params![format!("{number:064x}"), format!("d{number}.pdf")],
        )
        .unwrap();
        let document = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, NULL, ?2, 0, '', 'x')",
            params![document, check],
        )
        .unwrap();
        document
    }

    fn failing(conn: &Connection, document: i64, check: &str) -> bool {
        conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM field_checks WHERE document_id = ?1 AND check_id = ?2 AND passed = 0)",
            params![document, check],
            |row| row.get(0),
        )
        .unwrap()
    }

    #[test]
    fn only_a_document_that_waited_as_a_twin_is_judged_again() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let twin = failed(conn, 1, checks::DUPLICATE);
        let other = failed(conn, 2, checks::KIND);
        judge_again(conn, testing::t0()).unwrap();
        assert!(
            !failing(conn, twin, checks::DUPLICATE),
            "without its other half it is no twin"
        );
        assert!(failing(conn, other, checks::KIND), "not judged again");
    }
}
