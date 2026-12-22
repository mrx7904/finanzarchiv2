use jiff::civil::date;

use super::*;
use crate::testing::{self, ready_at as ready};

/// The parties of the generated archive: employer, landlord, subscription and shop.
struct Parties {
    employer: i64,
    landlord: i64,
    music: i64,
    shop: i64,
}

/// A generated archive: one account with a statement over 2026 to the end of October, a salary and a rent each month,
/// a subscription and small purchases.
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

fn ahead_on(conn: &Connection, today: Date) -> Ahead {
    ahead(conn, today).unwrap().expect("a current account")
}

fn day_of(shown: &Ahead, day: Date) -> ExpectedDay {
    shown
        .days
        .iter()
        .find(|one| one.day == day)
        .unwrap()
        .clone()
}

/// The median of the thirteen weeks up to 31 October, counted by hand from the purchases on the 6th, 13th and 19th:
/// five weeks without one, three with 31,02 €, two with 32,21 €, two with 33,23 € and one with two of them.
const USUAL_WEEK: i64 = 3_102;

#[test]
fn what_is_available_is_the_balance_less_the_payments_and_the_everyday_spending_until_the_salary() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    let today = date(2026, 10, 31);
    let shown = ahead_on(conn, today);
    // 5.000,00 and ten months of 2.594,40 less the rent, the subscription and the three purchases of each month.
    let booked = 500_000 + 10 * (259_440 - 78_000 - 1_199 - 3_102 - 3_221 - 3_323);
    assert_eq!((shown.balance, shown.known), (booked, today));
    assert_eq!(shown.salaries, [date(2026, 11, 28)]);
    assert_eq!(shown.days.first().unwrap().day, today);
    assert_eq!(shown.days.last().unwrap().day, date(2026, 11, 28));
    // 27 days to the 27 November, with the rent and the subscription.
    let out = 78_000 + 1_199 + USUAL_WEEK * 27 / 7;
    assert_eq!(shown.out, out);
    assert_eq!(shown.lowest.day, date(2026, 11, 27));
    assert_eq!(shown.lowest.balance, booked - out);
    assert_eq!(
        shown.days.last().unwrap().balance,
        booked - 78_000 - 1_199 - USUAL_WEEK * 28 / 7 + 259_440
    );
    let expected: Vec<Option<i64>> = shown
        .days
        .iter()
        .flat_map(|day| &day.payments)
        .map(|payment| payment.party)
        .collect();
    assert_eq!(
        expected,
        [
            Some(parties.landlord),
            Some(parties.music),
            Some(parties.employer)
        ]
    );
    assert!(!expected.contains(&Some(parties.shop)));
    assert!(shown.due.is_empty());
}

/// An account kept by hand with what lies on it, of another kind than the owner's current account.
fn beside(conn: &Connection, name: &str, kind: &str, cents: i64) -> i64 {
    let account = crate::hand::create_account(
        conn,
        &crate::hand::account(
            name,
            crate::hand::HandKind::Cash,
            crate::money::Cents::new(cents),
            date(2025, 12, 31),
        ),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "UPDATE accounts SET kind = ?2 WHERE id = ?1",
        params![account, kind],
    )
    .unwrap();
    account
}

#[test]
fn only_current_accounts_and_cash_are_available() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let today = date(2026, 10, 31);
    let alone = ahead_on(conn, today);
    for (name, kind) in [
        ("Tagesgeld", "savings"),
        ("Fonds", "depot"),
        ("Anteile", "shares"),
        ("Karte", "card"),
        ("Anderes", "other"),
    ] {
        beside(conn, name, kind, 1_000_000);
    }
    assert_eq!(ahead_on(conn, today), alone);
    beside(conn, "Geldbörse", "cash", 4_000);
    let with_cash = ahead_on(conn, today);
    assert_eq!(with_cash.balance, alone.balance + 4_000);
    assert_eq!(with_cash.lowest.balance, alone.lowest.balance + 4_000);
}

#[test]
fn without_a_current_account_or_cash_nothing_is_available() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    beside(conn, "Tagesgeld", "savings", 1_000_000);
    assert_eq!(ahead(conn, date(2026, 10, 31)).unwrap(), None);
}

/// A move of the current account on a day to `to`, as the statement printed it.
fn moved(conn: &Connection, day: Date, cents: i64, to: i64) {
    let (account, statement): (i64, i64) = conn
        .query_row("SELECT account_id, id FROM statements", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose) VALUES (?1, ?2, 800, ?3, ?4, 'Umbuchung', '')",
        params![account, statement, day.to_string(), -cents],
    )
    .unwrap();
    crate::hand::move_to(conn, conn.last_insert_rowid(), to, testing::t0()).unwrap();
}

