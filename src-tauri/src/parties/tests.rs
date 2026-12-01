use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// Bookings of one invented account with the given other sides and purposes.
fn bookings(conn: &Connection, sides: &[(&str, &str)]) -> Vec<i64> {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    sides
        .iter()
        .enumerate()
        .map(|(position, (other, purpose))| {
            conn.execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, ?2, '2026-01-15', -1000, 'Lastschrift', ?3, ?4)",
                params![account, position as i64, other, purpose],
            )
            .unwrap();
            conn.last_insert_rowid()
        })
        .collect()
}

fn party(conn: &Connection, booking: i64) -> Option<i64> {
    conn.query_row(
        "SELECT party_id FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn the_categories_start_with_a_list_of_everyday_ones_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let count: i64 = conn
        .query_row("SELECT count(*) FROM categories", [], |row| row.get(0))
        .unwrap();
    assert!(
        (20..=30).contains(&count),
        "{count} categories, the owner asked for 20 to 30"
    );
    assert_eq!(seed_categories(conn).unwrap(), 0, "never twice");
    let added = add_category(conn, "  Haustiere  ", "out").unwrap();
    assert_eq!(
        add_category(conn, "haustiere", "out"),
        Err(CategoryError::Taken("haustiere".into()))
    );
    assert_eq!(add_category(conn, " ", "out"), Err(CategoryError::Empty));
    rename_category(conn, added, "Tiere").unwrap();
    let name: String = conn
        .query_row(
            "SELECT name FROM categories WHERE id = ?1",
            [added],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, "Tiere");
    remove_category(conn, added).unwrap();
}

#[test]
fn spellings_of_one_party_are_one_party_and_an_iban_joins_a_new_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            (
                "Testhaus Energie AG",
                "Abschlag IBAN: DE89 3704 0044 0532 0130 00",
            ),
            ("TESTHAUS ENERGIE", "Abschlag"),
            ("Testhaus-Energie AG,", "Abschlag"),
            ("Stadtwerke Muster", "Neukunde IBAN: DE89370400440532013000"),
            ("Muster Bäckerei", "Brot"),
        ],
    );
    assert_eq!(assign(conn, testing::t0()).unwrap(), 5);
    assert_eq!(assign(conn, testing::t0()).unwrap(), 0, "never twice");
    let first = party(conn, ids[0]);
    assert_eq!(party(conn, ids[1]), first, "case and legal form");
    assert_eq!(party(conn, ids[2]), first, "signs and spaces");
    assert_eq!(party(conn, ids[3]), first, "a new spelling of a known IBAN");
    assert_ne!(party(conn, ids[4]), first);
    let name: String = conn
        .query_row(
            "SELECT name FROM parties WHERE id = ?1",
            [first.unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, "Testhaus Energie");
}

#[test]
fn a_booking_takes_its_partys_category_unless_the_owner_gave_it_another() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("Muster Bäckerei", "Brot"),
            ("Muster Bäckerei", "Kuchen"),
            ("Muster Bäckerei", "Geschenk"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    let food: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE name = 'Lebensmittel'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let gifts: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE name = 'Geschenke und Spenden'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(category_of(conn, ids[0]).unwrap(), None);
    choose_category(conn, ids[0], Some(food), true, testing::t0()).unwrap();
    assert_eq!(
        category_of(conn, ids[1]).unwrap(),
        Some(food),
        "für alle von Muster Bäckerei"
    );
    choose_category(conn, ids[2], Some(gifts), false, testing::t0()).unwrap();
    assert_eq!(
        category_of(conn, ids[2]).unwrap(),
        Some(gifts),
        "the owner's choice for one booking stays"
    );
    assert_eq!(category_of(conn, ids[1]).unwrap(), Some(food));
    let corrections: i64 = conn
        .query_row("SELECT count(*) FROM corrections", [], |row| row.get(0))
        .unwrap();
    assert_eq!(corrections, 2, "each choice is a correction the rule reads");
    remove_category(conn, food).unwrap();
    assert_eq!(category_of(conn, ids[1]).unwrap(), None);
}

#[test]
fn merging_and_splitting_parties_can_be_undone() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("Muster Bäckerei", "Brot"),
            ("Bäckerei Muster Filiale 2", "Brot"),
            ("Muster Bäckerei", "Kuchen"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    let (a, b) = (party(conn, ids[0]).unwrap(), party(conn, ids[1]).unwrap());
    assert_ne!(a, b);
    let merged = merge(conn, b, a, testing::t0()).unwrap();
    assert_eq!(party(conn, ids[1]), Some(a));
    assert!(undo(conn, merged, testing::t0()).unwrap());
    assert!(
        !undo(conn, merged, testing::t0()).unwrap(),
        "nothing left to undo"
    );
    assert_eq!(party(conn, ids[1]), Some(b));

    let alias: i64 = conn
        .query_row(
            "SELECT id FROM party_aliases WHERE party_id = ?1",
            [a],
            |row| row.get(0),
        )
        .unwrap();
    let split_off = split(conn, alias, testing::t0()).unwrap();
    let new = party(conn, ids[0]).unwrap();
    assert_ne!(new, a);
    assert_eq!(
        party(conn, ids[2]),
        Some(new),
        "every booking of that spelling"
    );
    assert!(undo(conn, split_off, testing::t0()).unwrap());
    assert_eq!(party(conn, ids[0]), Some(a));
}

