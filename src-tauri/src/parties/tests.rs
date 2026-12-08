use super::*;
use crate::archive::{self, Opened};
use crate::testing;

pub(super) fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// Bookings of one account with the given other sides and purposes.
pub(super) fn bookings(conn: &Connection, sides: &[(&str, &str)]) -> Vec<i64> {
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

pub(super) fn party(conn: &Connection, booking: i64) -> Option<i64> {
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
    choose_category(conn, ids[0], Choice::for_party(Some(food)), testing::t0()).unwrap();
    assert_eq!(
        category_of(conn, ids[1]).unwrap(),
        Some(food),
        "für alle von Muster Bäckerei"
    );
    choose_category(
        conn,
        ids[2],
        Choice::for_booking(Some(gifts)),
        testing::t0(),
    )
    .unwrap();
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
    // A card payment: the card, the store's number, the thanks and "station" name no party.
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
    // As an older archive holds them: each spelling its own party, folded letter by letter.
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
    // As an older archive holds it: the reference stood as the payee and was a party of its own.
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

fn party_named(conn: &Connection, id: i64) -> (String, Option<i64>) {
    conn.query_row(
        "SELECT name, category_id FROM parties WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}

#[test]
fn the_stores_of_a_chain_fold_to_the_chain_but_not_its_other_businesses() {
    for spelling in [
        "REWE Beispiel oHG",
        "REWE Erika Muster",
        "VISA REWE MARKT 01234",
        "rewe",
    ] {
        assert_eq!(fold(spelling), "rewe", "{spelling}");
    }
    assert_eq!(fold("LIDL SAGT DANKE"), "lidl");
    assert_eq!(fold("LIDL BEISPIELMALL BEISPIELORT"), "lidl");
    assert_eq!(fold("Lidl Connect"), "lidlconnect", "another business");
    assert_eq!(fold("ALDI TALK Beispiel"), "alditalkbeispiel");
    assert_eq!(
        fold("Rewerk Beispiel"),
        "rewerkbeispiel",
        "a word only starting alike"
    );
    assert_eq!(fold("01126 MCDONALDS"), "mcdonalds");
    assert_eq!(fold("MCDONALDS BEISPIELFLUGHAFEN"), "mcdonalds");
    // An entity an export left is its sign.
    assert_eq!(
        fold("Beispiel Kino GmbH +amp, Co.KG"),
        fold("Beispiel Kino GmbH + Co.KG")
    );
}

#[test]
fn a_chain_merged_at_start_takes_the_chains_name_unless_the_owner_named_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("Netto Marken-Discount Beispiel", "Karte"),
            ("SPOTIFY", "Abo"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    let (netto, spotify) = (party(conn, ids[0]).unwrap(), party(conn, ids[1]).unwrap());
    rename(conn, spotify);
    assert_eq!(near::name_chains(conn).unwrap(), 1);
    assert_eq!(party_named(conn, netto).0, "Netto");
    assert_eq!(
        party_named(conn, spotify).0,
        "Meine Musik",
        "the owner's name stays"
    );
}

fn rename(conn: &Connection, party: i64) {
    overview::rename(conn, party, "Meine Musik").unwrap();
}

#[test]
fn names_that_are_one_are_merged_with_their_category_and_the_shortest_name() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("Beispielversand", "1"),
            ("Beispielversand Deutschland GmbH", "2"),
            ("Beispielversand Deutschland GmbH", "3"),
            ("VISA BEISPIEL IMBISS", "4"),
            ("BEISPIEL IMBISS GIR 12345678", "5"),
            ("Erika Muster", "6"),
            ("Erika Maria Müster", "7"),
            ("Parken Beispielstadt", "8"),
            ("Parken Beispielstadt Mitte", "9"),
            ("BEISPIELSPIELEGR", "10"),
            ("Beispielspiele Group Limited", "11"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    let parties: Vec<i64> = ids.iter().map(|id| party(conn, *id).unwrap()).collect();
    conn.execute(
        "UPDATE parties SET category_id = 2, category_by = 'model' WHERE id = ?1",
        [parties[6]],
    )
    .unwrap();
    assert_eq!(near::merge_alike(conn, testing::t0()).unwrap(), 4);
    assert_eq!(
        party(conn, ids[0]),
        party(conn, ids[1]),
        "a longer form of one name"
    );
    assert_eq!(
        party_named(conn, party(conn, ids[1]).unwrap()).0,
        "Beispielversand"
    );
    assert_eq!(party(conn, ids[3]), party(conn, ids[4]), "one snack bar");
    assert_eq!(
        party_named(conn, party(conn, ids[4]).unwrap()).0,
        "BEISPIEL IMBISS"
    );
    assert_eq!(party(conn, ids[5]), party(conn, ids[6]), "one person");
    assert_eq!(
        party_named(conn, party(conn, ids[5]).unwrap()).1,
        Some(2),
        "with its category"
    );
    assert_ne!(
        party(conn, ids[7]),
        party(conn, ids[8]),
        "a word of a trade begins many names"
    );
    assert_eq!(
        party(conn, ids[9]),
        party(conn, ids[10]),
        "a name a card cut"
    );
    assert_eq!(near::merge_alike(conn, testing::t0()).unwrap(), 0, "once");
}

#[test]
fn names_alike_stay_apart_with_two_categories_or_a_merge_taken_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("Beispielbank", "Zinsen"),
            ("Beispielbank Beispielstadt", "Auszahlung"),
            ("Beispielhaus", "1"),
            ("Beispielhaus Nord", "2"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    let parties: Vec<i64> = ids.iter().map(|id| party(conn, *id).unwrap()).collect();
    for (party, category) in [(parties[0], 4), (parties[1], 26)] {
        conn.execute(
            "UPDATE parties SET category_id = ?2, category_by = 'model' WHERE id = ?1",
            params![party, category],
        )
        .unwrap();
    }
    let merged = merge(conn, parties[3], parties[2], testing::t0()).unwrap();
    assert!(undo(conn, merged, testing::t0()).unwrap());
    assert_eq!(near::merge_alike(conn, testing::t0()).unwrap(), 0);
    assert_ne!(party(conn, ids[0]), party(conn, ids[1]), "two categories");
    assert_ne!(
        party(conn, ids[2]),
        party(conn, ids[3]),
        "the owner took it back"
    );
}

#[test]
fn a_document_follows_its_sender_as_read_now() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let old = party_of(conn, "Herrn", None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES ('0000000000000000000000000000000000000000000000000000000000000000', 'pdf', 'invoice', 'd.pdf', 1, 'dialog', 'x', 'filed', ?1)",
        [old],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'sender', 'Beispielwerk GmbH', 'Beispielwerk GmbH', 'code:9', 'x')",
        [document],
    )
    .unwrap();
    assert_eq!(follow_senders(conn, testing::t0()).unwrap(), 1);
    let now: i64 = conn
        .query_row(
            "SELECT party_id FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .unwrap();
    assert_ne!(now, old);
    assert_eq!(party_named(conn, now).0, "Beispielwerk");
    assert_eq!(
        follow_senders(conn, testing::t0()).unwrap(),
        0,
        "it has its sender now"
    );
}

#[test]
fn a_party_is_named_by_a_spelling_in_use_unless_the_owner_named_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // The first spelling read named the party, a sender read better since names it now.
    let party = party_of(conn, "Beispiel AG  +49 40 0000000-000", None, testing::t0())
        .unwrap()
        .unwrap();
    let ids = bookings(conn, &[("Beispiel AG", "1"), ("Beispiel AG", "2")]);
    for id in &ids {
        conn.execute(
            "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
            params![id, party],
        )
        .unwrap();
    }
    party_of(conn, "Beispiel AG", None, testing::t0()).unwrap();
    conn.execute("UPDATE party_aliases SET party_id = ?1", [party])
        .unwrap();
    assert_eq!(near::name_by_use(conn).unwrap(), 1);
    assert_eq!(party_named(conn, party).0, "Beispiel");
    assert_eq!(near::name_by_use(conn).unwrap(), 0, "its name is in use");
    overview::rename(conn, party, "Meine Versicherung").unwrap();
    assert_eq!(
        near::name_by_use(conn).unwrap(),
        0,
        "the owner's name stays"
    );
}

#[test]
fn an_archive_of_before_gets_the_category_of_shopping_once_after_clothes() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let order = |conn: &Connection| -> Vec<String> {
        conn.prepare("SELECT name FROM categories ORDER BY position, id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let after_clothes = |names: &[String]| {
        let at = names.iter().position(|name| name == "Kleidung").unwrap();
        names.get(at + 1).cloned()
    };
    assert_eq!(after_clothes(&order(conn)).as_deref(), Some(SHOPPING));
    assert!(!add_shopping_once(conn).unwrap(), "a new archive has it");
    // An older archive: without it and without the mark.
    conn.execute("DELETE FROM categories WHERE name = ?1", [SHOPPING])
        .unwrap();
    conn.execute("DELETE FROM settings WHERE key = ?1", [SHOPPING_ADDED])
        .unwrap();
    let before = order(conn);
    assert!(add_shopping_once(conn).unwrap());
    let after = order(conn);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after_clothes(&after).as_deref(), Some(SHOPPING));
    assert_eq!(after.last().map(String::as_str), Some("Sonstige Ausgaben"));
    conn.execute("DELETE FROM categories WHERE name = ?1", [SHOPPING])
        .unwrap();
    assert!(!add_shopping_once(conn).unwrap(), "never again");
}

#[test]
fn keine_for_one_booking_holds_against_its_partys_category() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[("Muster Bäckerei", "Brot"), ("Muster Bäckerei", "Geschenk")],
    );
    assign(conn, testing::t0()).unwrap();
    let food: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE name = 'Lebensmittel'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    choose_category(conn, ids[0], Choice::for_party(Some(food)), testing::t0()).unwrap();
    choose_category(conn, ids[1], Choice::for_booking(None), testing::t0()).unwrap();
    assert_eq!(
        category_of(conn, ids[1]).unwrap(),
        None,
        "\"Keine\" holds against the category of the party"
    );
    assert_eq!(category_of(conn, ids[0]).unwrap(), Some(food));
    choose_category(conn, ids[1], Choice::for_party(Some(food)), testing::t0()).unwrap();
    assert_eq!(category_of(conn, ids[1]).unwrap(), Some(food));
}

