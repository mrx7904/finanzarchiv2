use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn document(conn: &Connection, number: u8, kind: Kind) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, text_state)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', ?4, 'text')",
        params![format!("{number:064x}"), kind.code(), format!("d{number}.pdf"), testing::t0().to_string()],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [id],
    )
    .unwrap();
    id
}

fn value(conn: &Connection, document: i64, reader: &str, field: &str, printed: &str, value: &str) {
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, read_at) VALUES (?1, ?2, ?3, ?4, ?5, 1, 'x')",
        params![document, field, printed, value, reader],
    )
    .unwrap();
}

fn disputed(conn: &Connection, number: u8) -> i64 {
    let id = document(conn, number, Kind::Invoice);
    value(conn, id, "code:3", "gross", "49,99", "4999");
    value(conn, id, "model:beispiel", "gross", "59,99", "5999");
    value(conn, id, "code:3", "invoice_number", "R-17", "R-17");
    value(
        conn,
        id,
        "code:3",
        "invoice_date",
        "02.03.2026",
        "2026-03-02",
    );
    value(
        conn,
        id,
        "code:3",
        "sender",
        "Beispiel Musik GmbH",
        "Beispiel Musik GmbH",
    );
    checks::decide(conn, id, testing::t0()).unwrap();
    id
}

fn state(conn: &Connection, document: i64) -> String {
    conn.query_row(
        "SELECT state FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )
    .unwrap()
}

fn owner(conn: &Connection, document: i64, field: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM field_values WHERE document_id = ?1 AND field = ?2 AND reader = 'owner'",
        params![document, field],
        |row| row.get(0),
    )
    .optional()
    .unwrap()
}

#[test]
fn a_corrected_value_is_the_owners_and_the_document_is_checked_again_and_named() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1);
    assert_eq!(state(conn, id), "waiting");
    assert!(
        first_question(conn, id).unwrap().is_some(),
        "a waiting document leads to its question"
    );

    assert_eq!(
        correct(conn, id, "gross", "59,99 €", testing::t0()).unwrap(),
        "filed"
    );
    assert_eq!(owner(conn, id, "gross").as_deref(), Some("5999"));
    let chosen = checks::chosen(&checks::values(conn, id).unwrap());
    assert_eq!(
        chosen.get("gross").map(|seen| seen.value.as_str()),
        Some("5999")
    );
    let name: Option<String> = conn
        .query_row("SELECT name FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(name.is_some(), "named by its template once filed");
    assert_eq!(
        first_question(conn, id).unwrap(),
        None,
        "a filed document has no question"
    );

    assert_eq!(undo(conn, id, "gross", testing::t0()).unwrap(), "waiting");
    assert_eq!(owner(conn, id, "gross"), None);
    assert!(matches!(
        undo(conn, id, "gross", testing::t0()),
        Err(AnswerError::Refused(Refused::Value(_)))
    ));
}

#[test]
fn a_value_that_does_not_parse_or_a_field_the_kind_lacks_is_refused_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1);
    let Err(AnswerError::Refused(Refused::Value(reason))) =
        correct(conn, id, "gross", "zwölf", testing::t0())
    else {
        panic!("not refused")
    };
    assert!(!reason.is_empty());
    let Err(AnswerError::Refused(Refused::Value(date))) =
        correct(conn, id, "invoice_date", "morgen", testing::t0())
    else {
        panic!("not refused")
    };
    assert!(date.contains("kein Datum"));
    assert!(
        matches!(
            correct(conn, id, "netto", "1,00", testing::t0()),
            Err(AnswerError::Refused(_))
        ),
        "an invoice has no netto of a payslip"
    );
    assert_eq!(owner(conn, id, "gross"), None, "nothing stored");
}

#[test]
fn a_value_the_document_lacks_is_added_from_the_fields_of_its_kind() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1);
    let names: Vec<&str> = fields(conn, id)
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert!(names.contains(&"due_date"));
    correct(conn, id, "due_date", "16.03.2026", testing::t0()).unwrap();
    assert_eq!(owner(conn, id, "due_date").as_deref(), Some("2026-03-16"));
}

#[test]
fn the_kind_changes_and_the_document_is_read_again_but_a_statement_with_bookings_keeps_its_kind() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1);
    change_kind(conn, id, Kind::Receipt, testing::t0()).unwrap();
    assert_eq!(kind_of(conn, id).unwrap(), Kind::Receipt);
    let signals: String = conn
        .query_row(
            "SELECT kind_signals FROM documents WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(signals.contains("owner"));

    let statement = statement_with_a_booking(conn, 2);
    let Err(AnswerError::Refused(Refused::Value(reason))) =
        change_kind(conn, statement, Kind::Invoice, testing::t0())
    else {
        panic!("a statement with bookings changed its kind")
    };
    assert!(reason.contains("Löschen"));
    assert_eq!(kind_of(conn, statement).unwrap(), Kind::Statement);
}

