use rusqlite::params;

use super::*;
use crate::archive;
use crate::testing;

fn document(conn: &Connection, number: u32, kind: &str, imported: &str, party: Option<i64>) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, party_id) VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', ?4, ?5)",
        params![format!("{number:064x}"), kind, format!("dokument-{number}.pdf"), imported, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn value(conn: &Connection, document: i64, field: &str, value: &str) {
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code', 'x')",
        params![document, field, value],
    )
    .unwrap();
}

#[test]
fn the_strip_counts_every_document_once_by_the_month_of_its_day_as_the_list_filters() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let kinds = [
        "invoice",
        "receipt",
        "statement",
        "payslip",
        "other",
        "unknown",
    ];
    for (at, kind) in kinds.iter().cycle().take(40).enumerate() {
        let month = 1 + at % 4;
        let id = document(
            conn,
            u32::try_from(at).unwrap(),
            kind,
            &format!("2026-0{month}-1{}T08:00:00Z", at % 9),
            None,
        );
        // Every third invoice carries a date of the month before it came in: it counts in the month of that date.
        if *kind == "invoice" && at % 3 == 0 {
            value(conn, id, "invoice_date", &format!("2025-12-2{}", at % 9));
        }
    }
    let months = months_in(conn).unwrap();
    let rows = crate::commands::documents::document_rows(conn).unwrap();
    assert_eq!(
        months
            .iter()
            .flat_map(|month| &month.kinds)
            .map(|kind| kind.count)
            .sum::<u32>(),
        u32::try_from(rows.len()).unwrap()
    );
    assert_eq!(
        months.first().map(|month| month.month.as_str()),
        Some("2025-12")
    );
    // Each bar against the rows the filter "Zeitraum" of the list leaves for its month and kind.
    for month in &months {
        for kind in &month.kinds {
            let own = rows
                .iter()
                .filter(|row| {
                    row.day
                        .clone()
                        .unwrap_or_else(|| row.imported_at.clone())
                        .starts_with(&month.month)
                })
                .filter(|row| {
                    row.kind == kind.kind
                        || (kind.kind == "other"
                            && !["invoice", "receipt", "statement", "payslip"]
                                .contains(&row.kind.as_str()))
                })
                .count();
            assert_eq!(
                kind.count,
                u32::try_from(own).unwrap(),
                "{} {}",
                month.month,
                kind.kind
            );
        }
    }
}

#[test]
fn a_sender_lists_its_documents_with_number_amount_and_the_day_they_were_paid() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let party = crate::parties::party_of(conn, "Stadtwerke Musterstadt", None, testing::t0())
        .unwrap()
        .unwrap();
    let other = crate::parties::party_of(conn, "Beispiel Musik", None, testing::t0())
        .unwrap()
        .unwrap();
    let first = document(conn, 1, "invoice", "2026-01-20T08:00:00Z", Some(party));
    value(conn, first, "invoice_date", "2026-01-18");
    value(conn, first, "invoice_number", "SW-2026-0118");
    value(conn, first, "gross", "8500");
    let second = document(conn, 2, "invoice", "2026-02-20T08:00:00Z", Some(party));
    value(conn, second, "invoice_date", "2026-02-18");
    value(conn, second, "gross", "8700");
    document(conn, 3, "invoice", "2026-02-21T08:00:00Z", Some(other));
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-01-25', -8500, 'Lastschrift', 'SW-2026-0118')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 8500, 'link.test:1', '{}', 'x')",
        params![first, booking],
    )
    .unwrap();

    let row = of_document(conn, second).unwrap();
    assert_eq!(row.name.as_deref(), Some("Stadtwerke Musterstadt"));
    assert_eq!(
        row.documents
            .iter()
            .map(|one| i64::from(one.id))
            .collect::<Vec<_>>(),
        [second, first],
        "the newest first, the other sender left out"
    );
    let older = &row.documents[1];
    assert_eq!(
        (
            older.day.as_str(),
            older.number.as_deref(),
            older.cents,
            older.paid.as_deref()
        ),
        (
            "2026-01-18",
            Some("SW-2026-0118"),
            Some(8500),
            Some("2026-01-25")
        )
    );
    assert_eq!(
        (
            row.documents[0].amount.as_deref(),
            row.documents[0].paid.as_deref()
        ),
        (Some("87,00 €"), None)
    );
    // A document without a sender has no list.
    let alone = document(conn, 4, "other", "2026-03-01T08:00:00Z", None);
    assert_eq!(of_document(conn, alone).unwrap().documents.len(), 0);
}

#[test]
fn the_text_of_a_page_marks_the_line_that_carries_a_value() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let id = document(conn, 1, "invoice", "2026-01-20T08:00:00Z", None);
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [id],
    )
    .unwrap();
    for (line, text, bottom, top) in [
        (1, "Beispiel GmbH", 800.0, 812.0),
        (2, "Rechnung SW-2026-0118", 760.0, 772.0),
        (3, "Brutto 85,00 €", 300.0, 312.0),
    ] {
        conn.execute(
            "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, ?3, 40.0, ?4, 400.0, ?5)",
            params![id, line, text, bottom, top],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, read_at) VALUES (?1, 'gross', '85,00', '8500', 'code', 1, 300.0, 301.0, 380.0, 311.0, 'x')",
        [id],
    )
    .unwrap();
    let lines = page_text(conn, id, 1).unwrap();
    assert_eq!(
        lines
            .iter()
            .map(|line| (line.text.as_str(), line.value.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("Beispiel GmbH", None),
            ("Rechnung SW-2026-0118", None),
            ("Brutto 85,00 €", Some("Bruttobetrag"))
        ]
    );
    assert!(page_text(conn, id, 2).unwrap().is_empty());
}

#[test]
fn a_statement_names_its_account_its_period_and_whether_its_bookings_reach_the_balance() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let statement = document(conn, 9, "statement", "2026-03-02T08:00:00Z", None);
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-02-01', '2026-02-28', 100000, 91500, -8500, 'x')",
        params![statement, account],
    )
    .unwrap();
    let row = of_document(conn, statement).unwrap();
    let of = row.statement.unwrap();
    assert_eq!(
        (
            of.from.as_str(),
            of.to.as_str(),
            of.closing.as_str(),
            of.matches
        ),
        ("2026-02-01", "2026-02-28", "915,00 €", true)
    );
    conn.execute(
        "UPDATE statements SET closing_cents = 90000 WHERE document_id = ?1",
        [statement],
    )
    .unwrap();
    assert!(
        !of_document(conn, statement)
            .unwrap()
            .statement
            .unwrap()
            .matches
    );
}
