use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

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
    let spent: i64 = bridge.spending.iter().map(|spent| spent.cents).sum();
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
    let year = |year| Period::year(year).unwrap();
    assert_eq!(year(2026).end(date(2026, 5, 3)), date(2026, 5, 3));
    assert_eq!(year(2025).end(date(2026, 5, 3)), date(2025, 12, 31));
    assert_eq!(year(2027).end(date(2026, 5, 3)), date(2027, 12, 31));
    // A year compares with the year before, a running one to the same day, the 29 February as the 28th.
    assert_eq!(year(2028).before(), year(2027));
    assert_eq!(year(2028).before_end(date(2028, 2, 29)), date(2027, 2, 28));
    assert_eq!(
        year(2028).before_end(date(2028, 12, 31)),
        date(2027, 12, 31)
    );
    assert_eq!(weeks_of(year(2026)).len(), 53);
    assert_eq!(
        weeks_of(year(2026))[0],
        Period {
            first: date(2026, 1, 1),
            last: date(2026, 1, 4)
        }
    );
}

#[test]
fn a_period_of_months_compares_with_as_many_months_just_before() {
    let span = Period::of_months("2025-11", "2026-02").unwrap();
    assert_eq!(
        (span.first, span.last),
        (date(2025, 11, 1), date(2026, 2, 28))
    );
    assert_eq!(span.months(), 4);
    assert_eq!(span.month_of(date(2026, 1, 31)), Some(2));
    assert_eq!(span.month_of(date(2026, 3, 1)), None);
    assert_eq!(span.whole_year(), None);
    assert_eq!(
        span.before(),
        Period::of_months("2025-07", "2025-10").unwrap()
    );
    // The last day of the period ends the period before at its last day, a running one the same day before.
    assert_eq!(span.before_end(date(2026, 2, 28)), date(2025, 10, 31));
    assert_eq!(span.before_end(date(2026, 1, 31)), date(2025, 9, 30));
    let one = Period::of_months("2026-03", "2026-03").unwrap();
    assert_eq!(
        one.before(),
        Period::of_months("2026-02", "2026-02").unwrap()
    );
    assert_eq!(Period::year(2026).unwrap().whole_year(), Some(2026));
    assert_eq!(Period::of_months("2026-03", "2026-02"), None);
    assert_eq!(Period::of_months("2026-13", "2026-12"), None);
    assert_eq!(Period::of_months("2026-1", "2026-12"), None);
}

#[test]
fn a_period_across_the_end_of_a_year_sums_its_months_weeks_and_bridge() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let out = category(conn, "Testkategorie Essen", "out");
    let salary = category(conn, "Testkategorie Gehalt", "in");
    let rows = [
        // The period before: August to October 2025.
        (date(2025, 8, 4), -4_000, Some(out)),
        (date(2025, 10, 31), -6_000, Some(out)),
        // The period: November 2025 to January 2026.
        (date(2025, 11, 3), -1_000, Some(out)),
        (date(2025, 12, 28), 250_000, Some(salary)),
        (date(2025, 12, 31), -2_000, None),
        (date(2026, 1, 1), -3_000, Some(out)),
        (date(2026, 1, 31), -500, Some(out)),
        // After it.
        (date(2026, 2, 1), -9_000, Some(out)),
    ];
    account_with_statement(conn, date(2025, 7, 31), date(2026, 2, 28), 10_000, &rows);
    let span = Period::of_months("2025-11", "2026-01").unwrap();
    let steps = of_period(conn, span, date(2026, 6, 1)).unwrap();
    let totals = super::super::period(conn, span).unwrap();

    assert_eq!(steps.months.len(), 3);
    assert_eq!(
        steps
            .months
            .iter()
            .map(|month| month.iter().sum::<i64>())
            .collect::<Vec<_>>(),
        vec![1_000, 2_000, 3_500]
    );
    assert_eq!(
        totals
            .spending
            .iter()
            .map(|month| month.cents)
            .collect::<Vec<_>>(),
        vec![1_000, 2_000, 3_500]
    );
    assert_eq!(steps.month_income, vec![0, 250_000, 0]);
    assert_eq!(steps.weeks.first().unwrap().from, date(2025, 11, 1));
    assert_eq!(steps.weeks.last().unwrap().to, date(2026, 1, 31));
    assert!(
        steps
            .weeks
            .iter()
            .any(|week| week.from <= date(2025, 12, 31) && week.to >= date(2026, 1, 1)),
        "a week from Monday to Sunday crosses the new year"
    );
    assert_eq!(
        steps
            .weeks
            .iter()
            .flat_map(|week| week.parts.iter())
            .sum::<i64>(),
        6_500
    );
    let bridge = &steps.bridge;
    assert_eq!(
        (bridge.start_day, bridge.start),
        (date(2025, 10, 31), 10_000 - 10_000)
    );
    assert_eq!(
        (bridge.end_day, bridge.end),
        (date(2026, 1, 31), 250_000 - 6_500)
    );
    assert_eq!(bridge.difference, 0);
    let figures = &steps.figures;
    assert_eq!(
        (figures.before_from, figures.before_to),
        (date(2025, 8, 1), date(2025, 10, 31))
    );
    assert_eq!(
        figures.spending,
        Figure {
            now: 6_500,
            before: 10_000
        }
    );
    assert_eq!(steps.grid[0].before, 10_000);
}

