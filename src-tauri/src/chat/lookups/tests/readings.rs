//! A word that names a category and a party of the period.

use super::*;

#[test]
fn a_category_whose_words_also_name_a_party_of_the_period_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let archive = ready.connection();
    let account = crate::statements::account_of(archive, GIRO, None, testing::t0()).unwrap();
    let party =
        crate::parties::party_of(archive, "Beispiel Strom Kiosk", None, testing::t0()).unwrap();
    archive
        .execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, '2026-02-14', -1200, 'Buchung', 'Beispiel Strom Kiosk', 'Test', ?2)",
            params![account, party],
        )
        .unwrap();
    let category_of = |year: i32| {
        let asked = Step {
            query: Some("strom".into()),
            year: Some(year),
            ..step("kategorie")
        };
        lookup(&conn, &asked, today()).unwrap().lines
    };
    let of_2026 = category_of(2026);
    assert_eq!(
        of_2026.last().map(String::as_str),
        Some(
            "Auch Partner heißen so: Beispiel Strom Kiosk. Kann einer gemeint sein, schlage ihn mit partei nach und nenne beide."
        ),
        "{of_2026:?}"
    );
    assert!(
        category_of(2025)
            .iter()
            .all(|line| !line.starts_with("Auch Partner")),
        "a year without such a party names none"
    );
}
