use super::*;

const FOOD: &str = "Testkategorie Lebensmittel";
const CLOTHES: &str = "Testkategorie Kleidung";
const SAVINGS_IBAN: &str = "DE00123456780000004711";

/// A household of two accounts over the turn of a year: food and clothes on the giro account, one refund of clothes, a
/// large repair, a salary, and a move of 300,00 € to a savings account named "Testkonto Rücklage". Answers the
/// archive and a connection that cannot write.
fn household(dir: &std::path::Path) -> (crate::archive::Archive, Connection) {
    let ready = ready_at(dir);
    let conn = ready.connection();
    let food = category(conn, FOOD);
    let clothes = category(conn, CLOTHES);
    book(
        conn,
        &[
            ("2025-11-03", -4_210, "Beispiel Markt", Some(food)),
            ("2025-12-15", -8_990, "Testmode Nord", Some(clothes)),
            ("2026-01-08", 2_500, "Testmode Nord", Some(clothes)),
            ("2026-01-20", -64_000, "Beispiel Werkstatt", None),
            ("2026-01-28", 250_000, "Beispiel Arbeitgeber", None),
            ("2026-02-05", -3_120, "Beispiel Markt", Some(food)),
        ],
    );
    let giro = crate::statements::account_of(conn, GIRO, None, testing::t0()).unwrap();
    let savings = crate::statements::account_of(conn, SAVINGS_IBAN, None, testing::t0()).unwrap();
    conn.execute(
        "UPDATE accounts SET name = 'Testkonto Rücklage' WHERE id = ?1",
        [savings],
    )
    .unwrap();
    let out = booking(conn, giro, "2026-02-02", -30_000);
    let back_in = booking(conn, savings, "2026-02-02", 30_000);
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.test:1', '{}', 'x')",
        params![out, back_in],
    )
    .unwrap();
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, 'out', 99)",
        [name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// A booking without a party, as a half of a move is.
fn booking(conn: &Connection, account: i64, day: &str, cents: i64) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, ?3, 'Umbuchung', 'Eigenes Konto', 'Uebertrag')",
        params![account, day, cents],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn bookings(conn: &Connection, asked: Step) -> LookedUp {
    lookup(
        conn,
        &Step {
            tool: Some("buchungen".into()),
            ..asked
        },
        today(),
    )
    .unwrap()
}

/// The parties of the bookings found, newest first, read from their rows.
fn parties(found: &LookedUp) -> Vec<String> {
    found.rows.iter().map(|row| row.label.clone()).collect()
}

#[test]
fn bookings_without_words_over_an_amount_give_count_sides_first_and_last_day() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let found = bookings(
        &conn,
        Step {
            min_cents: Some(5_000),
            ..Step::default()
        },
    );
    assert_eq!(
        found.lines[0],
        "5 Buchungen in allen Jahren ab 50,00 €: Ausgaben 729,90 € in 2 Buchungen, Einnahmen 2.500,00 € in 1 Buchung, \
         2 Umbuchungen zwischen eigenen Konten nicht mitgezählt, erste am 15.12.2025, letzte am 02.02.2026"
    );
    assert!(!found.empty && !found.none);
    for cents in [5_000, 72_990, 250_000] {
        assert!(holds(&found, cents), "{cents} in {:?}", found.lines);
    }
}

#[test]
fn bookings_of_one_account_are_only_that_accounts() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let found = bookings(
        &conn,
        Step {
            account: Some("Rücklage".into()),
            ..Step::default()
        },
    );
    assert_eq!(found.count, 1, "{:?}", found.lines);
    assert_eq!(found.rows[0].account, "Testkonto Rücklage");
    let by_iban = bookings(
        &conn,
        Step {
            account: Some(SAVINGS_IBAN.into()),
            ..Step::default()
        },
    );
    assert_eq!(by_iban.bookings, found.bookings);
    let unknown = bookings(
        &conn,
        Step {
            account: Some("Depot".into()),
            ..Step::default()
        },
    );
    assert!(
        unknown.lines[0].starts_with("Kein passendes Konto. Konten: "),
        "{:?}",
        unknown.lines
    );
}

