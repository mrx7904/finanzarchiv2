//! Which parties the model is asked about first.

use super::test_rows::{opened, party_with_bookings, with_conn};
use super::*;

#[test]
fn the_parties_asked_first_are_those_with_the_most_bookings_that_count() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    let order = with_conn(&archive, |conn| {
        let read_again = party_with_bookings(
            conn,
            "Beispiel Verlag GmbH",
            -1_200,
            &["2026-01-05", "2026-01-05", "2026-01-05"],
            "Abo",
        );
        let twice = party_with_bookings(
            conn,
            "Beispiel Musik AB",
            -999,
            &["2026-01-07", "2026-02-07"],
            "Abo",
        );
        // Two bookings of a statement read again are replaced by the third, so one counts.
        conn.execute(
            "UPDATE bookings SET replaced_by = (SELECT max(id) FROM bookings WHERE party_id = ?1)
             WHERE party_id = ?1 AND id < (SELECT max(id) FROM bookings WHERE party_id = ?1)",
            [read_again],
        )
        .unwrap();
        (waiting(conn, 10).unwrap(), [twice, read_again])
    });
    assert_eq!(order.0, order.1);
}
