//! A statement exported as CSV read as a table, with the booking of the archive that counts for each of its lines.
//! The stored lines of the file are read again by `layout_b::table`, the one parser of the export.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};

use super::layout_b::{self, Table, TableRow};

/// The table of a statement and the bookings its lines were read into.
pub struct CsvTable {
    pub table: Table,
    /// The booking that counts for each line, by the index of the line below the first.
    counted: HashMap<i64, i64>,
}

impl CsvTable {
    /// The line of a row in the file, 1 for the first, unique in the table.
    pub fn line(row: &TableRow) -> i64 {
        line_index(row.booking.line.top) + 1
    }

    /// A booking another export or statement took over leads to the one that counts.
    pub fn booking(&self, row: &TableRow) -> Option<i64> {
        self.counted.get(&line_index(row.booking.line.top)).copied()
    }
}

/// `None` for a document that is no CSV of layout B.
pub fn of_document(conn: &Connection, document: i64) -> rusqlite::Result<Option<CsvTable>> {
    let file_type: Option<String> = conn
        .query_row(
            "SELECT file_type FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    if file_type.as_deref() != Some("csv") {
        return Ok(None);
    }
    let lines = crate::readers::lines_of(conn, document)?;
    let Some(table) = layout_b::table(&lines) else {
        return Ok(None);
    };
    Ok(Some(CsvTable {
        table,
        counted: counted(conn, document)?,
    }))
}

fn counted(conn: &Connection, document: i64) -> rusqlite::Result<HashMap<i64, i64>> {
    conn.prepare(
        "SELECT b.top, coalesce(b.replaced_by, b.id) FROM bookings b JOIN statements s ON s.id = b.statement_id
             WHERE s.document_id = ?1 AND b.top IS NOT NULL",
    )?
    .query_map([document], |row| {
        Ok((line_index(row.get::<_, f64>(0)?), row.get::<_, i64>(1)?))
    })?
    .collect()
}

/// A booking is stored with the place of its line, which for a CSV is its index below the first line, as a negative
/// number (`readers::lines_of`).
fn line_index(top: f64) -> i64 {
    (-top).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    const CSV: &str = "Umsatzanzeige;Datei erstellt am: 01.02.2026 08:00

IBAN;DE89 3704 0044 0532 0130 00
Bank;Beispielbank
Zeitraum;01.01.2026 - 31.01.2026
Saldo;1.050,00;EUR

Buchung;Wertstellungsdatum;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Referenz;Saldo;Währung;Betrag;Währung
20.01.2026;20.01.2026;Muster Bäckerei;Lastschrift;Brot;;1.050,00;EUR;-20,00;EUR
15.01.2026;15.01.2026;Beispiel Arbeitgeber GmbH;Gutschrift;-;;1.070,00;EUR;1.000,00;EUR
";

    fn document(conn: &Connection, file_type: &str) -> i64 {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
             VALUES (?1, ?2, 'statement', 'umsaetze', 1, 'dialog', 'x', 'filed')",
            rusqlite::params![format!("{file_type:0>64}"), file_type],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn each_line_of_a_csv_statement_leads_to_the_booking_read_from_it() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let id = document(conn, "csv");
        let page = crate::pages::PageText {
            number: 1,
            width: 0.0,
            height: 0.0,
            lines: layout_b::lines_of(CSV),
        };
        crate::documents::save_pages(conn, id, &[page], "table").unwrap();
        let lines = crate::readers::lines_of(conn, id).unwrap();
        crate::statements::store(conn, id, &lines, testing::t0())
            .unwrap()
            .unwrap();
        let shown = of_document(conn, id).unwrap().unwrap();
        let booked = |cents: i64| -> i64 {
            conn.query_row(
                "SELECT id FROM bookings WHERE amount_cents = ?1",
                [cents],
                |row| row.get(0),
            )
            .unwrap()
        };
        let rows: Vec<(i64, Option<i64>)> = shown
            .table
            .rows
            .iter()
            .map(|row| (CsvTable::line(row), shown.booking(row)))
            .collect();
        assert_eq!(
            rows,
            [(9, Some(booked(-2_000))), (10, Some(booked(100_000)))]
        );
    }

    #[test]
    fn a_document_that_is_no_csv_has_no_table() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let pdf = document(conn, "pdf");
        assert!(of_document(conn, pdf).unwrap().is_none());
        assert!(of_document(conn, pdf + 1).unwrap().is_none());
    }
}
