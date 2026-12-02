use rusqlite::params;

use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn document(conn: &Connection, number: u8, kind: &str, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', ?2, 'd.pdf', ?3, 1, 'dialog', 'x', 'filed')",
        params![format!("{number:064x}"), kind, name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn account(conn: &Connection, iban: &str) -> i64 {
    crate::statements::account_of(conn, iban, Some("Beispielbank eG"), testing::t0()).unwrap()
}

fn booking(conn: &Connection, account: i64, cents: i64, other: &str) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-10', ?2, 'Lastschrift', ?3, '')",
        params![account, cents, other],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn keys(joined: &Joined) -> Vec<String> {
    joined.cards.iter().map(|card| card.thing.key()).collect()
}

#[test]
fn an_invoice_shows_its_receipt_its_order_its_booking_and_what_the_booking_stands_in() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let invoice = document(conn, 1, "invoice", "Rechnung Beispiel Musik");
    let receipt = document(conn, 2, "receipt", "PayPal Beispiel Musik");
    let statement = document(conn, 3, "statement", "Kontoauszug März");
    conn.execute(
        "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, 'receipt.seller-invoice:1', 'x')",
        params![receipt, invoice],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO orders (shop, order_number, ordered_at, total_cents, document_id, found_at) VALUES ('Amazon', '123-1234567-1234567', '2026-03-01', 4999, ?1, 'x')",
        [invoice],
    )
    .unwrap();
    let order = conn.last_insert_rowid();
    let giro = account(conn, "DE89370400440532013000");
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'test', '2026-03-01', '2026-03-31', 0, 0, 0, 'x')",
        params![statement, giro],
    )
    .unwrap();
    let statement_row = conn.last_insert_rowid();
    let paid = booking(conn, giro, -4999, "PayPal Europe");
    conn.execute(
        "UPDATE bookings SET statement_id = ?2 WHERE id = ?1",
        params![paid, statement_row],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -4999, 'link.receipt:1', '{}', 'x')",
        params![invoice, paid],
    )
    .unwrap();
    let link = conn.last_insert_rowid();
    // Another booking in the same statement does not belong to this invoice.
    let other = booking(conn, giro, -1250, "Beispiel Markt");
    conn.execute(
        "UPDATE bookings SET statement_id = ?2 WHERE id = ?1",
        params![other, statement_row],
    )
    .unwrap();
    crate::taxes::assign(
        conn,
        crate::taxes::On::Document(invoice),
        &crate::taxes::Assignment {
            category: "arbeitsmittel".into(),
            share_percent: 100,
            refunded_cents: 0,
            labour_cents: None,
        },
        testing::t0(),
    )
    .unwrap();

    let joined = of(conn, Thing::Document(invoice)).unwrap();
    let found = keys(&joined);
    assert_eq!(
        found[0],
        format!("document:{invoice}"),
        "the thing asked first"
    );
    for expected in [
        Thing::Document(receipt),
        Thing::Order(order),
        Thing::Booking(paid),
        Thing::Document(statement),
        Thing::Account(giro),
    ] {
        assert!(found.contains(&expected.key()), "{expected:?}");
    }
    assert!(
        !found.contains(&Thing::Booking(other).key()),
        "the statement ends a path"
    );
    assert!(
        joined
            .cards
            .iter()
            .any(|card| card.kind == "Steuer" && card.name == "Arbeitsmittel")
    );
    let paid_join = joined
        .joins
        .iter()
        .find(|join| join.to == Thing::Booking(paid))
        .unwrap();
    assert_eq!(paid_join.undo, Some(Undo::Link(link)));
    assert_eq!(
        why(&paid_join.rule),
        "Die Buchung des Zahlungsbelegs gehört auch zu seiner Rechnung."
    );
    let pair = joined
        .joins
        .iter()
        .find(|join| join.to == Thing::Document(receipt))
        .unwrap();
    assert_eq!(pair.undo, None, "a pairing has no Rückgängig");
    // Every join leads between two cards of the picture, and none twice.
    for join in &joined.joins {
        assert!(found.contains(&join.from.key()) && found.contains(&join.to.key()));
    }
    let lines: BTreeSet<_> = joined
        .joins
        .iter()
        .map(|join| (join.from, join.to))
        .collect();
    assert_eq!(lines.len(), joined.joins.len());
    // Asked from the booking, the same invoice and its receipt are found.
    let from_booking = keys(&of(conn, Thing::Booking(paid)).unwrap());
    assert!(from_booking.contains(&Thing::Document(invoice).key()));
    assert!(from_booking.contains(&Thing::Document(receipt).key()));
}

#[test]
fn a_move_joins_its_two_halves_and_a_thing_alone_stands_alone() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    let savings = account(conn, "GB82WEST12345698765432");
    let out = booking(conn, giro, -50_000, "Umbuchung");
    let into = booking(conn, savings, 50_000, "Umbuchung");
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.own-iban:1', '{}', 'x')",
        params![out, into],
    )
    .unwrap();
    let pair = conn.last_insert_rowid();
    let joined = of(conn, Thing::Booking(out)).unwrap();
    let found = keys(&joined);
    for expected in [
        Thing::Booking(into),
        Thing::Account(giro),
        Thing::Account(savings),
    ] {
        assert!(found.contains(&expected.key()), "{expected:?}");
    }
    let half = joined
        .joins
        .iter()
        .find(|join| join.to == Thing::Booking(into))
        .unwrap();
    assert_eq!(half.undo, Some(Undo::Move(pair)));

    let alone = document(conn, 9, "other", "Brief");
    let joined = of(conn, Thing::Document(alone)).unwrap();
    assert_eq!(joined.cards.len(), 1);
    assert!(joined.joins.is_empty());
    assert_eq!(of(conn, Thing::Document(9999)).unwrap(), Joined::default());
}

#[test]
fn the_rules_that_decide_a_question_by_themselves_say_why() {
    // #170: every automatic decision has its own sentence, never the one of an unknown rule.
    for rule in [
        crate::links::RULE_NEAR,
        crate::links::RULE_EARLY,
        crate::links::RULE_AUTHORISED,
    ] {
        assert_ne!(why(rule), why("unknown"), "{rule}");
    }
}
