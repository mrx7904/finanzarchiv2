//! What the archive holds, counted for the page "Archiv" of Einstellungen.

use rusqlite::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub documents: u32,
    /// Those that count: a booking another statement took over is left out.
    pub bookings: u32,
    pub accounts: u32,
}

pub fn of(conn: &Connection) -> rusqlite::Result<Counts> {
    Ok(Counts {
        documents: counted(conn, "SELECT count(*) FROM documents")?,
        bookings: counted(
            conn,
            "SELECT count(*) FROM bookings WHERE replaced_by IS NULL",
        )?,
        accounts: counted(conn, "SELECT count(*) FROM accounts")?,
    })
}

fn counted(conn: &Connection, sql: &str) -> rusqlite::Result<u32> {
    conn.query_row(sql, [], |row| row.get::<_, u32>(0))
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::testing;

    #[test]
    fn the_archive_counts_its_documents_accounts_and_the_bookings_that_count() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
             VALUES (?1, 'pdf', 'other', 'd.pdf', 1, 'dialog', 'x', 'filed')",
            [format!("{:064x}", 1)],
        )
        .unwrap();
        let account = crate::statements::account_of(
            conn,
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            testing::t0(),
        )
        .unwrap();
        let book = |cents: i64| {
            conn.execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-03-01', ?2, 'Lastschrift', '')",
                params![account, cents],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let kept = book(-100);
        let replaced = book(-100);
        conn.execute(
            "UPDATE bookings SET replaced_by = ?1 WHERE id = ?2",
            params![kept, replaced],
        )
        .unwrap();
        assert_eq!(
            of(conn).unwrap(),
            Counts {
                documents: 1,
                bookings: 1,
                accounts: 1
            }
        );
    }
}