#[test]
fn a_marked_spelling_counts_and_splits_its_own_bookings() {
    assert!(of_spelling("REWE Markt GmbH", "REWE Markt GmbH", "rewe#12"));
    assert!(
        !of_spelling("REWE City", "REWE Markt GmbH", "rewe#12"),
        "a marked spelling is matched by itself alone"
    );
    assert!(of_spelling("Rewe", "REWE", "rewe"));
}

#[test]
fn merges_keep_what_the_owner_decided() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[
            ("Autohaus Meyer Beispielstadt", "1"),
            ("Autohaus Schulz Beispielstadt", "2"),
            ("Beispielhof", "3"),
            ("Beispielhof Nord", "4"),
            ("Beispielhof Nord Süd", "5"),
            ("Beispielgarten", "6"),
            ("Beispielgarten Mitte", "7"),
        ],
    );
    assign(conn, testing::t0()).unwrap();
    let parties: Vec<i64> = ids.iter().map(|id| party(conn, *id).unwrap()).collect();
    // The owner took back the merge of "Beispielhof" and "Beispielhof Nord Süd"; "Beispielhof Nord" is alike both.
    let merged = merge(conn, parties[4], parties[2], testing::t0()).unwrap();
    assert!(undo(conn, merged, testing::t0()).unwrap());
    // The owner chose no category for "Beispielgarten"; the model gave the other one a category.
    conn.execute(
        "UPDATE parties SET category_id = NULL, category_by = 'owner' WHERE id = ?1",
        [parties[5]],
    )
    .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = 2, category_by = 'model' WHERE id = ?1",
        [parties[6]],
    )
    .unwrap();
    near::merge_alike(conn, testing::t0()).unwrap();
    assert_ne!(party(conn, ids[0]), party(conn, ids[1]), "two shops");
    assert_ne!(
        party(conn, ids[2]),
        party(conn, ids[4]),
        "a third alike both does not join what the owner kept apart"
    );
    assert_ne!(
        party(conn, ids[5]),
        party(conn, ids[6]),
        "the owner's none is a choice"
    );
    assert_eq!(
        crate::naming::without_legal_form("Beispiel GmbH + Co KG"),
        "Beispiel"
    );
}

