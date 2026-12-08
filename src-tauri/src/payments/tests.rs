use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn document(
    conn: &Connection,
    number: u8,
    kind: &str,
    state: &str,
    values: &[(&str, &str)],
) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'mail', ?2, ?3, 1, 'mail', 'x', ?4)",
        params![format!("{number:064x}"), kind, format!("d{number}.txt"), state],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:6', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

fn paypal(conn: &Connection, number: u8, payee: &str, cents: &str, day: &str, code: &str) -> i64 {
    document(
        conn,
        number,
        "receipt",
        "filed",
        &[
            ("sender", payee),
            ("gross", cents),
            ("invoice_date", day),
            ("invoice_number", code),
            (VIA, "PayPal"),
        ],
    )
}

#[test]
fn the_seller_invoice_makes_the_paypal_mail_its_receipt_and_takes_its_booking() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let receipt = paypal(
        conn,
        1,
        "Beispiel Musik AB",
        "999",
        "2026-11-20",
        "1AB23456CD7890123",
    );
    let invoice = document(
        conn,
        2,
        "invoice",
        "filed",
        &[
            ("sender", "Beispiel Musik"),
            ("gross", "999"),
            ("invoice_date", "2026-11-19"),
        ],
    );
    document(
        conn,
        3,
        "invoice",
        "filed",
        &[
            ("sender", "Beispiel Musik"),
            ("gross", "999"),
            ("invoice_date", "2026-12-30"),
        ],
    );
    document(
        conn,
        4,
        "invoice",
        "filed",
        &[
            ("sender", "Anderer Laden"),
            ("gross", "999"),
            ("invoice_date", "2026-11-21"),
        ],
    );
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-11-22', -999, 'Lastschrift', 'PayPal Europe Ihr Einkauf bei Beispiel Musik')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -999, 'link.amount-name:1', '{}', 'x')",
        params![receipt, booking],
    )
    .unwrap();

    assert_eq!(pair(conn, testing::t0()).unwrap(), 1);
    assert_eq!(pair_of(conn, receipt).unwrap(), its_invoice(invoice));
    assert_eq!(pair_of(conn, invoice).unwrap(), its_receipt(receipt));
    let all = pairs(conn).unwrap();
    assert_eq!(
        all.get(&receipt),
        its_invoice(invoice).as_ref(),
        "one query gives what pair_of gives"
    );
    assert_eq!(all.get(&invoice), its_receipt(receipt).as_ref());
    let linked: (i64, String) = conn
        .query_row(
            "SELECT booking_id, rule FROM links WHERE document_id = ?1",
            [invoice],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(linked, (booking, RULE_LINK.to_owned()));
    assert_eq!(pair(conn, testing::t0()).unwrap(), 0, "once");
}

#[test]
fn the_order_number_pairs_when_the_names_differ_and_two_fitting_invoices_pair_none() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let receipt = document(
        conn,
        1,
        "receipt",
        "filed",
        &[
            ("sender", "Zahlungsdienst XY"),
            ("gross", "2380"),
            ("invoice_date", "2026-11-20"),
            ("order_number", "B-2026-0815"),
            (VIA, "PayPal"),
        ],
    );
    let invoice = document(
        conn,
        2,
        "invoice",
        "filed",
        &[
            ("sender", "Beispiel Laden"),
            ("gross", "2380"),
            ("invoice_date", "2026-11-18"),
            ("order_number", "B-2026-0815"),
        ],
    );
    assert_eq!(pair(conn, testing::t0()).unwrap(), 1);
    assert_eq!(pair_of(conn, receipt).unwrap(), its_invoice(invoice));

    let lone = paypal(
        conn,
        3,
        "Beispiel Kino",
        "1250",
        "2026-11-20",
        "9ZY87654XW3210987",
    );
    for number in [4, 5] {
        document(
            conn,
            number,
            "invoice",
            "filed",
            &[
                ("sender", "Beispiel Kino"),
                ("gross", "1250"),
                ("invoice_date", "2026-11-19"),
            ],
        );
    }
    assert_eq!(
        pair(conn, testing::t0()).unwrap(),
        0,
        "two fit: it stays the payment itself"
    );
    assert_eq!(pair_of(conn, lone).unwrap(), None);
}