#[test]
fn bookings_of_a_category_count_a_refund_as_spending() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let found = bookings(
        &conn,
        Step {
            category: Some("testkategorie kleidung".into()),
            from: Some("2025-12".into()),
            to: Some("2026-01".into()),
            ..Step::default()
        },
    );
    assert_eq!(
        found.lines[0],
        "2 Buchungen Dezember 2025 bis Januar 2026 Kategorie Testkategorie Kleidung: Ausgaben 64,90 € in 2 Buchungen, \
         erste am 15.12.2025, letzte am 08.01.2026"
    );
    let income = bookings(
        &conn,
        Step {
            category: Some("testkategorie kleidung".into()),
            direction: Some(Side::Income),
            ..Step::default()
        },
    );
    assert!(income.none, "a refund is no income: {:?}", income.lines);
}

#[test]
fn bookings_of_one_direction_leave_moves_out() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let found = bookings(
        &conn,
        Step {
            direction: Some(Side::Spending),
            year: Some(2026),
            ..Step::default()
        },
    );
    assert_eq!(
        parties(&found),
        ["Beispiel Markt", "Beispiel Werkstatt", "Testmode Nord"]
    );
    assert!(
        found.lines[0]
            .starts_with("3 Buchungen 2026 nur Ausgaben: Ausgaben 646,20 € in 3 Buchungen,"),
        "{}",
        found.lines[0]
    );
}

#[test]
fn moves_among_the_bookings_found_are_counted_apart() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let found = bookings(
        &conn,
        Step {
            month: Some(2),
            year: Some(2026),
            ..Step::default()
        },
    );
    assert_eq!(found.count, 3);
    assert!(
        found.lines[0].starts_with(
            "3 Buchungen Februar 2026: Ausgaben 31,20 € in 1 Buchung, 2 Umbuchungen zwischen eigenen Konten nicht mitgezählt,"
        ),
        "{}",
        found.lines[0]
    );
    assert!(
        found.lines.iter().any(|line| line.ends_with("(Umbuchung)")),
        "{:?}",
        found.lines
    );
}

#[test]
fn no_booking_over_an_amount_is_a_fact_and_not_nothing_found() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let over = bookings(
        &conn,
        Step {
            min_cents: Some(1_000_000),
            year: Some(2026),
            month: Some(1),
            ..Step::default()
        },
    );
    assert_eq!(over.lines, ["Keine Buchung Januar 2026 ab 10.000,00 €."]);
    assert!(over.empty && over.none);
    assert!(holds(&over, 1_000_000), "the bound may be named");
    let by_words = bookings(
        &conn,
        Step {
            query: Some("Segelboot".into()),
            ..Step::default()
        },
    );
    assert!(by_words.empty && !by_words.none, "{:?}", by_words.lines);
}

#[test]
fn the_aufstellung_of_bookings_without_words_opens_the_same_bookings() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = household(dir.path());
    let found = bookings(
        &conn,
        Step {
            direction: Some(Side::Spending),
            min_cents: Some(2_000),
            from: Some("2025-12".into()),
            to: Some("2026-02".into()),
            ..Step::default()
        },
    );
    let asked = found.over_bookings.first().unwrap();
    assert!(asked.query.is_empty());
    let made = crate::commands::breakdown::of(&conn, asked)
        .unwrap()
        .unwrap();
    assert_eq!(
        made.title,
        "Ausgaben ab 20,00 € Dezember 2025 bis Februar 2026"
    );
    let mut opened: Vec<i64> = made
        .months
        .iter()
        .flat_map(|month| month.bookings.iter().map(|id| i64::from(*id)))
        .collect();
    opened.sort_unstable();
    let mut listed = found.bookings.clone();
    listed.sort_unstable();
    assert_eq!(opened, listed);
    assert_eq!(made.sum_text, "736,10 €", "a refund lowers the spending");
}