#[test]
fn a_merge_carries_needs_no_document_and_ist_keine() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(
        conn,
        &[("Beispiel Verein", "1"), ("Beispielverein eV", "2")],
    );
    assign(conn, testing::t0()).unwrap();
    let (from, into) = (party(conn, ids[1]).unwrap(), party(conn, ids[0]).unwrap());
    conn.execute(
        "UPDATE parties SET needs_no_document = 1 WHERE id = ?1",
        [from],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO recurring_none (party_id, incoming, rhythm, since, decided_at) VALUES (?1, 0, 'monthly', '2026-01-01', 'x')",
        [from],
    )
    .unwrap();
    merge(conn, from, into, testing::t0()).unwrap();
    let (needs, none): (i64, i64) = conn
        .query_row(
            "SELECT (SELECT needs_no_document FROM parties WHERE id = ?1), (SELECT count(*) FROM recurring_none WHERE party_id = ?1)",
            [into],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (needs, none),
        (1, 1),
        "what the owner said of the party absorbed goes with it"
    );
}

#[test]
fn a_paypal_purpose_names_the_shop_after_ihr_einkauf_bei() {
    // The name after the words is the payee, the SEPA references behind it are none.
    assert_eq!(
        bought_at(
            "1043123456789/PP.1234.PP/. Beispiel Musik AB, Ihr Einkauf bei Beispiel Musik AB EREF: 1043 MREF: ABC"
        )
        .as_deref(),
        Some("Beispiel Musik AB")
    );
    assert_eq!(
        bought_at("PP.1234.PP . , Ihr Einkauf bei Beispiel Kino").as_deref(),
        Some("Beispiel Kino")
    );
    assert_eq!(
        bought_at("1031234567890/PP.1234.PP/. , Ihr Einkauf bei EREF: 103 1234567890 MREF: ABC"),
        None,
        "the words without a name"
    );
    assert_eq!(bought_at("Miete Januar"), None);
    // The bank wraps a purpose at a fixed width and splits a word: the words are found all the same.
    assert_eq!(
        bought_at(
            "1049123456789/PP.1234.PP/. Beispiel Fahrten BV, Ihr Einka uf bei Beispiel Fahr ten BV EREF: 1049 MREF: ABC"
        )
        .as_deref(),
        Some("Beispiel Fahr ten BV")
    );
}

