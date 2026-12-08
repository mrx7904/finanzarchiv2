use super::*;
use crate::testing;

fn document(conn: &Connection) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'invoice', 'rechnung.pdf', 1, 'dialog', 'x')",
        [format!("{:064x}", 1)],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn check(conn: &Connection, document: i64, field: &str, check: &str, passed: bool) {
    conn.execute(
        "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, ?2, ?3, ?4, '', 'x')",
        params![document, field, check, passed],
    )
    .unwrap();
}

fn booking(conn: &Connection, day: &str, cents: i64) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, ?2, ?3, 'Lastschrift', '')",
        params![account, day, cents],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn link(conn: &Connection, document: i64, booking: i64, cents: i64, rule: &str) -> i64 {
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, '{}', 'x')",
        params![document, booking, cents, rule],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn a_document_has_its_type_and_kind_and_one_that_is_gone_none() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let id = document(conn);
    let found = type_and_kind(conn, id).unwrap().unwrap();
    assert_eq!(
        (found.file_type.as_str(), found.kind.as_str()),
        ("pdf", "invoice")
    );
    assert!(type_and_kind(conn, id + 1).unwrap().is_none());
}

#[test]
fn a_field_is_checked_when_readers_agreed_or_the_sum_went_up() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let id = document(conn);
    check(conn, id, "gross", checks::AGREE, true);
    check(conn, id, "net", checks::SUM, true);
    check(conn, id, "vat", checks::AGREE, false);
    check(conn, id, "sender", checks::KIND, true);
    assert_eq!(checked_fields(conn, id).unwrap(), ["gross", "net"]);
}

#[test]
fn a_value_stands_in_its_box_on_a_page_whose_size_is_known() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let id = document(conn);
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [id],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, read_at) VALUES (?1, 'gross', '85,00', '8500', 'code', 1, 300.0, 301.0, 380.0, 311.0, 'x')",
        [id],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, read_at) VALUES (?1, 'sender', 'Beispiel', 'Beispiel', 'code', 2, 'x')",
        [id],
    )
    .unwrap();
    let gross = place_of(conn, id, "gross", "8500").unwrap().unwrap();
    assert_eq!(gross.page, Some(1));
    assert_eq!(
        gross.on_page,
        Some(OnPage {
            rect: [300.0, 301.0, 380.0, 311.0],
            width: 595.0,
            height: 842.0
        })
    );
    let sender = place_of(conn, id, "sender", "Beispiel").unwrap().unwrap();
    assert_eq!((sender.page, sender.on_page), (Some(2), None));
    assert!(place_of(conn, id, "gross", "9999").unwrap().is_none());
}

#[test]
fn a_transfer_to_the_person_who_paid_counts_its_part_and_a_booking_else_its_amount() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let id = document(conn);
    let whole = booking(conn, "2026-02-01", -8_500);
    let part = booking(conn, "2026-01-15", -20_000);
    let undone = booking(conn, "2026-01-10", -8_500);
    link(conn, id, whole, 8_500, "link.number:1");
    link(conn, id, part, -4_000, "reimbursement");
    let gone = link(conn, id, undone, 8_500, "link.number:1");
    conn.execute("UPDATE links SET undone_at = 'x' WHERE id = ?1", [gone])
        .unwrap();
    assert_eq!(
        paid_with(conn, id)
            .unwrap()
            .iter()
            .map(|paid| (paid.booking, paid.cents))
            .collect::<Vec<_>>(),
        [(part, -4_000), (whole, -8_500)],
        "by their day, the undone left out"
    );
}