#[test]
fn folding_leaves_out_what_does_not_name_the_party() {
    assert_eq!(fold("Beispiel Stadtwerke GmbH"), "beispielstadtwerke");
    assert_eq!(fold("BEISPIEL-STADTWERKE"), "beispielstadtwerke");
    assert_eq!(fold("  "), "");
    // A card payment (#101): the card, the store's number, the thanks and "station" name no party.
    for spelling in [
        "01126 BEISPIELBURGER",
        "VISA BEISPIELBURGER 00626",
        "Beispielburger",
    ] {
        assert_eq!(fold(spelling), "beispielburger", "{spelling}");
    }
    assert_eq!(
        fold("BEISPIELMARKT SUED SAGT DANKE 035041"),
        "beispielmarktsued"
    );
    assert_eq!(fold("VISA BEISPIELMARKT SUED"), "beispielmarktsued");
    assert_eq!(fold("B+M 633 SAGT VIELEN DANK"), "bm");
    assert_eq!(fold("VISA BEISPIELTANK STATION 286258009"), "beispieltank");
    assert_eq!(fold("Beispiel Bistro GmbH - 16549"), "beispielbistro");
    // What a name of its own holds stays: a short number, a number at the start alone, a word with digits.
    assert_eq!(fold("Beispiel 24"), "beispiel24");
    assert_eq!(fold("1&1"), "11");
    assert_eq!(fold("o2 Beispiel"), "o2beispiel");
    assert_eq!(fold("VISA"), "visa");
}

#[test]
fn parties_of_one_shop_read_before_are_merged_once_unless_the_owner_parted_them() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("01126 BEISPIELBURGER", "Karte"),
            ("01126 BEISPIELBURGER", "Karte"),
            ("VISA BEISPIELBURGER 00626", "Karte"),
            ("00930 BEISPIELBURGER", "Karte"),
            ("BEISPIELMARKT SAGT DANKE 035041", "Karte"),
            ("BEISPIELMARKT SAGT DANKE", "Karte"),
        ],
    );
    // As before #101: each spelling its own party, folded letter by letter.
    for id in &ids {
        let other: String = conn
            .query_row(
                "SELECT other_side FROM bookings WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        let old: String = other
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        let party: Option<i64> = conn
            .query_row(
                "SELECT party_id FROM party_aliases WHERE folded = ?1",
                [&old],
                |row| row.get(0),
            )
            .optional()
            .unwrap();
        let party = party.unwrap_or_else(|| {
            conn.execute(
                "INSERT INTO parties (name, created_at) VALUES (?1, 'x')",
                [&other],
            )
            .unwrap();
            let party = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO party_aliases (party_id, folded, spelling) VALUES (?1, ?2, ?3)",
                params![party, old, other],
            )
            .unwrap();
            party
        });
        conn.execute(
            "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
            params![id, party],
        )
        .unwrap();
    }
    // The owner gave the burger of 00930 a category of their own and parted the market's thanks off.
    let owned = party(conn, ids[3]).unwrap();
    conn.execute(
        "UPDATE parties SET category_id = 12, category_by = 'owner' WHERE id = ?1",
        [owned],
    )
    .unwrap();
    let thanks: i64 = conn
        .query_row(
            "SELECT id FROM party_aliases WHERE spelling = 'BEISPIELMARKT SAGT DANKE'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    split(conn, thanks, testing::t0()).unwrap();
    let parted = party(conn, ids[5]).unwrap();

    assert_eq!(
        refold(conn, testing::t0()).unwrap(),
        2,
        "the two other burgers into the owner's"
    );
    for id in &ids[..4] {
        assert_eq!(
            party(conn, *id),
            Some(owned),
            "every burger is one party, the owner's"
        );
    }
    assert_eq!(
        party(conn, ids[5]),
        Some(parted),
        "what the owner parted stays parted"
    );
    assert_ne!(party(conn, ids[4]), Some(parted));
    assert_eq!(
        refold(conn, testing::t0()).unwrap(),
        0,
        "merged once, never again"
    );
    let spellings: i64 = conn
        .query_row(
            "SELECT count(*) FROM party_aliases WHERE party_id = ?1",
            [owned],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(spellings, 3, "each spelling stays with the party");
    let found = party_of(conn, "VISA BEISPIELBURGER 01772", None, testing::t0()).unwrap();
    assert_eq!(found, Some(owned), "a new store of the shop finds it");
}

#[test]
fn a_booking_once_given_a_reference_as_payee_goes_back_to_its_other_side() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[(
            "PayPal Europe S.a.r.l. et Cie S.C.A",
            "1031234567890/PP.1234.PP/. , Ihr Einkauf bei EREF: 103 1234567890 MREF: ABC",
        )],
    );
    // As before #101: the reference stood as the payee and was a party of its own.
    conn.execute(
        "INSERT INTO parties (name, created_at) VALUES ('EREF: 103 1234567890', 'x')",
        [],
    )
    .unwrap();
    let reference = conn.last_insert_rowid();
    conn.execute("UPDATE bookings SET party_id = ?1", [reference])
        .unwrap();
    assert_eq!(payees(conn, testing::t0()).unwrap(), 1);
    let name: String = conn
        .query_row(
            "SELECT p.name FROM bookings b JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
            [ids[0]],
            |row| row.get(0),
        )
        .unwrap();
    assert!(name.starts_with("PayPal"), "{name}");
    assert_eq!(payees(conn, testing::t0()).unwrap(), 0, "once");
}
