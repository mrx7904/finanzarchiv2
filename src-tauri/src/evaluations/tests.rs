use super::*;
use crate::archive::{self, Opened};
use crate::paid_by;
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn account(conn: &Connection, iban: &str) -> i64 {
    crate::statements::account_of(conn, iban, Some("Beispielbank eG"), testing::t0()).unwrap()
}

fn booking(
    conn: &Connection,
    account: i64,
    day: &str,
    cents: i64,
    party: Option<i64>,
    category: Option<i64>,
) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id, category_id) VALUES (?1, 0, ?2, ?3, 'Buchung', '', ?4, ?5)",
        params![account, day, cents, party, category],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap_or_else(|_| panic!("no category {name}"))
}

fn party(conn: &Connection, name: &str, category: Option<i64>) -> i64 {
    let id = crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = ?2 WHERE id = ?1",
        params![id, category],
    )
    .unwrap();
    id
}

#[test]
fn a_year_counts_each_booking_once_by_its_side_and_a_refund_lowers_its_category() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    let savings = account(conn, "GB82WEST12345698765432");
    let directions: Vec<(String, String)> = conn
        .prepare("SELECT name, direction FROM categories ORDER BY position")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let out_name = &directions.iter().find(|(_, d)| d == "out").unwrap().0;
    let in_name = &directions.iter().find(|(_, d)| d == "in").unwrap().0;
    let spend = category(conn, out_name);
    let earn = category(conn, in_name);
    let shop = party(conn, "Beispiel Laden", Some(spend));
    let employer = party(conn, "Beispiel Arbeitgeber", Some(earn));

    booking(conn, giro, "2026-01-31", 300_000, Some(employer), None);
    booking(conn, giro, "2026-02-03", -5_000, Some(shop), None);
    // The shop pays 10,00 back in March: a refund, it lowers the spending.
    booking(conn, giro, "2026-03-04", 1_000, Some(shop), None);
    // An unknown party, no category: money out is spending.
    booking(conn, giro, "2026-03-10", -2_500, None, None);
    // A move between own accounts counts nowhere.
    let out = booking(conn, giro, "2026-04-01", -50_000, None, None);
    let inn = booking(conn, savings, "2026-04-01", 50_000, None, None);
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.same-day:1', '{}', 'x')",
        params![out, inn],
    )
    .unwrap();
    // A booking replaced by its CSV twin counts once.
    let twin = booking(conn, giro, "2026-05-02", -1_200, Some(shop), None);
    let pdf = booking(conn, giro, "2026-05-02", -1_200, Some(shop), None);
    conn.execute(
        "UPDATE bookings SET replaced_by = ?1 WHERE id = ?2",
        params![twin, pdf],
    )
    .unwrap();
    // The year before is not this year.
    booking(conn, giro, "2025-12-31", -9_999, Some(shop), None);

    let year = year(conn, 2026).unwrap();
    assert_eq!(
        year.total(Side::Income),
        Sum {
            cents: 300_000,
            count: 1
        }
    );
    assert_eq!(
        year.total(Side::Spending),
        Sum {
            cents: 5_000 - 1_000 + 2_500 + 1_200,
            count: 4
        }
    );
    assert_eq!(
        year.spending[2].cents,
        -1_000 + 2_500,
        "March: the refund and the unknown"
    );
    assert_eq!(
        year.income[3].cents + year.spending[3].cents,
        0,
        "the move counts nowhere"
    );
    let shop_category = year
        .categories
        .iter()
        .find(|part| part.id == Some(spend))
        .unwrap();
    assert_eq!(
        shop_category.sum,
        Sum {
            cents: 5_000 - 1_000 + 1_200,
            count: 3
        }
    );
    assert_eq!(
        year.categories.last().unwrap().id,
        None,
        "Ohne Kategorie last"
    );
    let shop_party = year
        .parties
        .iter()
        .find(|part| part.id == Some(shop))
        .unwrap();
    assert_eq!(shop_party.side, Side::Spending);
    assert_eq!(years(conn).unwrap(), [2026, 2025]);
}

#[test]
fn the_side_of_a_booking() {
    assert_eq!(side_of(1_000, None), (Side::Income, 1_000));
    assert_eq!(side_of(-1_000, None), (Side::Spending, 1_000));
    assert_eq!(
        side_of(1_000, Some("out")),
        (Side::Spending, -1_000),
        "a refund"
    );
    assert_eq!(
        side_of(-1_000, Some("in")),
        (Side::Income, -1_000),
        "income paid back"
    );
    assert_eq!(side_of(-1_000, Some("out")), (Side::Spending, 1_000));
}