#[test]
fn a_name_whose_owner_cannot_be_read_is_no_name_of_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(conn, &[("Beispiel Verein", "Beitrag")]);
    assign(conn, testing::t0()).unwrap();
    let party = party(conn, ids[0]).unwrap();
    let name: String = conn
        .query_row("SELECT name FROM parties WHERE id = ?1", [party], |row| {
            row.get(0)
        })
        .unwrap();
    conn.execute_batch("CREATE TEMP TABLE parties (id INTEGER)")
        .unwrap();

    assert!(near::named_by_app(conn, party, &name).is_err());
}

fn category_named(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn fuer_alle_von_a_booking_without_a_party_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let ids = bookings(conn, &[("Beispiel Laden", "Einkauf")]);
    let food = category_named(conn, "Lebensmittel");

    assert!(choose_category(conn, ids[0], Choice::for_party(Some(food)), testing::t0()).is_err());
    let (category, corrections): (Option<i64>, i64) = conn
        .query_row(
            "SELECT category_id, (SELECT count(*) FROM corrections) FROM bookings WHERE id = ?1",
            [ids[0]],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((category, corrections), (None, 0));
}

#[test]
fn a_name_that_is_the_key_of_a_category_and_the_name_of_another_is_taken() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let food = category_named(conn, "Lebensmittel");
    rename_category(conn, food, "Essen").unwrap();
    let other = add_category(conn, "Kost", "out").unwrap();
    // No change of the window gives a name that is the key of another category, so the test
    // writes it.
    conn.execute(
        "UPDATE categories SET name = 'lebensmittel' WHERE id = ?1",
        [other],
    )
    .unwrap();

    assert_eq!(
        rename_category(conn, food, "Lebensmittel"),
        Err(CategoryError::Taken("Lebensmittel".into()))
    );
}
