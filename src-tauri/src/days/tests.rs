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
fn the_balance_expected_on_the_next_salary_is_todays_plus_the_recurring_payments_less_the_everyday_spending()
 {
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
    // The purchases are no payment of their own: they count as the usual week they make (#172).
    let week = shown.everyday.expect("ten months of purchases").usual;
    assert!(week > 0);
    let passed = i64::from((salary - today).get_days());
    assert_eq!(
        on_salary.balance,
        shown.balance.unwrap() + between - week * passed / 7
    );
    // Only the recurring runs are expected by name: rent, subscription and salary, never the purchases.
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
    // And the everyday spending of the 57 days between (#172).
    let week = shown.everyday.unwrap().usual;
    assert_eq!(until.out, 2 * 78_000 + 2 * 1_199 + week * 57 / 7);
    let balance = shown.balance.unwrap();
    assert!(
        until.lowest < balance,
        "the payments due since the last statement count"
    );
}

/// A document as the intake leaves it, with the values a reader found.
fn document(
    conn: &Connection,
    number: u8,
    kind: &str,
    name: &str,
    came: &str,
    values: &[(&str, &str)],
) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state) VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', ?4, 'filed')",
        params![format!("{number:064x}"), kind, name, format!("{came}T09:00:00Z")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

/// The booking of a party on a day paid a payslip.
fn link(conn: &Connection, payslip: i64, party: i64, paid: &str) {
    let booking: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE party_id = ?1 AND day = ?2",
            params![party, paid],
            |row| row.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 259440, 'test', '{}', 'x')",
        params![payslip, booking],
    )
    .unwrap();
}

fn names(awaited: &[Awaited]) -> Vec<&str> {
    awaited.iter().map(|one| one.name.as_str()).collect()
}

#[test]
fn the_expected_balance_lies_in_a_span_that_widens() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let shown = days(conn, date(2026, 10, 31), 14, 45).unwrap();
    let week = shown.everyday.unwrap();
    assert!(week.thrifty <= week.usual && week.usual <= week.dear);
    assert!(week.thrifty < week.dear, "the weeks differ");
    for day in &shown.expected {
        assert!(day.low <= day.balance && day.balance <= day.high, "{day:?}");
    }
    let (first, last) = (&shown.expected[0], shown.expected.last().unwrap());
    assert!(last.high - last.low > first.high - first.low);
}

#[test]
fn what_is_expected_starts_the_day_after_the_last_statement() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    // The statements end on 31 October, today is 5 December.
    let shown = days(conn, date(2026, 12, 5), 40, 10).unwrap();
    assert_eq!(shown.known, date(2026, 10, 31));
    assert_eq!(shown.booked.len(), 41);
    assert_eq!(shown.expected[0].day, date(2026, 11, 1));
    assert_eq!(shown.expected.last().unwrap().day, date(2026, 12, 15));
    // The rent of November is expected on a day that is past: no statement has shown it yet.
    let rent = shown
        .expected
        .iter()
        .find(|day| day.day == date(2026, 11, 3))
        .unwrap();
    assert_eq!(
        rent.payments
            .iter()
            .map(|one| one.party)
            .collect::<Vec<_>>(),
        [parties.landlord]
    );
    // The line begins with the days shown, and has reckoned what came before them.
    let narrow = days(conn, date(2026, 12, 5), 7, 10).unwrap();
    assert_eq!(narrow.expected[0].day, date(2026, 11, 28));
    let same = shown
        .expected
        .iter()
        .find(|day| day.day == date(2026, 11, 28))
        .unwrap();
    assert_eq!(&narrow.expected[0], same);
}

#[test]
fn a_subscription_is_expected_on_its_day_and_a_bill_that_wanders_in_its_window() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    let power = crate::parties::party_of(conn, "Stadtwerke Musterstadt", None, testing::t0())
        .unwrap()
        .unwrap();
    let account: i64 = conn
        .query_row("SELECT id FROM accounts", [], |row| row.get(0))
        .unwrap();
    for (month, day, cents) in [
        (5, 10, -8_500),
        (6, 8, -9_100),
        (7, 12, -8_500),
        (8, 9, -7_900),
        (9, 12, -8_800),
        (10, 10, -8_500),
    ] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 900, ?2, ?3, 'Lastschrift', '', ?4)",
            params![account, date(2026, month, day).to_string(), cents, power],
        )
        .unwrap();
    }
    let shown = days(conn, date(2026, 10, 31), 7, 30).unwrap();
    let payment = |party: i64| {
        shown
            .expected
            .iter()
            .find_map(|day| {
                day.payments
                    .iter()
                    .find(|one| one.party == party)
                    .map(|one| (day.day, one.clone()))
            })
            .unwrap()
    };
    let (day, music) = payment(parties.music);
    assert_eq!(day, date(2026, 11, 21));
    assert!(music.exact);
    assert_eq!((music.earliest, music.latest), (day, day));
    assert_eq!((music.least, music.most), (-1_199, -1_199));
    let (day, bill) = payment(power);
    assert_eq!(day, date(2026, 11, 10));
    assert!(!bill.exact);
    assert_eq!(
        (bill.earliest, bill.latest),
        (date(2026, 11, 7), date(2026, 11, 14))
    );
    assert_eq!((bill.least, bill.most), (-9_100, -7_900));
    // The span takes the bill at its earliest and largest, and at its latest and smallest.
    let on = |day: Date| {
        shown
            .expected
            .iter()
            .find(|one| one.day == day)
            .unwrap()
            .clone()
    };
    let (before, early) = (on(date(2026, 11, 6)), on(date(2026, 11, 7)));
    let week = shown.everyday.unwrap();
    assert_eq!(
        early.low - before.low,
        -9_100 - (week.dear * 7 / 7 - week.dear * 6 / 7)
    );
    assert_eq!(
        early.balance - before.balance,
        -(week.usual * 7 / 7 - week.usual * 6 / 7),
        "not yet on the day it is most likely"
    );
}

