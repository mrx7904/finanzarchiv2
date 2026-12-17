//! The lookups of what the archive keeps beside the money of a period.

use super::*;

#[test]
fn the_moves_between_own_accounts_are_listed_with_their_sum() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let writing = ready.connection();
    let giro = crate::statements::account_of(writing, GIRO, None, testing::t0()).unwrap();
    let savings =
        crate::statements::account_of(writing, "GB82WEST12345698765432", None, testing::t0())
            .unwrap();
    let mut halves = Vec::new();
    for (account, cents) in [(giro, -50_000), (savings, 50_000)] {
        writing
            .execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-04-01', ?2, 'Umbuchung', 'Sparkonto', 'Sparen')",
                params![account, cents],
            )
            .unwrap();
        halves.push(writing.last_insert_rowid());
    }
    writing
        .execute(
            "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'test', '{}', 'x')",
            params![halves[0], halves[1]],
        )
        .unwrap();
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            ..step("umbuchungen")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.lines[0], "2026: 1 Umbuchungen, zusammen -500,00 €");
    assert_eq!(found.sources, [Source::Booking(halves[0])]);
    let spent = evaluations::year(&conn, 2026)
        .unwrap()
        .total(Side::Spending)
        .cents;
    assert_eq!(spent, 57_500, "a move is no spending");
}

#[test]
fn a_depot_is_told_with_its_value_and_what_was_paid_in() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let depot = crate::hand::create_account(
        ready.connection(),
        &crate::hand::account(
            "Fondsdepot",
            crate::hand::HandKind::Depot,
            Cents::new(100_000),
            jiff::civil::date(2026, 1, 1),
        ),
        testing::t0(),
    )
    .unwrap();
    crate::depot::set_value(
        ready.connection(),
        depot,
        crate::depot::Valued {
            day: jiff::civil::date(2026, 6, 30),
            worth: Cents::new(112_345),
        },
        testing::t0(),
    )
    .unwrap();
    let found = lookup(&conn, &step("kontostand"), today()).unwrap();
    let line = found
        .lines
        .iter()
        .find(|line| line.starts_with("Depot"))
        .unwrap();
    let held = crate::depot::of(&conn, depot, today()).unwrap().unwrap();
    assert_eq!(
        line,
        &format!(
            "Depot Fondsdepot: eingezahlt {}, Wert 1.123,45 € am 30.06.2026, Gewinn 123,45 € seit 01.01.2026",
            held.paid_in
        )
    );
    assert!(holds(&found, 112_345));
}

#[test]
fn the_savings_hints_are_told_with_their_figures_and_bookings() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let writing = ready.connection();
    let account = crate::statements::account_of(writing, GIRO, None, testing::t0()).unwrap();
    writing
        .execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, category_id) VALUES (?1, 0, '2026-03-31', -895, 'Entgelt', 'Beispielbank', 'Kontoführung', (SELECT id FROM categories WHERE name = 'Bankgebühren'))",
            [account],
        )
        .unwrap();
    let fee = writing.last_insert_rowid();
    let found = lookup(&conn, &step("sparhinweise"), today()).unwrap();
    assert!(
        found.lines.iter().any(|line| line.contains("8,95 €")),
        "{:?}",
        found.lines
    );
    assert!(holds(&found, 895));
    assert!(found.sources.contains(&Source::Booking(fee)));
}
