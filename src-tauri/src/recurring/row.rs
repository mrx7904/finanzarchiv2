//! What the list of recurring payments reads beside a run: the category of its party and each payment of it.

use rusqlite::{Connection, OptionalExtension};

/// The name of the category of a party, when it has one.
pub fn category_of_party(conn: &Connection, party: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT c.name FROM parties p JOIN categories c ON c.id = p.category_id WHERE p.id = ?1",
        [party],
        |row| row.get(0),
    )
    .optional()
}

/// One payment of a run as it was booked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paid {
    /// `YYYY-MM-DD` as stored.
    pub day: String,
    pub cents: i64,
}

pub fn paid(conn: &Connection, booking: i64) -> rusqlite::Result<Paid> {
    conn.query_row(
        "SELECT day, amount_cents FROM bookings WHERE id = ?1",
        [booking],
        |row| {
            Ok(Paid {
                day: row.get(0)?,
                cents: row.get(1)?,
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::testing;

    fn party(conn: &Connection) -> i64 {
        crate::parties::party_of(conn, "Beispiel Versicherung AG", None, testing::t0())
            .unwrap()
            .unwrap()
    }

    #[test]
    fn a_party_names_its_category_and_none_without_one() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let party = party(conn);
        assert_eq!(category_of_party(conn, party).unwrap(), None);
        conn.execute(
            "INSERT INTO categories (name, direction, position) VALUES ('Beispielkategorie', 'out', 99)",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE parties SET category_id = ?2 WHERE id = ?1",
            params![party, conn.last_insert_rowid()],
        )
        .unwrap();
        assert_eq!(
            category_of_party(conn, party).unwrap().as_deref(),
            Some("Beispielkategorie")
        );
    }

    #[test]
    fn a_payment_is_its_day_and_amount_as_booked() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let account = crate::statements::account_of(
            conn,
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            testing::t0(),
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, '2026-03-01', -4990, 'Lastschrift', '', ?2)",
            params![account, party(conn)],
        )
        .unwrap();
        assert_eq!(
            paid(conn, conn.last_insert_rowid()).unwrap(),
            Paid {
                day: "2026-03-01".into(),
                cents: -4_990
            }
        );
    }
}
