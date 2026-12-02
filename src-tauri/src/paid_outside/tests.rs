use rusqlite::params;

use super::*;
use crate::archive::{self, Opened};
use crate::evaluations::{Side, year};
use crate::invoices::{Payment, payments};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// The one account, with a statement that begins on 2026-01-01, so an invoice of 2026 is expected to be paid.
fn account(conn: &Connection) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'statement', 'auszug.pdf', 1, 'dialog', '2026-02-01T08:00:00Z', 'filed')",
        [format!("{:064x}", 250)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'test', '2026-01-01', '2026-01-31', 0, 0, 0, 'x')",
        params![conn.last_insert_rowid(), account],
    )
    .unwrap();
    account
}

/// A filed document of an invented seller with its values as code read them.
fn document(
    conn: &Connection,
    number: u8,
    kind: &str,
    seller: i64,
    values: &[(&str, &str)],
) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', '2026-03-02T08:00:00Z', 'filed', ?4)",
        params![format!("{number:064x}"), kind, format!("r{number}.pdf"), seller],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

#[test]
fn an_invoice_paid_from_an_account_without_statements_is_paid_and_counts_as_spending() {
    // #167 Required 7, invented: a hotel paid by a card the archive has no statements of.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn);
    let travel: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE direction = 'out' ORDER BY position LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let hotel = crate::parties::party_of(conn, "Muster Pension", None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = ?2 WHERE id = ?1",
        params![hotel, travel],
    )
    .unwrap();
    let bill = document(
        conn,
        1,
        "invoice",
        hotel,
        &[
            ("gross", "18000"),
            ("invoice_date", "2026-03-02"),
            ("due_date", "2026-03-16"),
        ],
    );
    let today = date("2026-06-01");
    assert_eq!(
        payments(conn, today).unwrap()[&bill],
        Payment::Overdue {
            due: date("2026-03-16")
        }
    );
    assert_eq!(year(conn, 2026).unwrap().total(Side::Spending).cents, 0);

    assert_eq!(mark(conn, bill, testing::t0()).unwrap(), 18_000);
    let paid = payments(conn, today).unwrap();
    assert_eq!(
        paid[&bill],
        Payment::Outside {
            day: Some(date("2026-03-02"))
        }
    );
    assert_eq!(paid[&bill].code(), Some("paid"));
    assert!(paid[&bill].outside());
    assert_eq!(crate::invoices::overdue(conn, today).unwrap(), 0);
    // The amount is spending of the owner, in March, under the seller and its category, although no booking has it.
    let counted = year(conn, 2026).unwrap();
    assert_eq!(counted.total(Side::Spending).cents, 18_000);
    assert_eq!(counted.spending[2].cents, 18_000);
    assert!(
        counted
            .categories
            .iter()
            .any(|part| part.id == Some(travel) && part.sum.cents == 18_000),
        "{:?}",
        counted.categories
    );
    assert!(
        counted
            .parties
            .iter()
            .any(|part| part.id == Some(hotel) && part.sum.cents == 18_000)
    );
    // A decision with what it saw, and one at a time.
    let (rule, inputs): (String, String) = conn
        .query_row(
            "SELECT rule, inputs FROM paid_outside WHERE document_id = ?1 AND undone_at IS NULL",
            [bill],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(rule, RULE);
    assert!(inputs.contains("18000"), "{inputs}");
    assert!(matches!(
        mark(conn, bill, testing::t0()),
        Err(MarkError::Refused(Refused::Invoice))
    ));

    // The rules leave it alone, also when a booking of its amount and seller comes.
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, '2026-03-10', -18000, 'Lastschrift', 'Muster Pension', 'Aufenthalt', ?2)",
        params![giro, hotel],
    )
    .unwrap();
    crate::links::find(conn, testing::t0()).unwrap();
    let links: i64 = conn
        .query_row(
            "SELECT count(*) FROM links WHERE document_id = ?1",
            [bill],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(links, 0);
    assert!(crate::links::asked(conn).unwrap().is_empty());

    // "Rückgängig": open as before, and no spending but the booking's.
    assert!(undo(conn, bill, testing::t0()).unwrap());
    assert!(!undo(conn, bill, testing::t0()).unwrap());
    assert!(matches!(
        payments(conn, today).unwrap()[&bill],
        Payment::Overdue { .. }
    ));
    assert_eq!(
        year(conn, 2026).unwrap().total(Side::Spending).cents,
        18_000,
        "only the booking of 180,00 € counts now"
    );
    assert!(marked(conn).unwrap().is_empty());
}

#[test]
fn only_an_unpaid_filed_invoice_with_a_gross_can_be_marked() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn);
    let shop = crate::parties::party_of(conn, "Muster Versand", None, testing::t0())
        .unwrap()
        .unwrap();
    let values = [("gross", "2500"), ("invoice_date", "2026-03-02")];
    let receipt = document(conn, 1, "receipt", shop, &values);
    let without_gross = document(conn, 2, "invoice", shop, &[("invoice_date", "2026-03-02")]);
    let credit = document(
        conn,
        3,
        "invoice",
        shop,
        &[
            ("gross", "2500"),
            ("invoice_date", "2026-03-02"),
            (crate::readers::means::CREDIT_NOTE, "1"),
        ],
    );
    let linked = document(conn, 4, "invoice", shop, &values);
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-03-05', -2500, 'Lastschrift', 'Einkauf')",
        [giro],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -2500, 'link.test:1', '{}', 'x')",
        params![linked, conn.last_insert_rowid()],
    )
    .unwrap();
    for document in [receipt, without_gross, credit, linked, 999] {
        assert!(
            matches!(
                mark(conn, document, testing::t0()),
                Err(MarkError::Refused(Refused::Invoice))
            ),
            "{document}"
        );
    }
    assert!(marked(conn).unwrap().is_empty());
    // A credit note is never open or overdue: it says something only once its money came in.
    let today = date("2026-06-01");
    assert_eq!(
        payments(conn, today).unwrap()[&credit],
        Payment::NotExpected
    );
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 1, '2026-03-09', 2500, 'Gutschrift', 'Erstattung')",
        [giro],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 2500, 'link.test:1', '{}', 'x')",
        params![credit, conn.last_insert_rowid()],
    )
    .unwrap();
    let credited = payments(conn, today).unwrap();
    assert_eq!(
        credited[&credit],
        Payment::Credited {
            day: Some(date("2026-03-09"))
        }
    );
    assert_eq!(credited[&credit].code(), Some("credited"));
    assert_eq!(credited[&credit].word(), Some("erstattet"));
}
