use jiff::civil::date;

use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// A generated archive: one account with a statement over 2026 to the end of October, a salary and a rent each month,
/// a subscription and small purchases.
/// The parties of the generated archive: employer, landlord, subscription and shop.
struct Parties {
    employer: i64,
    landlord: i64,
    music: i64,
    shop: i64,
}

fn generated(conn: &Connection) -> Parties {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let party = |name: &str| {
        crate::parties::party_of(conn, name, None, testing::t0())
            .unwrap()
            .unwrap()
    };
    let employer = party("Beispiel Software GmbH");
    let landlord = party("Wohnbau Musterstadt eG");
    let music = party("Beispiel Musik");
    let shop = party("Beispiel Markt");
    let mut bookings: Vec<(Date, i64, i64)> = Vec::new();
    for month in 1..=10 {
        bookings.push((date(2026, month, 28), 259_440, employer));
        bookings.push((date(2026, month, 3), -78_000, landlord));
        bookings.push((date(2026, month, 21), -1_199, music));
        for day in [6, 13, 19] {
            bookings.push((date(2026, month, day), -(3_000 + i64::from(day) * 17), shop));
        }
    }
    bookings.sort_by_key(|(day, _, _)| *day);
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [format!("{:064x}", 89)],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    let sum: i64 = bookings.iter().map(|(_, cents, _)| cents).sum();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'A', '2025-12-31', '2026-10-31', 500000, ?3, ?4, 'x')",
        params![document, account, 500_000 + sum, sum],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    for (position, (day, cents, party)) in bookings.iter().enumerate() {
        conn.execute(
            "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, ?2, ?3, ?4, ?5, 'Buchung', '', ?6)",
            params![account, statement, i64::try_from(position).unwrap(), day.to_string(), cents, party],
        )
        .unwrap();
    }
    crate::accounts::refresh_opening(conn, account).unwrap();
    Parties {
        employer,
        landlord,
        music,
        shop,
    }
}

#[test]
fn the_balance_expected_on_the_next_salary_is_todays_plus_the_recurring_payments_between() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    let today = date(2026, 10, 31);
    let shown = days(conn, today, 14, 45).unwrap();
    assert_eq!(shown.booked.len(), 15);
    assert_eq!(shown.expected.len(), 45);
    let salary = shown.next_salary.expect("a salary ahead");
    assert_eq!(salary, date(2026, 11, 28));
    let between: i64 = shown
        .expected
        .iter()
        .filter(|day| day.day <= salary)
        .flat_map(|day| &day.payments)
        .map(|payment| payment.cents)
        .sum();
    let on_salary = shown.expected.iter().find(|day| day.day == salary).unwrap();
    assert_eq!(on_salary.balance, shown.balance.unwrap() + between);
    // Only the recurring runs are expected: rent, subscription and salary, never the purchases.
    let expected: HashSet<i64> = shown
        .expected
        .iter()
        .flat_map(|day| &day.payments)
        .map(|payment| payment.party)
        .collect();
    assert_eq!(
        expected,
        HashSet::from([parties.employer, parties.landlord, parties.music])
    );
    assert!(!expected.contains(&parties.shop));
    // The balance of today is the one of the accounts, and of the past days the one of each day.
    let (_, series) = balances::all(conn).unwrap();
    assert_eq!(shown.balance, series.last().map(|(_, cents)| cents.value()));
}

#[test]
fn nothing_expected_enters_the_archive_or_an_evaluation() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let count = |conn: &Connection| -> i64 {
        conn.query_row("SELECT count(*) FROM bookings", [], |row| row.get(0))
            .unwrap()
    };
    let before = (count(conn), crate::evaluations::year(conn, 2026).unwrap());
    let shown = days(conn, date(2026, 10, 31), 31, 66).unwrap();
    assert!(shown.expected.iter().any(|day| !day.payments.is_empty()));
    assert_eq!(
        (count(conn), crate::evaluations::year(conn, 2026).unwrap()),
        before
    );
}

#[test]
fn a_day_back_names_income_and_recurring_payments_and_sums_its_spending() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let shown = days(conn, date(2026, 10, 31), 30, 0).unwrap();
    let rent = shown
        .booked
        .iter()
        .find(|day| day.day == date(2026, 10, 3))
        .unwrap();
    assert_eq!(
        rent.booked
            .iter()
            .map(|one| (one.cents, one.recurring))
            .collect::<Vec<_>>(),
        [(-78_000, true)]
    );
    let purchase = shown
        .booked
        .iter()
        .find(|day| day.day == date(2026, 10, 6))
        .unwrap();
    assert!(
        purchase.booked.is_empty(),
        "a purchase is no entry of its own"
    );
    assert_eq!(purchase.spending.iter().sum::<i64>(), 3_102);
    let all: i64 = shown.booked.iter().flat_map(|day| &day.spending).sum();
    assert_eq!(all, 78_000 + 1_199 + 3_102 + 3_221 + 3_323);
}

#[test]
fn the_figures_until_the_salary_reach_it_and_start_where_the_statements_end() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    // The statements end on 31 October; today is 5 December and the line of days reaches only two days ahead.
    let today = date(2026, 12, 5);
    let shown = days(conn, today, 7, 2).unwrap();
    assert_eq!(shown.next_salary, Some(date(2026, 12, 28)));
    let until = shown.until_salary.expect("a balance and a salary");
    // From 1 November to 27 December: the rents of November and December and the subscriptions of both months go
    // out; the salary of November comes in (#133). Before, only two days ahead of today counted.
    assert_eq!(until.out, 2 * 78_000 + 2 * 1_199);
    let balance = shown.balance.unwrap();
    assert!(
        until.lowest < balance,
        "the payments due since the last statement count"
    );
}
