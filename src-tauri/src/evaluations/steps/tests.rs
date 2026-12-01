use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// An account whose statement of the whole year opens at `opening` on `from`.
fn account_with_statement(
    conn: &Connection,
    from: Date,
    to: Date,
    opening: i64,
    bookings: &[(Date, i64, Option<i64>)],
) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [format!("{:064x}", 86)],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    let sum: i64 = bookings.iter().map(|(_, cents, _)| cents).sum();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'A', ?3, ?4, ?5, ?6, ?7, 'x')",
        params![document, account, from.to_string(), to.to_string(), opening, opening + sum, sum],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    for (position, (day, cents, category)) in bookings.iter().enumerate() {
        conn.execute(
            "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose, category_id) VALUES (?1, ?2, ?3, ?4, ?5, 'Buchung', '', ?6)",
            params![account, statement, i64::try_from(position).unwrap(), day.to_string(), cents, category],
        )
        .unwrap();
    }
    crate::accounts::refresh_opening(conn, account).unwrap();
    account
}

fn category(conn: &Connection, name: &str, direction: &str) -> i64 {
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, ?2, 99)",
        params![name, direction],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// A generated year: salary each month, spending in three categories, refunds, and a move to an account outside.
fn generated(conn: &Connection) -> Vec<(Date, i64, Option<i64>)> {
    let food = category(conn, "Testkategorie Essen", "out");
    let rent = category(conn, "Testkategorie Miete", "out");
    let fun = category(conn, "Testkategorie Freizeit", "out");
    let salary = category(conn, "Testkategorie Gehalt", "in");
    let mut bookings = Vec::new();
    let mut seed: u64 = 2026;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        i64::try_from(seed >> 40).unwrap()
    };
    for month in 1..=12 {
        bookings.push((date(2026, month, 1), -78_000, Some(rent)));
        bookings.push((date(2026, month, 28), 259_440, Some(salary)));
        for day in [3, 9, 14, 20, 26] {
            bookings.push((date(2026, month, day), -(next() % 9_000 + 100), Some(food)));
        }
        bookings.push((date(2026, month, 17), -(next() % 20_000 + 500), Some(fun)));
        bookings.push((date(2026, month, 18), next() % 2_000 + 1, Some(fun)));
        bookings.push((date(2026, month, 22), -(next() % 3_000 + 1), None));
    }
    bookings
}

#[test]
fn the_weeks_sum_to_the_months_and_the_grid_to_its_rows_and_columns() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let bookings = generated(conn);
    account_with_statement(
        conn,
        date(2025, 12, 31),
        date(2026, 12, 31),
        100_000,
        &bookings,
    );
    let steps = of_year(conn, 2026, date(2027, 1, 10)).unwrap();
    let year = super::super::year(conn, 2026).unwrap();

    let weeks: i64 = steps.weeks.iter().flat_map(|week| week.parts.iter()).sum();
    let months: i64 = steps.months.iter().flat_map(|month| month.iter()).sum();
    let spending = year.total(Side::Spending).cents;
    assert_eq!(weeks, spending);
    assert_eq!(months, spending);
    assert_eq!(
        steps.weeks.iter().map(|week| week.income).sum::<i64>(),
        year.total(Side::Income).cents
    );
    for (month, sum) in year.spending.iter().enumerate() {
        assert_eq!(
            steps.months[month].iter().sum::<i64>(),
            sum.cents,
            "Monat {}",
            month + 1
        );
        assert_eq!(
            steps.grid.iter().map(|row| row.months[month]).sum::<i64>(),
            sum.cents,
            "Spalte {}",
            month + 1
        );
    }
    for row in &steps.grid {
        let category = year
            .categories
            .iter()
            .find(|part| part.id == row.id && part.side == Side::Spending)
            .unwrap();
        assert_eq!(
            row.months.iter().sum::<i64>(),
            category.sum.cents,
            "{:?}",
            row.name
        );
    }
    // Each week lies in the year, Monday to Sunday, without a gap.
    assert_eq!(steps.weeks.first().unwrap().from, date(2026, 1, 1));
    assert_eq!(steps.weeks.last().unwrap().to, date(2026, 12, 31));
    for pair in steps.weeks.windows(2) {
        assert_eq!(pair[0].to.checked_add(1.day()).unwrap(), pair[1].from);
        assert_eq!(pair[1].from.weekday(), Weekday::Monday);
    }
}