#[test]
fn a_period_of_one_month_is_that_month_against_the_month_before() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let out = category(conn, "Testkategorie Essen", "out");
    let rows = [
        (date(2026, 2, 27), -700, Some(out)),
        (date(2026, 3, 1), -1_000, Some(out)),
        (date(2026, 3, 10), -2_000, Some(out)),
        (date(2026, 3, 20), -9_000, Some(out)),
        (date(2026, 4, 1), -5_000, Some(out)),
    ];
    account_with_statement(conn, date(2026, 1, 31), date(2026, 4, 30), 50_000, &rows);
    let span = Period::of_months("2026-03", "2026-03").unwrap();

    // While March runs, to the 10th, against the 10 February.
    let running = of_period(conn, span, date(2026, 3, 10)).unwrap();
    assert_eq!(running.months, vec![vec![12_000]]);
    assert_eq!(
        (running.figures.to, running.figures.before_to),
        (date(2026, 3, 10), date(2026, 2, 10))
    );
    assert_eq!(
        running.figures.spending,
        Figure {
            now: 3_000,
            before: 0
        }
    );
    assert_eq!(running.figures.balance.now, 50_000 - 700 - 3_000);

    // Once it is over, all of March against all of February.
    let whole = of_period(conn, span, date(2026, 5, 1)).unwrap();
    assert_eq!(
        (whole.figures.to, whole.figures.before_to),
        (date(2026, 3, 31), date(2026, 2, 28))
    );
    assert_eq!(
        whole.figures.spending,
        Figure {
            now: 12_000,
            before: 700
        }
    );
    assert_eq!(whole.weeks.first().unwrap().from, date(2026, 3, 1));
    assert_eq!(whole.weeks.last().unwrap().to, date(2026, 3, 31));
    assert_eq!(whole.weeks.len(), 6);
    assert_eq!(
        (whole.bridge.start_day, whole.bridge.start),
        (date(2026, 2, 28), 50_000 - 700)
    );
}

#[test]
fn the_bridge_counts_only_what_the_balances_count() {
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
    // An own account without an opening, a card account read before its statements: its spending counts in the
    // evaluations, but in no balance, so the bridge leaves it out.
    let card = crate::statements::account_of(
        conn,
        "GB82WEST12345698765432",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-06-15', -100000, 'Buchung', 'Einkauf')",
        [card],
    )
    .unwrap();
    let bridge = of_year(conn, 2026, date(2027, 1, 10)).unwrap().bridge;
    assert_eq!(bridge.difference, 0, "no made-up difference to the bank");
    let spent: i64 = bridge.spending.iter().map(|spent| spent.cents).sum();
    assert_eq!(
        bridge.start + bridge.income - spent + bridge.moves,
        bridge.end
    );
}

/// Three monthly payments out to a party whose category is one of income, so each lowers the income and none is
/// spending.
fn repayments_to_an_employer(conn: &Connection) {
    let income = category(conn, "Testkategorie Gehalt", "in");
    let account = account_with_statement(conn, date(2025, 12, 31), date(2026, 4, 30), 0, &[]);
    let employer = crate::parties::party_of(conn, "Beispiel Arbeitgeber GmbH", None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = ?2 WHERE id = ?1",
        params![employer, income],
    )
    .unwrap();
    for (position, day) in [(1, "2026-01-15"), (2, "2026-02-15"), (3, "2026-03-15")] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, ?2, ?3, -5000, 'Buchung', 'Rueckzahlung', ?4)",
            params![account, position, day, employer],
        )
        .unwrap();
    }
}

#[test]
fn money_out_that_lowers_an_income_is_no_fixed_cost() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    repayments_to_an_employer(conn);
    let figures = of_year(conn, 2026, date(2026, 4, 30)).unwrap().figures;
    assert_eq!(figures.spending.now, 0);
    assert_eq!(figures.fixed.now, 0);
}

#[test]
fn money_out_that_lowers_an_income_is_no_spending_without_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    repayments_to_an_employer(conn);
    let figures = of_year(conn, 2026, date(2026, 4, 30)).unwrap().figures;
    assert_eq!(figures.spending.now, 0);
    assert_eq!(figures.without_document.now, 0);
}
