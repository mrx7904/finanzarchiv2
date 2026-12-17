use rusqlite::params;

use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn invoice(conn: &Connection, number: u8, date: &str, due: Option<&str>) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'invoice', ?2, 1, 'dialog', ?3, 'filed')",
        params![format!("{number:064x}"), format!("r{number}.pdf"), format!("{date}T08:00:00Z")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    let value = |field: &str, value: &str| {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:3', 'x')",
            params![id, field, value],
        )
        .unwrap();
    };
    value("invoice_date", date);
    if let Some(due) = due {
        value("due_date", due);
    }
    value("gross", "4999");
    id
}

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

#[test]
fn an_invoice_without_a_gross_is_neither_open_nor_overdue() {
    let dir = tempfile::tempdir().unwrap();
    let Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let with_gross = invoice(conn, 1, "2026-10-01", None);
    let without = invoice(conn, 2, "2026-10-01", None);
    conn.execute(
        "DELETE FROM field_values WHERE document_id = ?1 AND field = 'gross'",
        [without],
    )
    .unwrap();
    let found = payments(conn, day("2026-11-27")).unwrap();
    assert!(found.contains_key(&with_gross));
    assert!(!found.contains_key(&without), "it says nothing");
    assert_eq!(overdue(conn, day("2026-11-27")).unwrap(), 0);
}

#[test]
fn an_invoice_is_paid_by_a_link_or_a_receipt_open_overdue_or_no_longer_expected() {
    let dir = tempfile::tempdir().unwrap();
    let Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    // The account's first statement begins on 2026-01-01. Before that day no booking is known.
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let statement_document = invoice(conn, 99, "2026-02-01", None);
    conn.execute(
        "UPDATE documents SET kind = 'statement' WHERE id = ?1",
        [statement_document],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'test', '2026-01-01', '2026-01-31', 0, 0, 0, 'x')",
        params![statement_document, account],
    )
    .unwrap();

    let linked = invoice(conn, 1, "2026-03-02", Some("2026-03-16"));
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-10', -4999, 'Lastschrift', 'Beispiel Musik GmbH', 'R-1')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -4999, 'link.test:1', '{}', 'x')",
        params![linked, booking],
    )
    .unwrap();

    let by_receipt = invoice(conn, 2, "2026-03-04", None);
    let receipt = invoice(conn, 3, "2026-03-05", None);
    conn.execute(
        "UPDATE documents SET kind = 'receipt' WHERE id = ?1",
        [receipt],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, 'pair.test:1', 'x')",
        params![receipt, by_receipt],
    )
    .unwrap();

    let open = invoice(conn, 4, "2026-11-20", Some("2026-12-04"));
    let overdue = invoice(conn, 5, "2026-10-01", None);
    let too_old = invoice(conn, 6, "2025-11-15", Some("2025-11-29"));

    let today = day("2026-11-27");
    let found = payments(conn, today).unwrap();
    assert_eq!(
        found[&linked],
        Payment::Paid {
            day: Some(day("2026-03-10"))
        }
    );
    assert_eq!(
        found[&by_receipt],
        Payment::Paid {
            day: Some(day("2026-03-05"))
        }
    );
    assert_eq!(
        found[&open],
        Payment::Open {
            due: day("2026-12-04")
        }
    );
    assert_eq!(
        found[&overdue],
        Payment::Overdue {
            due: day("2026-10-31")
        }
    );
    assert_eq!(found[&too_old], Payment::NotExpected);
    assert!(!found.contains_key(&receipt), "a receipt is no invoice");
    assert_eq!(found[&overdue].word(), Some("überfällig"));
    assert_eq!(found[&too_old].word(), None);
    assert_eq!(super::overdue(conn, today).unwrap(), 1);
    let looked = crate::chat::lookup(
        conn,
        &crate::chat::Step {
            tool: Some("offene_rechnungen".into()),
            ..Default::default()
        },
        today,
    )
    .unwrap();
    assert!(!looked.empty);
    assert!(looked.lines[0].starts_with("2 offene Rechnungen, zusammen 99,98 €, davon 1 "));
    assert!(looked.lines[1].contains("überfällig, fällig am 31.10.2026"));
    assert!(looked.lines[2].contains("offen, fällig am 04.12.2026"));
    assert!(looked.amounts.contains("49,99€"));
    assert_eq!(
        looked.sources,
        [
            crate::chat::Source::Document(overdue),
            crate::chat::Source::Document(open)
        ]
    );
    conn.execute("UPDATE links SET undone_at = 'x'", [])
        .unwrap();
    assert_eq!(
        payments(conn, today).unwrap()[&linked],
        Payment::Overdue {
            due: day("2026-03-16")
        }
    );
}

#[test]
fn a_payment_crosses_the_border_as_the_text_the_window_knew() {
    let on = Some(day("2026-03-01"));
    let due = day("2026-03-31");
    let cases = [
        (Payment::Paid { day: on }, Some("paid")),
        (
            Payment::PaidBy {
                party: 1,
                name: "Beispiel Person".to_owned(),
                day: on,
                share: 100,
            },
            Some("paid"),
        ),
        (Payment::Outside { day: on }, Some("paid")),
        (Payment::Credited { day: on }, Some("credited")),
        (Payment::Open { due }, Some("open")),
        (Payment::Overdue { due }, Some("overdue")),
        (Payment::NotExpected, None),
    ];
    for (payment, text) in cases {
        assert_eq!(
            serde_json::to_value(payment.state()).unwrap(),
            serde_json::json!(text)
        );
    }
}