#[test]
fn a_transfer_for_an_invoice_someone_else_paid_counts_in_the_category_of_the_invoices_party() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    let spending: Vec<i64> = conn
        .prepare("SELECT id FROM categories WHERE direction = 'out' ORDER BY position")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let (travel, gifts) = (spending[0], spending[1]);
    let seller = party(conn, "Beispiel Reisen GmbH", Some(travel));
    // The owner put the friend into a category of her own: without the link her transfers count there.
    let erika = party(conn, "Erika Beispiel", Some(gifts));
    conn.execute(
        "UPDATE parties SET category_by = 'owner' WHERE id = ?1",
        [erika],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', 'invoice', 'r.pdf', 1, 'dialog', '2026-03-02T08:00:00Z', 'filed', ?2)",
        params![format!("{:064x}", 1), seller],
    )
    .unwrap();
    let bill = conn.last_insert_rowid();
    for (field, value) in [("invoice_date", "2026-03-02"), ("gross", "100000")] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 'x')",
            params![bill, field, value],
        )
        .unwrap();
    }
    // 400,00 € for the invoice, of a transfer of 450,00 €: the 50,00 € left stay the person's. And one that is hers alone.
    let back = booking(conn, giro, "2026-03-20", -45_000, Some(erika), None);
    booking(conn, giro, "2026-04-02", -2_000, Some(erika), None);
    let before = year(conn, 2026).unwrap();
    assert_eq!(before.total(Side::Spending).cents, 47_000);
    assert!(before.categories.iter().all(|part| part.id != Some(travel)));

    // A second invoice takes the rest of the transfer but 50,00 €, so the first gets 400,00 €.
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', 'invoice', 'k.pdf', 1, 'dialog', '2026-03-03T08:00:00Z', 'filed', ?2)",
        params![format!("{:064x}", 2), seller],
    )
    .unwrap();
    let small = conn.last_insert_rowid();
    for (field, value) in [("invoice_date", "2026-03-03"), ("gross", "40000")] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 'x')",
            params![small, field, value],
        )
        .unwrap();
    }
    let mark = |document, back: &[i64]| {
        paid_by::mark(conn, document, paid_by::by(erika, back), testing::t0()).unwrap()
    };
    assert_eq!(mark(small, &[back]), 40_000);
    // The large invoice was paid by her as well, and the owner gave nothing back for it.
    assert_eq!(mark(bill, &[]), 0);

    let after = year(conn, 2026).unwrap();
    // What left the owner is what it was: the 1.000,00 € the person paid count nowhere.
    assert_eq!(after.total(Side::Spending).cents, 47_000);
    let of = |category: i64| {
        after
            .categories
            .iter()
            .find(|part| part.id == Some(category) && part.side == Side::Spending)
            .map(|part| part.sum.cents)
    };
    assert_eq!(
        of(travel),
        Some(40_000),
        "the part counts where the invoice's party counts"
    );
    assert_eq!(
        of(gifts),
        Some(5_000 + 2_000),
        "what no invoice took stays the person's"
    );
    let of_party = |party: i64| {
        after
            .parties
            .iter()
            .find(|part| part.id == Some(party))
            .map(|part| part.sum.cents)
    };
    assert_eq!(of_party(seller), Some(40_000));
    assert_eq!(of_party(erika), Some(7_000));
    assert_eq!(
        after.spending[2].cents, 45_000,
        "March, the month the money moved"
    );

    let shown = steps::of_year(conn, 2026, jiff::civil::date(2027, 1, 15)).unwrap();
    let row = shown
        .grid
        .iter()
        .find(|row| row.id == Some(travel))
        .expect("the category of the invoice's party");
    assert_eq!(row.months[2], 40_000);

    crate::paid_by::undo(conn, small, testing::t0()).unwrap();
    let undone = year(conn, 2026).unwrap();
    assert!(undone.categories.iter().all(|part| part.id != Some(travel)));
    assert_eq!(undone.total(Side::Spending).cents, 47_000);
}

#[test]
fn a_year_with_nothing_but_an_invoice_paid_outside_is_one_of_the_years() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    booking(conn, giro, "2026-05-04", -1_000, None, None);
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'invoice', 'r.pdf', 1, 'dialog', '2024-06-01T08:00:00Z', 'filed')",
        params![format!("{:064x}", 7)],
    )
    .unwrap();
    let bill = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO paid_outside (document_id, cents, day, rule, inputs, decided_at) VALUES (?1, 5000, '2024-06-01', 'owner', '{}', 'x')",
        [bill],
    )
    .unwrap();
    assert_eq!(year(conn, 2024).unwrap().total(Side::Spending).cents, 5_000);
    assert_eq!(years(conn).unwrap(), [2026, 2024]);
}