#[test]
fn a_link_is_held_against_the_corrected_amount() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1);
    correct(conn, id, "gross", "49,99", testing::t0()).unwrap();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-05', -4999, 'Lastschrift', 'Beispiel Musik GmbH', 'R-17')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -4999, 'link.test:1', '{}', 'x')",
        params![id, booking],
    )
    .unwrap();
    let open = |conn: &Connection| -> i64 {
        conn.query_row(
            "SELECT count(*) FROM links WHERE document_id = ?1 AND undone_at IS NULL",
            [id],
            |row| row.get(0),
        )
        .unwrap()
    };
    correct(conn, id, "gross", "49,99 €", testing::t0()).unwrap();
    assert_eq!(open(conn), 1);
    correct(conn, id, "gross", "59,99", testing::t0()).unwrap();
    assert_eq!(open(conn), 0);
}

#[test]
fn a_link_holds_against_its_own_part_and_a_payslip_against_its_payout() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1);
    correct(conn, id, "gross", "49,99", testing::t0()).unwrap();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    // One booking paid this invoice and another of 20,00 €: the link holds 49,99 € of it.
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-03-05', -6999, 'Lastschrift', 'R-17 R-18')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -4999, 'link.number:1', '{}', 'x')",
        params![id, booking],
    )
    .unwrap();
    let open = |conn: &Connection, document: i64| -> i64 {
        conn.query_row(
            "SELECT count(*) FROM links WHERE document_id = ?1 AND undone_at IS NULL",
            [document],
            |row| row.get(0),
        )
        .unwrap()
    };
    correct(conn, id, "gross", "49,99", testing::t0()).unwrap();
    assert_eq!(open(conn, id), 1, "its part still fits");

    let slip = document(conn, 2, Kind::Payslip);
    value(conn, slip, "code:3", "netto", "3.000,00", "300000");
    value(conn, slip, "code:3", "auszahlung", "2.950,00", "295000");
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-03-30', 295000, 'Lohn', '')",
        [account],
    )
    .unwrap();
    let salary = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 295000, 'link.payslip:1', '{}', 'x')",
        params![slip, salary],
    )
    .unwrap();
    correct(conn, slip, "netto", "3.000,00", testing::t0()).unwrap();
    assert_eq!(open(conn, slip), 1, "held against the payout");
    correct(conn, slip, "auszahlung", "2.900,00", testing::t0()).unwrap();
    assert_eq!(open(conn, slip), 0, "a changed payout releases it");
}

fn statement_with_a_booking(conn: &Connection, number: u8) -> i64 {
    let statement = document(conn, number, Kind::Statement);
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'test', '2026-03-01', '2026-03-31', 0, -1250, -1250, 'x')",
        params![statement, account],
    )
    .unwrap();
    let statement_row = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, ?2, 0, '2026-03-02', -1250, 'Lastschrift', 'Beispiel Markt', 'Einkauf')",
        params![account, statement_row],
    )
    .unwrap();
    statement
}

#[test]
fn several_kinds_change_in_one_call_and_a_document_refused_keeps_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let invoice = disputed(conn, 1);
    let statement = statement_with_a_booking(conn, 2);
    let other = document(conn, 3, Kind::Other);
    let refused = change_kinds(
        conn,
        &[invoice, statement, other],
        Kind::Receipt,
        testing::t0(),
    )
    .unwrap();
    assert_eq!(refused.len(), 1);
    assert!(refused[0].contains("Löschen"));
    assert_eq!(kind_of(conn, invoice).unwrap(), Kind::Receipt);
    assert_eq!(kind_of(conn, statement).unwrap(), Kind::Statement);
    assert_eq!(kind_of(conn, other).unwrap(), Kind::Receipt);
}

#[test]
fn the_window_is_told_nothing_the_one_reason_or_how_many_stayed_as_it_told_before() {
    let reason = "Ein Kontoauszug mit Buchungen behält seine Art.".to_owned();
    assert_eq!(kinds_unchanged(&[], 3), None);
    assert_eq!(
        kinds_unchanged(std::slice::from_ref(&reason), 3),
        Some(reason.clone())
    );
    assert_eq!(
        kinds_unchanged(&["anders".into(), reason.clone()], 3),
        Some(format!("2 von 3 blieben, wie sie waren. {reason}"))
    );
}
