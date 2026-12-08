//! What the list of Dokumente shows of each document beside its row: its day, amount, sender and number, read in one
//! query for all, and what Start shows of the filed ones.

use std::collections::HashMap;

use rusqlite::Connection;

/// The day, amount, sender and number of every document: the owner's value first, else the first read.
pub struct Facts(HashMap<(i64, String), String>);

impl Facts {
    pub fn read(conn: &Connection) -> rusqlite::Result<Self> {
        let mut facts = HashMap::new();
        let rows: Vec<(i64, String, String)> = conn
            .prepare(
                "SELECT document_id, field, value FROM field_values
             WHERE field IN ('sender', 'employer', 'invoice_number', 'invoice_date', 'date', 'period_to', 'period', 'gross', 'netto')
             ORDER BY reader = 'owner' DESC, id",
            )?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (document, field, value) in rows {
            facts.entry((document, field)).or_insert(value);
        }
        Ok(Self(facts))
    }

    pub fn of(&self, document: i64, field: &str) -> Option<String> {
        self.0.get(&(document, field.to_owned())).cloned()
    }

    /// The date the name carries (`naming::filling`), so the row and its name agree, ISO: the date of an invoice or a
    /// paper, the last day of a statement, the first of the month of a payslip.
    pub fn day(&self, document: i64) -> Option<String> {
        self.of(document, "invoice_date")
            .or_else(|| self.of(document, "date"))
            .or_else(|| self.of(document, "period_to"))
            .or_else(|| {
                self.of(document, "period")
                    .map(|month| format!("{month}-01"))
            })
    }

    /// The gross, else the Netto, in cents. None for a value that is no whole number.
    pub fn cents(&self, document: i64) -> Option<i64> {
        self.of(document, "gross")
            .or_else(|| self.of(document, "netto"))
            .and_then(|cents| cents.parse::<i64>().ok())
    }

    /// Who sent it: its sender, else the employer of a payslip.
    pub fn sender(&self, document: i64) -> Option<String> {
        self.of(document, "sender")
            .or_else(|| self.of(document, "employer"))
    }
}

/// The most documents `filed` names of those filed lately.
pub const MAX_RECENT: u32 = 20;

/// The filed documents: how many, and the newest imported since a day.
pub struct Filed {
    pub count: u32,
    /// Newest first, at most `MAX_RECENT`.
    pub recent: Vec<FiledDocument>,
}

pub struct FiledDocument {
    pub id: i64,
    pub name: String,
}

/// `since` is an ISO day or moment, compared with the moment each was imported.
pub fn filed(conn: &Connection, since: &str) -> rusqlite::Result<Filed> {
    let count: u32 = conn.query_row(
        "SELECT count(*) FROM documents WHERE state = 'filed'",
        [],
        |row| row.get(0),
    )?;
    let recent = conn
        .prepare(&format!(
            "SELECT id, coalesce(name, original_name) FROM documents WHERE state = 'filed' AND imported_at >= ?1
             ORDER BY imported_at DESC, id DESC LIMIT {MAX_RECENT}"
        ))?
        .query_map([since], |row| {
            Ok(FiledDocument {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Filed { count, recent })
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::testing;

    fn document(conn: &Connection, number: u8, state: &str, imported_at: &str) -> i64 {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
             VALUES (?1, 'pdf', 'invoice', ?2, 1, 'dialog', ?3, ?4)",
            params![format!("{number:064x}"), format!("d{number}.pdf"), imported_at, state],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn value(conn: &Connection, document: i64, field: &str, value: &str, reader: &str) {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at)
             VALUES (?1, ?2, ?3, ?3, ?4, '2026-12-01T08:00:00Z')",
            params![document, field, value, reader],
        )
        .unwrap();
    }

    #[test]
    fn a_fact_is_the_owners_value_else_the_first_read() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let id = document(conn, 1, "filed", "2026-12-01T08:00:00Z");
        value(conn, id, "gross", "1000", "code:1");
        value(conn, id, "gross", "2000", "model:1");
        value(conn, id, "sender", "Beispiel GmbH", "code:1");
        value(conn, id, "sender", "Muster AG", "owner");
        let facts = Facts::read(conn).unwrap();
        assert_eq!(facts.cents(id), Some(1_000));
        assert_eq!(facts.sender(id).as_deref(), Some("Muster AG"));
        assert_eq!(facts.of(id, "invoice_number"), None);
    }

    #[test]
    fn the_day_of_a_payslip_is_the_first_of_its_month_and_its_amount_the_netto() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let id = document(conn, 1, "filed", "2026-12-01T08:00:00Z");
        value(conn, id, "period", "2026-01", "code:1");
        value(conn, id, "netto", "250000", "code:1");
        value(conn, id, "employer", "Beispielwerk GmbH", "code:1");
        let facts = Facts::read(conn).unwrap();
        assert_eq!(facts.day(id).as_deref(), Some("2026-01-01"));
        assert_eq!(facts.cents(id), Some(250_000));
        assert_eq!(facts.sender(id).as_deref(), Some("Beispielwerk GmbH"));
    }

    #[test]
    fn the_filed_are_counted_and_the_newest_since_a_day_named_newest_first() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        document(conn, 1, "filed", "2026-11-01");
        let second = document(conn, 2, "filed", "2026-11-25");
        document(conn, 3, "waiting", "2026-11-26");
        let fourth = document(conn, 4, "filed", "2026-11-27");
        let found = filed(conn, "2026-11-20").unwrap();
        assert_eq!(found.count, 3);
        assert_eq!(
            found
                .recent
                .iter()
                .map(|one| (one.id, one.name.as_str()))
                .collect::<Vec<_>>(),
            [(fourth, "d4.pdf"), (second, "d2.pdf")]
        );
    }
}
