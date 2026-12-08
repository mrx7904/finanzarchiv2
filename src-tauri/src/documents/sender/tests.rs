use super::*;
use crate::testing;

fn document(conn: &Connection, number: u32, imported: &str, party: Option<i64>) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, party_id) VALUES (?1, 'pdf', 'invoice', ?2, 1, 'dialog', ?3, ?4)",
        params![format!("{number:064x}"), format!("dokument-{number}.pdf"), imported, party],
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

fn account(conn: &Connection) -> i64 {
    crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap()
}

#[test]
fn a_document_names_its_party_and_none_without_one() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let party = crate::parties::party_of(conn, "Stadtwerke Musterstadt", None, testing::t0())
        .unwrap()
        .unwrap();
    let sent = document(conn, 1, "2026-01-20T08:00:00Z", Some(party));
    let alone = document(conn, 2, "2026-01-21T08:00:00Z", None);
    let sender = of_document(conn, sent).unwrap().unwrap();
    assert_eq!(
        (sender.party, sender.name.as_str()),
        (party, "Stadtwerke Musterstadt")
    );
    assert!(of_document(conn, alone).unwrap().is_none());
}

#[test]
fn the_documents_of_a_sender_go_newest_first_with_their_day_amount_and_the_first_day_paid() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let party = crate::parties::party_of(conn, "Stadtwerke Musterstadt", None, testing::t0())
        .unwrap()
        .unwrap();
    let dated = document(conn, 1, "2026-03-20T08:00:00Z", Some(party));
    value(conn, dated, "invoice_date", "2026-01-18");
    value(conn, dated, "gross", "8500");
    value(conn, dated, "invoice_number", "SW-2026-0118");
    let undated = document(conn, 2, "2026-02-20T08:00:00Z", Some(party));
    let account = account(conn);
    for day in ["2026-01-28", "2026-01-25"] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, ?2, -4250, 'Lastschrift', '')",
            params![account, day],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 4250, 'link.test:1', '{}', 'x')",
            params![dated, conn.last_insert_rowid()],
        )
        .unwrap();
    }
    let found = documents_of(conn, party).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|one| (one.id, one.day.as_str()))
            .collect::<Vec<_>>(),
        [(undated, "2026-02-20"), (dated, "2026-01-18")],
        "a document without a date by the day it came in"
    );
    let older = &found[1];
    assert_eq!(older.cents, Some(Cents::new(8_500)));
    assert_eq!(older.number.as_deref(), Some("SW-2026-0118"));
    assert_eq!(older.paid.as_deref(), Some("2026-01-25"));
    assert_eq!((found[0].cents, found[0].paid.as_deref()), (None, None));
}

#[test]
fn a_statement_matches_when_its_opening_and_bookings_give_its_closing() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let account = account(conn);
    let statement = document(conn, 9, "2026-03-02T08:00:00Z", None);
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-02-01', '2026-02-28', 100000, 91500, -8500, 'x')",
        params![statement, account],
    )
    .unwrap();
    let shown = statement_of(conn, statement).unwrap().unwrap();
    assert_eq!(
        (shown.account, shown.from.as_str(), shown.to.as_str()),
        (account, "2026-02-01", "2026-02-28")
    );
    assert_eq!(shown.closing, Cents::new(91_500));
    assert!(shown.matches);
    conn.execute(
        "UPDATE statements SET closing_cents = 90000 WHERE document_id = ?1",
        [statement],
    )
    .unwrap();
    assert!(!statement_of(conn, statement).unwrap().unwrap().matches);
    let invoice = document(conn, 10, "2026-03-02T08:00:00Z", None);
    assert!(statement_of(conn, invoice).unwrap().is_none());
}

#[test]
fn a_value_lies_on_the_line_whose_height_holds_the_middle_of_its_place() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let id = document(conn, 1, "2026-01-20T08:00:00Z", None);
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [id],
    )
    .unwrap();
    for (line, text, bottom, top) in [
        (1, "Beispiel GmbH", 800.0, 812.0),
        (2, "Brutto 85,00 €", 300.0, 312.0),
        (3, "Danke", 280.0, 292.0),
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
            .map(|line| (line.line, line.field.as_deref()))
            .collect::<Vec<_>>(),
        [(1, None), (2, Some("gross")), (3, None)]
    );
    assert!(page_text(conn, id, 2).unwrap().is_empty());
}
