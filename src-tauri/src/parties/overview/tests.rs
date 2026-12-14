use rusqlite::params;

use super::*;
use crate::parties::{assign, merge, party_of, split, undo};
use crate::testing::{self, ready_at as ready};

fn book(conn: &Connection, other: &str, cents: i64) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let position: i64 = conn
        .query_row("SELECT count(*) FROM bookings", [], |row| row.get(0))
        .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, ?2, '2026-02-10', ?3, 'Lastschrift', ?4, 'Einkauf')",
        params![account, position, cents, other],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn party(conn: &Connection, booking: i64) -> i64 {
    conn.query_row(
        "SELECT party_id FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get(0),
    )
    .unwrap()
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap()
}

/// The spending of a party in 2026 as Auswertungen sums it.
fn spent(conn: &Connection, party: i64) -> i64 {
    crate::evaluations::year(conn, 2026)
        .unwrap()
        .parties
        .iter()
        .find(|part| part.id == Some(party))
        .map_or(0, |part| part.sum.cents)
}

#[test]
fn a_join_moves_everything_and_keeps_the_category_of_the_party_kept_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = book(conn, "Muster Bäckerei", -500);
    let second = book(conn, "Bäckerei Muster Filiale 2", -300);
    book(conn, "Muster Bäckerei", -200);
    assign(conn, testing::t0()).unwrap();
    let (kept, joined) = (party(conn, first), party(conn, second));
    assert_ne!(kept, joined);
    set_category(
        conn,
        kept,
        Some(category(conn, "Lebensmittel")),
        testing::t0(),
    )
    .unwrap();
    set_category(
        conn,
        joined,
        Some(category(conn, "Restaurant und Café")),
        testing::t0(),
    )
    .unwrap();
    assert_eq!((spent(conn, kept), spent(conn, joined)), (700, 300));

    let correction = merge(conn, joined, kept, testing::t0()).unwrap();
    let parties = list(conn).unwrap();
    assert!(
        parties.iter().all(|line| line.id != joined),
        "a party emptied by a join is not listed"
    );
    let line = parties.iter().find(|line| line.id == kept).unwrap();
    assert_eq!(line.bookings, 3);
    assert_eq!(line.spellings.len(), 2);
    assert_eq!(line.category, Some(category(conn, "Lebensmittel")));
    assert_eq!(line.category_by, Some(CategoryBy::Owner));
    assert_eq!(
        crate::parties::category_of(conn, second).unwrap(),
        Some(category(conn, "Lebensmittel")),
        "the category of the party kept counts"
    );
    assert_eq!(spent(conn, kept), 1000, "the evaluations follow at once");

    let found = spellings(conn, kept).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|one| (one.spelling.as_str(), one.bookings))
            .collect::<Vec<_>>(),
        [("Muster Bäckerei", 2), ("Bäckerei Muster Filiale 2", 1)]
    );

    assert!(undo(conn, correction, testing::t0()).unwrap());
    assert_eq!((spent(conn, kept), spent(conn, joined)), (700, 300));
    assert!(list(conn).unwrap().iter().any(|line| line.id == joined));
}

#[test]
fn a_spelling_parted_takes_its_bookings_and_a_name_given_stays_when_more_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = book(conn, "Beispiel Markt", -1000);
    assign(conn, testing::t0()).unwrap();
    let party_id = party(conn, shop);
    // A second spelling that the IBAN joined though it is another shop.
    party_of(conn, "Beispiel Kiosk", None, testing::t0()).unwrap();
    let kiosk_party: i64 = conn
        .query_row(
            "SELECT party_id FROM party_aliases WHERE spelling = 'Beispiel Kiosk'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    merge(conn, kiosk_party, party_id, testing::t0()).unwrap();
    let kiosk = book(conn, "Beispiel Kiosk", -250);
    assign(conn, testing::t0()).unwrap();
    assert_eq!(party(conn, kiosk), party_id);
    assert_eq!(spent(conn, party_id), 1250);

    let alias = spellings(conn, party_id)
        .unwrap()
        .into_iter()
        .find(|one| one.spelling == "Beispiel Kiosk")
        .unwrap();
    let parted = split(conn, alias.id, testing::t0()).unwrap();
    let own = party(conn, kiosk);
    assert_ne!(own, party_id);
    assert_eq!((spent(conn, party_id), spent(conn, own)), (1000, 250));
    assert!(undo(conn, parted, testing::t0()).unwrap());
    assert_eq!(spent(conn, party_id), 1250);

    rename(conn, party_id, "  Mein   Markt ").unwrap();
    assert_eq!(rename(conn, party_id, " "), Err(RenameError::Empty));
    let later = book(conn, "BEISPIEL MARKT", -100);
    assign(conn, testing::t0()).unwrap();
    assert_eq!(party(conn, later), party_id);
    let line = list(conn)
        .unwrap()
        .into_iter()
        .find(|line| line.id == party_id)
        .unwrap();
    assert_eq!(line.name, "Mein Markt");
}

#[test]
fn who_chose_a_category_is_read_and_sent_as_the_word_it_is_stored_as() {
    use CategoryBy::{Model, Owner};
    let conn = Connection::open_in_memory().unwrap();
    for (by, word) in [(Owner, "owner"), (Model, "model")] {
        assert_eq!(serde_json::to_value(by).unwrap(), word);
        let read: CategoryBy = conn
            .query_row("SELECT ?1", [word], |row| row.get(0))
            .unwrap();
        assert_eq!(read, by);
    }
}
