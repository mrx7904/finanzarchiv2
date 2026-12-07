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

fn account(conn: &Connection) -> i64 {
    crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap()
}

fn booking(
    conn: &Connection,
    account: i64,
    day: &str,
    cents: i64,
    other: &str,
    purpose: &str,
) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, ?3, 'Lastschrift', ?4, ?5)",
        params![account, day, cents, other, purpose],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn every_party_and_booking_is_found_by_name_spelling_amount_and_umlauts() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn);
    // The oldest booking carries a party no other booking has.
    let oldest = booking(
        conn,
        giro,
        "2019-01-02",
        -4590,
        "MÜLLER & SÖHNE Großhandel",
        "Rechnung 17",
    );
    for day in 1..=28 {
        booking(
            conn,
            giro,
            &format!("2026-02-{day:02}"),
            -320,
            "Beispiel Bäckerei",
            "Brötchen",
        );
    }
    booking(
        conn,
        giro,
        "2026-03-01",
        -3412,
        "Beispiel Markt",
        "Lebensmittel Filiale 12",
    );
    crate::parties::assign(conn, testing::t0()).unwrap();
    fill(conn).unwrap();

    let found = search(conn, "muller").unwrap();
    assert_eq!(
        found.parties.len(),
        1,
        "a party only the oldest booking carries"
    );
    assert_eq!(
        found.bookings.iter().map(|hit| hit.id).collect::<Vec<_>>(),
        [oldest]
    );
    assert_eq!(
        search(conn, "grosshandel").unwrap().bookings.len(),
        1,
        "ß as ss"
    );
    assert_eq!(search(conn, "Söhne").unwrap().bookings.len(), 1);
    assert_eq!(search(conn, "SOHNE").unwrap().parties.len(), 1);

    let by_amount = search(conn, "34,12").unwrap();
    assert_eq!(by_amount.bookings.len(), 1);
    assert!(
        by_amount.bookings[0]
            .detail
            .as_deref()
            .unwrap()
            .ends_with("-34,12 €")
    );
    assert_eq!(search(conn, "45,90 €").unwrap().bookings[0].id, oldest);

    let many = search(conn, "brötchen").unwrap();
    assert_eq!(many.bookings.len(), MAX_PER_GROUP, "at most 20 per group");
    assert!(
        many.bookings[0]
            .detail
            .as_deref()
            .unwrap()
            .starts_with("28.02.2026"),
        "the newest first"
    );
    assert_eq!(
        search(conn, "baeckerei").unwrap().bookings.len(),
        0,
        "no guessing of ae for ä"
    );
    assert_eq!(
        search(conn, "backerei").unwrap().parties[0]
            .detail
            .as_deref(),
        Some("28 Buchungen")
    );

    assert_eq!(search(conn, "girokonto").unwrap().accounts.len(), 0);
    assert_eq!(
        search(conn, "DE89 3704").unwrap().accounts.len(),
        1,
        "an account by its IBAN"
    );
    assert_eq!(search(conn, "  ").unwrap(), Found::default());
    assert_eq!(fill(conn).unwrap(), 0, "nothing left to fold");
    assert_eq!(
        search(conn, "100%_").unwrap().bookings.len(),
        0,
        "the signs of LIKE are plain text"
    );
}

/// Run on demand (`cargo test --release --lib -- --ignored measure_quick_search --nocapture`): 50,000 generated
/// bookings, the slowest of a few searches.
#[test]
#[ignore = "a measurement, run on demand"]
fn measure_quick_search() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn);
    let tx = conn.unchecked_transaction().unwrap();
    for at in 0..50_000_i64 {
        let day = jiff::civil::date(2020, 1, 1)
            .checked_add(jiff::Span::new().days(at % 2_400))
            .unwrap();
        booking(
            &tx,
            giro,
            &day.to_string(),
            -(at % 9_000) - 1,
            &format!("Beispielhändler {}", at % 700),
            &format!("Einkauf {at} Filiale {}", at % 40),
        );
    }
    tx.commit().unwrap();
    crate::parties::assign(conn, testing::t0()).unwrap();
    fill(conn).unwrap();
    let mut slowest = std::time::Duration::ZERO;
    for text in [
        "händler 12",
        "filiale",
        "34,12",
        "xyz-nichts",
        "einkauf 4999",
    ] {
        for _ in 0..3 {
            let started = std::time::Instant::now();
            search(conn, text).unwrap();
            slowest = slowest.max(started.elapsed());
            println!("{text}: {:?}", started.elapsed());
        }
    }
    println!("50,000 bookings: the slowest search {slowest:?}");
}

#[test]
fn a_party_whose_name_begins_with_a_capital_accent_is_found_by_its_letters() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    crate::parties::party_of(conn, "ÈVE ÓPTICA", None, testing::t0())
        .unwrap()
        .unwrap();
    assert_eq!(search(conn, "eve optica").unwrap().parties.len(), 1);
}