#[test]
fn two_mails_of_one_payment_are_one() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = dir.path().join("Archiv");
    let first = paypal(
        conn,
        1,
        "Beispiel Musik AB",
        "999",
        "2026-11-20",
        "1AB23456CD7890123",
    );
    let second = paypal(
        conn,
        2,
        "Beispiel Musik AB",
        "999",
        "2026-11-20",
        "1AB23456CD7890123",
    );
    let held = paypal(
        conn,
        3,
        "Beispiel Musik AB",
        "999",
        "2026-11-20",
        "1AB23456CD7890123",
    );
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'hold', '1', '1', 'owner', 'x')",
        [held],
    )
    .unwrap();
    let other = paypal(
        conn,
        4,
        "Beispiel Musik AB",
        "999",
        "2026-11-21",
        "2CD34567EF8901234",
    );
    assert_eq!(
        merge_twins(conn, &root, testing::t0()).unwrap(),
        Merged { gone: 1, failed: 0 }
    );
    let left: Vec<i64> = conn
        .prepare("SELECT id FROM documents ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        left,
        [first, held, other],
        "the second went, the one the owner held stays"
    );
    assert!(!left.contains(&second));
    assert_eq!(
        merge_twins(conn, &root, testing::t0()).unwrap(),
        Merged { gone: 0, failed: 0 }
    );
}

#[test]
fn a_twin_that_cannot_go_stays_and_is_counted_as_failed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = dir.path().join("Archiv");
    let twin = |number| {
        paypal(
            conn,
            number,
            "Beispiel Musik AB",
            "999",
            "2026-11-20",
            "1AB23456CD7890123",
        )
    };
    twin(1);
    let second = twin(2);
    conn.execute_batch(
        "CREATE TEMP TRIGGER refused BEFORE DELETE ON documents BEGIN SELECT RAISE(ABORT, 'refused'); END",
    )
    .unwrap();

    assert_eq!(
        merge_twins(conn, &root, testing::t0()).unwrap(),
        Merged { gone: 0, failed: 1 }
    );
    let left: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM documents WHERE id = ?1)",
            [second],
            |row| row.get(0),
        )
        .unwrap();
    assert!(left);
}

#[test]
fn an_invoice_is_the_receipt_of_one_payment_and_takes_a_booking_linked_later() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = paypal(
        conn,
        1,
        "Beispiel Musik AB",
        "999",
        "2026-11-20",
        "1AB23456CD7890123",
    );
    let second = paypal(
        conn,
        2,
        "Beispiel Musik AB",
        "999",
        "2026-11-22",
        "2AB23456CD7890124",
    );
    let invoice = document(
        conn,
        3,
        "invoice",
        "filed",
        &[
            ("sender", "Beispiel Musik"),
            ("gross", "999"),
            ("invoice_date", "2026-11-19"),
        ],
    );
    assert_eq!(
        pair(conn, testing::t0()).unwrap(),
        1,
        "one invoice, one payment"
    );
    let paired: i64 = conn
        .query_row(
            "SELECT count(*) FROM receipts_of WHERE invoice_id = ?1",
            [invoice],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(paired, 1);
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-11-21', -999, 'Lastschrift', 'PayPal')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -999, 'link.test:1', '{}', 'x')",
        params![first, booking],
    )
    .unwrap();
    pair(conn, testing::t0()).unwrap();
    let linked: Option<i64> = conn
        .query_row(
            "SELECT booking_id FROM links WHERE document_id = ?1 AND undone_at IS NULL",
            [invoice],
            |row| row.get(0),
        )
        .optional()
        .unwrap();
    assert_eq!(linked, Some(booking));
    let _ = second;
    assert!(
        !names_match("H&M", "Schmidt GmbH"),
        "a short name inside another is none"
    );
    assert!(names_match("Beispiel Musik AB", "Beispiel Musik"));
}