#[test]
fn a_document_of_the_past_does_not_stand_on_the_day_it_came() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let today = "2026-10-31";
    document(
        conn,
        1,
        "payslip",
        "Abrechnung von früher",
        today,
        &[("period", "2024-08")],
    );
    document(
        conn,
        2,
        "payslip",
        "Abrechnung September",
        today,
        &[("period", "2026-09")],
    );
    document(
        conn,
        3,
        "invoice",
        "Rechnung von früher",
        today,
        &[("invoice_date", "2025-03-02")],
    );
    document(
        conn,
        4,
        "invoice",
        "Rechnung der Woche",
        today,
        &[("invoice_date", "2026-10-27")],
    );
    document(conn, 5, "other", "Schreiben ohne Datum", today, &[]);
    document(
        conn,
        6,
        "statement",
        "Auszug von früher",
        today,
        &[("period_from", "2025-01-01"), ("period_to", "2025-01-31")],
    );
    let shown = days(conn, date(2026, 10, 31), 3, 3).unwrap();
    let came: Vec<&str> = shown
        .booked
        .last()
        .unwrap()
        .documents
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(
        came,
        [
            "Abrechnung September",
            "Rechnung der Woche",
            "Schreiben ohne Datum"
        ]
    );
}

#[test]
fn the_payslips_that_are_due_are_awaited_around_the_days_the_last_were_paid() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    let today = date(2026, 10, 31);
    // Without a filed payslip the archive awaits none: it does not know the owner files them.
    assert!(days(conn, today, 14, 45).unwrap().awaited.is_empty());
    for (number, period, paid) in [(1, "2026-08", "2026-08-28"), (2, "2026-09", "2026-09-28")] {
        let payslip = document(
            conn,
            number,
            "payslip",
            "a",
            "2026-10-01",
            &[("period", period)],
        );
        link(conn, payslip, parties.employer, paid);
    }
    // The payslips so far were paid on the 28th of their month: October's and November's are due, December's lies
    // past the days shown.
    let shown = days(conn, today, 14, 45).unwrap();
    assert_eq!(
        names(&shown.awaited),
        ["Gehaltsabrechnung Oktober", "Gehaltsabrechnung November"]
    );
    assert_eq!(
        (shown.awaited[0].earliest, shown.awaited[0].latest),
        (date(2026, 10, 25), date(2026, 10, 31))
    );
    // A payslip that is filed is awaited no longer.
    document(
        conn,
        3,
        "payslip",
        "c",
        "2026-10-31",
        &[("period", "2026-10")],
    );
    assert_eq!(
        names(&days(conn, today, 14, 45).unwrap().awaited),
        ["Gehaltsabrechnung November"]
    );
}

#[test]
fn a_salary_paid_the_month_after_awaits_its_payslip_there() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    // The payslips of August and September were paid by the salaries of September and October.
    for (number, period, paid) in [(1, "2026-08", "2026-09-28"), (2, "2026-09", "2026-10-28")] {
        let payslip = document(
            conn,
            number,
            "payslip",
            "a",
            "2026-10-01",
            &[("period", period)],
        );
        link(conn, payslip, parties.employer, paid);
    }
    let shown = days(conn, date(2026, 10, 31), 14, 45).unwrap();
    assert_eq!(names(&shown.awaited), ["Gehaltsabrechnung Oktober"]);
    assert_eq!(
        (shown.awaited[0].earliest, shown.awaited[0].latest),
        (date(2026, 11, 25), date(2026, 12, 1))
    );
}

#[test]
fn a_payslip_no_booking_paid_awaits_the_next_at_the_end_of_its_month() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    document(
        conn,
        1,
        "payslip",
        "a",
        "2026-10-01",
        &[("period", "2026-09")],
    );
    let shown = days(conn, date(2026, 10, 31), 14, 20).unwrap();
    assert_eq!(names(&shown.awaited), ["Gehaltsabrechnung Oktober"]);
    assert_eq!(
        (shown.awaited[0].earliest, shown.awaited[0].latest),
        (date(2026, 10, 25), date(2026, 11, 10))
    );
    // Payslips that stopped long ago await nothing.
    assert!(
        days(conn, date(2027, 3, 1), 14, 20)
            .unwrap()
            .awaited
            .is_empty()
    );
}