#[test]
fn the_bridge_starts_at_the_balance_before_the_year_and_ends_at_its_last_day() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let mut bookings = generated(conn);
    // A move to an own account: no income, no spending, a step of its own.
    bookings.push((date(2026, 6, 15), -50_000, None));
    account_with_statement(
        conn,
        date(2025, 12, 31),
        date(2026, 12, 31),
        100_000,
        &bookings,
    );
    let moved: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE day = '2026-06-15' AND amount_cents = -50000",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let savings = crate::statements::account_of(
        conn,
        "GB82WEST12345698765432",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-06-15', 50000, 'Buchung', '')",
        [savings],
    )
    .unwrap();
    let other = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.test:1', '{}', 'x')",
        params![moved, other],
    )
    .unwrap();

    let bridge = of_year(conn, 2026, date(2027, 1, 10)).unwrap().bridge;
    let all: i64 = bookings.iter().map(|(_, cents, _)| cents).sum();
    assert_eq!(
        (bridge.start_day, bridge.start),
        (date(2025, 12, 31), 100_000)
    );
    assert_eq!(
        (bridge.end_day, bridge.end),
        (date(2026, 12, 31), 100_000 + all)
    );
    assert_eq!(
        bridge.moves, -50_000,
        "the half on the account without an opening counts in no balance"
    );
    let spent: i64 = bridge.spending.iter().map(|(_, _, cents)| cents).sum();
    assert_eq!(
        bridge.start + bridge.income - spent + bridge.moves + bridge.difference,
        bridge.end
    );
    assert_eq!(bridge.difference, 0);
}

#[test]
fn a_change_compares_the_same_period_of_the_year_before() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let out = category(conn, "Testkategorie Essen", "out");
    let rows = [
        (date(2025, 3, 10), -1_000, Some(out)),
        (date(2025, 10, 15), -2_000, Some(out)),
        // After the 15 October of the year before: outside the period a running year compares with.
        (date(2025, 11, 2), -40_000, Some(out)),
        (date(2026, 2, 1), -5_000, Some(out)),
        (date(2026, 10, 15), -7_000, Some(out)),
    ];
    account_with_statement(conn, date(2024, 12, 31), date(2026, 10, 31), 0, &rows);
    let steps = of_year(conn, 2026, date(2026, 10, 15)).unwrap();
    // The category compares with the same period too.
    assert_eq!(
        (
            steps.grid[0].months.iter().sum::<i64>(),
            steps.grid[0].before
        ),
        (12_000, 3_000)
    );
    let running = steps.figures;
    assert_eq!(
        (running.to, running.before_to),
        (date(2026, 10, 15), date(2025, 10, 15))
    );
    assert_eq!(
        running.spending,
        Figure {
            now: 12_000,
            before: 3_000
        }
    );
    let full = of_year(conn, 2025, date(2026, 10, 15)).unwrap().figures;
    assert_eq!(
        (full.to, full.before_to),
        (date(2025, 12, 31), date(2024, 12, 31))
    );
    assert_eq!(
        full.spending,
        Figure {
            now: 43_000,
            before: 0
        }
    );
    assert_eq!(full.balance.now, -43_000);
}

#[test]
fn the_days_of_a_period_end_at_its_last_day() {
    assert_eq!(period_end(2026, date(2026, 5, 3)), date(2026, 5, 3));
    assert_eq!(period_end(2025, date(2026, 5, 3)), date(2025, 12, 31));
    assert_eq!(period_end(2027, date(2026, 5, 3)), date(2027, 12, 31));
    assert_eq!(year_before(date(2028, 2, 29)), date(2027, 2, 28));
    assert_eq!(weeks_of(2026).len(), 53);
    assert_eq!(weeks_of(2026)[0], (date(2026, 1, 1), date(2026, 1, 4)));
}