#[test]
fn a_regular_move_to_the_savings_goes_out_and_one_into_the_cash_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let savings = beside(conn, "Tagesgeld", "savings", 0);
    let cash = beside(conn, "Geldbörse", "cash", 0);
    for month in 6..=10 {
        moved(conn, date(2026, month, 5), 20_000, savings);
        moved(conn, date(2026, month, 7), 5_000, cash);
    }
    let shown = ahead_on(conn, date(2026, 10, 31));
    let saving = &day_of(&shown, date(2026, 11, 5)).payments;
    assert_eq!(saving.len(), 1);
    assert_eq!(
        (
            saving[0].party,
            saving[0].name.as_str(),
            saving[0].cents,
            saving[0].incoming
        ),
        (None, "Tagesgeld", -20_000, false)
    );
    assert!(day_of(&shown, date(2026, 11, 7)).payments.is_empty());
    assert_eq!(
        shown.out,
        78_000 + 1_199 + 20_000 + USUAL_WEEK * 27 / 7,
        "a move counts as a payment and never as everyday spending"
    );
}

#[test]
fn money_moved_every_week_is_no_everyday_spending() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let today = date(2026, 10, 31);
    let before = ahead_on(conn, today);
    let savings = beside(conn, "Tagesgeld", "savings", 0);
    for week in 0..13 {
        moved(
            conn,
            plus_days(today, -7 * week),
            9_000 + week * 3_000,
            savings,
        );
    }
    assert_eq!(ahead_on(conn, today).out, before.out);
}

#[test]
fn nothing_expected_enters_the_archive() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let before = testing::every_row(conn);
    let shown = ahead_on(conn, date(2026, 10, 31));
    assert!(shown.days.iter().any(|day| !day.payments.is_empty()));
    assert_eq!(testing::every_row(conn), before);
}

#[test]
fn a_payment_due_after_the_last_statement_counts_and_is_named_as_due() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    // The statements end on 31 October, today is 5 December.
    let today = date(2026, 12, 5);
    let shown = ahead_on(conn, today);
    assert_eq!(shown.known, date(2026, 10, 31));
    assert_eq!(shown.salaries, [date(2026, 12, 28)]);
    let due: Vec<(Date, i64)> = shown
        .due
        .iter()
        .flat_map(|day| day.payments.iter().map(|one| (day.day, one.cents)))
        .collect();
    assert_eq!(
        due,
        [
            (date(2026, 11, 3), -78_000),
            (date(2026, 11, 21), -1_199),
            (date(2026, 11, 28), 259_440),
            (date(2026, 12, 3), -78_000),
        ]
    );
    assert_eq!(
        shown.days[0].balance,
        shown.balance - 2 * 78_000 - 1_199 + 259_440 - USUAL_WEEK * 35 / 7
    );
    // From 1 November to 27 December: two rents, two subscriptions and 57 days.
    assert_eq!(shown.out, 2 * 78_000 + 2 * 1_199 + USUAL_WEEK * 57 / 7);
}

#[test]
fn an_account_left_at_nothing_and_one_long_silent_spend_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    // 100 days after the last statement a week still counts, a day later it does not.
    let everyday_out = |today: Date| {
        let shown = ahead_on(conn, today);
        let end = shown.days[shown.days.len() - 2].day;
        let paid: i64 = shown
            .due
            .iter()
            .chain(&shown.days)
            .filter(|day| day.day <= end)
            .flat_map(|day| &day.payments)
            .filter(|one| !one.incoming)
            .map(|one| one.cents)
            .sum();
        shown.out + paid
    };
    let last = date(2026, 10, 31);
    // The runs end after two months without a payment only by a later statement, so they are here still.
    assert!(everyday_out(plus_days(last, 100)) > 0);
    assert_eq!(everyday_out(plus_days(last, 101)), 0);
    conn.execute(
        "UPDATE statements SET opening_cents = opening_cents - closing_cents, closing_cents = 0",
        [],
    )
    .unwrap();
    let account: i64 = conn
        .query_row("SELECT id FROM accounts", [], |row| row.get(0))
        .unwrap();
    crate::accounts::refresh_opening(conn, account).unwrap();
    assert_eq!(ahead_on(conn, last).balance, 0);
    assert_eq!(everyday_out(last), 0);
}

#[test]
fn a_salary_that_is_near_lets_the_way_go_on_to_the_one_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    // Ten days before the 28 November the way ends there, nine days before it goes on.
    let far = ahead_on(conn, date(2026, 11, 18));
    assert_eq!(far.salaries, [date(2026, 11, 28)]);
    let near = ahead_on(conn, date(2026, 11, 19));
    assert_eq!(near.salaries, [date(2026, 11, 28), date(2026, 12, 28)]);
    assert_eq!(near.days.last().unwrap().day, date(2026, 12, 28));
    // What is available stays until the next one.
    assert_eq!(near.lowest, far.lowest);
    assert_eq!(near.out, far.out);
}