#[test]
fn a_receipt_of_another_gross_is_asked_about_and_once_paired_shares_one_booking() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let receipt = paypal(
        conn,
        1,
        "Beispiel Musik AB",
        "1039",
        "2026-11-20",
        "1AB23456CD7890123",
    );
    let invoice = document(
        conn,
        2,
        "invoice",
        "filed",
        &[
            ("sender", "Beispiel Musik"),
            ("gross", "1000"),
            ("invoice_date", "2026-11-19"),
        ],
    );
    for (number, sender, gross, day) in [
        (3, "Beispiel Musik", "2000", "2026-11-19"),
        (4, "Anderer Laden", "1000", "2026-11-19"),
        (5, "Beispiel Musik", "1010", "2026-12-30"),
    ] {
        document(
            conn,
            number,
            "invoice",
            "filed",
            &[("sender", sender), ("gross", gross), ("invoice_date", day)],
        );
    }
    assert_eq!(
        pair(conn, testing::t0()).unwrap(),
        0,
        "another gross is no pair by itself"
    );
    assert_eq!(
        pair_questions(conn).unwrap(),
        [Asked {
            receipt,
            invoice,
            day: "2026-11-19".into(),
            cents: 1000
        }]
    );
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    let mut bookings = Vec::new();
    for (day, cents) in [("2026-11-22", -1039), ("2026-12-19", -1000)] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, ?2, ?3, 'Lastschrift', 'PayPal Europe Ihr Einkauf bei Beispiel Musik')",
            params![account, day, cents],
        )
        .unwrap();
        bookings.push(conn.last_insert_rowid());
    }
    assert!(answer_pair(conn, receipt, true, testing::t0()).unwrap());
    assert_eq!(pair_of(conn, receipt).unwrap(), its_invoice(invoice));
    assert!(pair_questions(conn).unwrap().is_empty(), "answered");
    let booking_of = |document: i64| -> Vec<i64> {
        conn.prepare("SELECT booking_id FROM links WHERE document_id = ?1 AND undone_at IS NULL")
            .unwrap()
            .query_map([document], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert_eq!(booking_of(receipt), [bookings[0]]);
    assert_eq!(
        booking_of(invoice),
        [bookings[0]],
        "one payment, one booking, never next month's of the invoice's amount"
    );
    assert!(
        !answer_pair(conn, receipt, true, testing::t0()).unwrap(),
        "no question, no answer"
    );

    let other = paypal(
        conn,
        6,
        "Beispiel Kino",
        "1275",
        "2026-11-20",
        "9ZY87654XW3210987",
    );
    document(
        conn,
        7,
        "invoice",
        "filed",
        &[
            ("sender", "Beispiel Kino"),
            ("gross", "1250"),
            ("invoice_date", "2026-11-21"),
        ],
    );
    assert_eq!(pair_questions(conn).unwrap().len(), 1);
    assert!(answer_pair(conn, other, false, testing::t0()).unwrap());
    assert!(pair_questions(conn).unwrap().is_empty());
    assert_eq!(pair_of(conn, other).unwrap(), None);
}

#[test]
fn an_authorisation_of_another_gross_is_not_asked_about_an_invoice() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let values = |gross: &'static str| {
        [
            ("sender", "Beispiel Tankstelle"),
            ("gross", gross),
            ("invoice_date", "2026-11-21"),
        ]
    };
    document(conn, 1, "invoice", "filed", &values("1961"));
    let receipt = document(conn, 2, "receipt", "filed", &values("2000"));
    assert_eq!(pair_questions(conn).unwrap().len(), 1, "a receipt is asked");
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, '1', '1', 'code:6', 1, 700.0, 'x')",
        params![receipt, crate::readers::paypal::AUTHORISED],
    )
    .unwrap();
    assert!(
        pair_questions(conn).unwrap().is_empty(),
        "what was authorised is not what was paid"
    );
}

fn its_invoice(invoice: i64) -> Option<DocumentPair> {
    Some(DocumentPair::its_invoice(invoice))
}

fn its_receipt(receipt: i64) -> Option<DocumentPair> {
    Some(DocumentPair::its_receipt(receipt))
}
