use super::*;
use crate::categorize::test_rows::{opened, party_with_bookings, with_conn};

#[test]
fn a_booking_another_replaced_turns_no_party_against_its_rule_at_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let shop = party_with_bookings(conn, "REWE Beispielstadt", -500, &["2026-01-05"], "");
        party_with_bookings(
            conn,
            "REWE Beispielstadt",
            500,
            &["2026-01-06", "2026-01-07"],
            "",
        );
        conn.execute(
            "UPDATE bookings SET replaced_by = (SELECT min(id) FROM bookings) WHERE amount_cents > 0",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE parties SET category_id = (SELECT id FROM categories WHERE name = 'Lebensmittel'),
                category_by = 'model', category_asked_at = 'x' WHERE id = ?1",
            [shop],
        )
        .unwrap();

        assert_eq!(
            rules_over_model(conn).unwrap(),
            0,
            "the one booking that counts takes money out, as in a pass"
        );
    });
}

#[test]
fn an_amount_of_0_is_neither_money_in_nor_money_out() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let party = party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
        party_with_bookings(
            conn,
            "Beispiel Musik AB",
            0,
            &["2026-02-05", "2026-03-05"],
            "Abo",
        );

        let context = context_of(conn, party).unwrap();
        assert_eq!((context.outgoing, context.incoming), (1, 0));
    });
}