#[test]
fn a_salary_that_may_come_early_is_not_available_early() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    // Paid between the 24th and the 30th, the salary has a window of days and no day.
    for (month, day) in [(6, 24), (8, 30)] {
        conn.execute(
            "UPDATE bookings SET day = ?1 WHERE day = ?2 AND amount_cents = 259440",
            params![
                date(2026, month, day).to_string(),
                date(2026, month, 28).to_string()
            ],
        )
        .unwrap();
    }
    let shown = ahead_on(conn, date(2026, 10, 31));
    let salary = shown.days.last().unwrap().payments[0].clone();
    assert!(salary.incoming && !salary.exact && salary.earliest < date(2026, 11, 28));
    assert!(shown.lowest.high < shown.balance, "{:?}", shown.lowest);
}

#[test]
fn without_a_salary_the_way_is_thirty_days() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    beside(conn, "Geldbörse", "cash", 4_000);
    let shown = ahead_on(conn, date(2026, 10, 31));
    assert_eq!((shown.salaries.len(), shown.days.len()), (0, 31));
    assert_eq!(shown.lowest.balance, 4_000);
}

#[test]
fn the_expected_balance_lies_in_a_span_that_widens() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    generated(conn);
    let shown = ahead_on(conn, date(2026, 10, 31));
    for day in &shown.days {
        assert!(day.low <= day.balance && day.balance <= day.high, "{day:?}");
    }
    let (first, last) = (&shown.days[0], shown.days.last().unwrap());
    assert!(last.high - last.low > first.high - first.low);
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
    let shown = ahead_on(conn, date(2026, 10, 31));
    let payment = |party: i64| {
        shown
            .days
            .iter()
            .find_map(|day| {
                day.payments
                    .iter()
                    .find(|one| one.party == Some(party))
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
    let (before, early) = (
        day_of(&shown, date(2026, 11, 6)),
        day_of(&shown, date(2026, 11, 7)),
    );
    assert!(early.low - before.low <= -9_100, "the worst comes early");
    assert!(
        early.balance - before.balance > -7_900,
        "not yet on the day it is most likely"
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
fn the_payslips_that_are_due_are_awaited_around_the_days_the_last_were_paid() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let parties = generated(conn);
    let today = date(2026, 10, 31);
    // Without a filed payslip the archive awaits none: it does not know the owner files them.
    assert!(ahead_on(conn, today).awaited.is_empty());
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
    let shown = ahead_on(conn, today);
    assert_eq!(
        names(&shown.awaited),
        ["Gehaltsabrechnung Oktober", "Gehaltsabrechnung November"]
    );
    assert_eq!(
        (shown.awaited[0].earliest, shown.awaited[0].latest),
        (date(2026, 10, 25), date(2026, 10, 31))
    );
    document(
        conn,
        3,
        "payslip",
        "c",
        "2026-10-31",
        &[("period", "2026-10")],
    );
    assert_eq!(
        names(&ahead_on(conn, today).awaited),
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
    let shown = ahead_on(conn, date(2026, 10, 31));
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
    beside(conn, "Geldbörse", "cash", 4_000);
    let shown = ahead_on(conn, date(2026, 10, 31));
    assert_eq!(
        names(&shown.awaited),
        ["Gehaltsabrechnung Oktober", "Gehaltsabrechnung November"]
    );
    assert_eq!(
        (shown.awaited[0].earliest, shown.awaited[0].latest),
        (date(2026, 10, 25), date(2026, 11, 10))
    );
    assert!(ahead_on(conn, date(2027, 3, 1)).awaited.is_empty());
}

#[test]
fn a_day_is_written_in_german_with_two_digits_for_day_and_month() {
    assert_eq!(german(date(2026, 3, 2)), "02.03.2026");
    assert_eq!(german(date(2026, 12, 31)), "31.12.2026");
}

#[test]
fn a_day_and_its_time_are_written_in_german_without_seconds() {
    assert_eq!(
        german_with_time(date(2026, 3, 2).at(9, 5, 59, 0)),
        "02.03.2026 09:05"
    );
}

#[test]
fn a_stored_day_is_written_in_german_and_a_text_that_is_no_day_stays_as_it_was() {
    assert_eq!(german_or_stored("2026-03-02"), "02.03.2026");
    assert_eq!(german_or_stored(""), "");
    assert_eq!(german_or_stored("2026-02-30"), "2026-02-30");
    assert_eq!(german_or_stored("bald"), "bald");
}

#[test]
fn a_stored_moment_has_the_owners_day_and_a_text_that_is_no_moment_has_none() {
    let moment = "2026-03-02T12:00:00Z";
    let owners = moment
        .parse::<jiff::Timestamp>()
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .date();
    assert_eq!(local_day(moment), Some(owners));
    assert_eq!(local_day("2026-03-02"), None);
    assert_eq!(local_day(""), None);
}
