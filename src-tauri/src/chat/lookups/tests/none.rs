use super::*;

const HELD: &str = "Das Archiv hält Buchungen vom 05.03.2025 bis 28.03.2026.";

fn of(conn: &Connection, step: Step) -> LookedUp {
    lookup(conn, &step, today()).unwrap()
}

fn in_and_out(year: i32, month: i8) -> Step {
    Step {
        year: Some(year),
        month: Some(month),
        ..step("einnahmen_ausgaben")
    }
}

#[test]
fn a_month_between_two_booked_months_without_a_booking_is_a_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let july = of(&conn, in_and_out(2025, 7));
    assert_eq!(july.lines, ["Juli 2025: keine Buchung"]);
    assert!(july.none);
}

#[test]
fn a_month_after_the_last_booking_is_no_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let april = of(&conn, in_and_out(2026, 4));
    assert_eq!(april.lines, [HELD]);
    assert!(april.empty && !april.none);
}

#[test]
fn a_year_before_the_first_booking_is_no_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let before = of(&conn, in_and_out(2020, 7));
    assert!(before.empty && !before.none);
}

#[test]
fn a_search_without_words_in_a_year_before_the_archive_is_no_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = of(
        &conn,
        Step {
            year: Some(2019),
            min_cents: Some(50_000),
            ..step("buchungen")
        },
    );
    assert_eq!(found.lines, [HELD]);
    assert!(found.empty && !found.none);
}

#[test]
fn a_year_reaching_beyond_the_last_booking_says_where_the_archive_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = of(
        &conn,
        Step {
            year: Some(2026),
            min_cents: Some(1_000_000),
            ..step("buchungen")
        },
    );
    assert_eq!(found.lines, ["Keine Buchung 2026 ab 10.000,00 €.", HELD]);
    assert!(found.none);
}

#[test]
fn no_move_in_a_year_of_the_archive_is_a_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = of(
        &conn,
        Step {
            year: Some(2025),
            ..step("umbuchungen")
        },
    );
    assert_eq!(found.lines, ["2025: keine Umbuchung", HELD]);
    assert!(found.none);
}

#[test]
fn no_move_in_a_year_before_the_archive_is_no_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = of(
        &conn,
        Step {
            year: Some(2015),
            ..step("umbuchungen")
        },
    );
    assert!(found.empty && !found.none);
}

#[test]
fn a_category_the_archive_knows_without_a_booking_in_the_month_is_a_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = of(
        &conn,
        Step {
            query: Some("Testkategorie Strom".into()),
            year: Some(2026),
            month: Some(3),
            ..step("kategorie")
        },
    );
    assert_eq!(
        found.lines,
        ["März 2026 Testkategorie Strom: keine Buchung"]
    );
    assert!(found.none);
}

#[test]
fn a_party_the_archive_knows_without_a_booking_in_the_month_is_a_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = of(
        &conn,
        Step {
            query: Some("Testhaus Energie".into()),
            year: Some(2026),
            month: Some(3),
            ..step("partei")
        },
    );
    assert_eq!(found.lines, ["März 2026 Testhaus Energie: keine Buchung"]);
    assert!(found.none);
}
