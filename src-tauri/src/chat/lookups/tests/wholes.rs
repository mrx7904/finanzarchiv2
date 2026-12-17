use super::*;

/// Six months of two subscriptions out and a rent coming in, booked on the account `GIRO`.
fn subscriptions(dir: &std::path::Path) -> (crate::archive::Archive, Connection) {
    let ready = ready_at(dir);
    let conn = ready.connection();
    let account = crate::statements::account_of(conn, GIRO, None, testing::t0()).unwrap();
    for (party, cents) in [
        ("Beispiel Musikdienst", -1_099),
        ("Testverein Sport", -2_500),
        ("Beispiel Untermieter", 5_000),
    ] {
        let party = crate::parties::party_of(conn, party, None, testing::t0()).unwrap();
        for month in 6..=11 {
            conn.execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', '', ?4)",
                params![account, format!("2026-{month:02}-03"), cents, party],
            )
            .unwrap();
        }
    }
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

#[test]
fn the_running_payments_are_summed_as_recurring_sums_sums_them() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = subscriptions(dir.path());
    let found = lookup(&conn, &step("regelmaessig"), today()).unwrap();
    let sums = crate::recurring::sums(&crate::recurring::found(&conn, today()).unwrap());
    assert_eq!((sums.month, sums.year), (3_599, 43_188));
    assert_eq!(
        found.lines[0],
        "Laufende Ausgaben: 2 Zahlungen, im Monat 35,99 €, im Jahr 431,88 €"
    );
    assert!(holds(&found, 3_599) && holds(&found, 43_188));
    assert!(found.counts.contains(&2));
}

#[test]
fn incoming_recurring_payments_are_marked_and_not_in_the_sum_of_spending() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = subscriptions(dir.path());
    let found = lookup(&conn, &step("regelmaessig"), today()).unwrap();
    assert_eq!(
        found.lines[1],
        "Laufende Eingänge: 1 Zahlung, im Monat 50,00 €, im Jahr 600,00 €"
    );
    let line_of = |name: &str| {
        found
            .lines
            .iter()
            .find(|line| line.starts_with(name))
            .unwrap()
            .clone()
    };
    assert!(line_of("Beispiel Untermieter").contains("(Eingang)"));
    assert!(line_of("Beispiel Musikdienst").contains("(Ausgang)"));
    assert!(
        !found.lines.iter().any(|line| line.contains("-10,99 €")),
        "the side is said in words: {:?}",
        found.lines
    );
}

/// A document of a kind, filed.
fn document(conn: &Connection, number: u8, kind: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', ?2, 'r.pdf', 1, 'dialog', 'x', 'filed')",
        params![format!("{number:064x}"), kind],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// A statement of the account `GIRO` from 01.01.2026, so an invoice after it is expected to be paid from it.
fn statement_since_january(conn: &Connection) {
    let account = crate::statements::account_of(conn, GIRO, None, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'test', '2026-01-01', '2026-01-31', 0, 0, 0, 'x')",
        params![document(conn, 99, "statement"), account],
    )
    .unwrap();
}

/// An invoice of the day with its due day and its gross in cents.
fn invoice(conn: &Connection, number: u8, dates: (&str, &str), gross: i64) {
    let id = document(conn, number, "invoice");
    let (date, due) = dates;
    for (field, value) in [
        ("invoice_date", date.to_owned()),
        ("due_date", due.to_owned()),
        ("gross", gross.to_string()),
    ] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:3', 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
}

#[test]
fn open_invoices_are_told_with_their_count_and_sum() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready_at(dir.path());
    statement_since_january(ready.connection());
    invoice(ready.connection(), 1, ("2026-11-20", "2026-12-04"), 11_900);
    invoice(ready.connection(), 2, ("2026-10-01", "2026-10-15"), 4_999);
    invoice(ready.connection(), 3, ("2026-11-10", "2026-11-30"), 2_500);
    let found = lookup(ready.connection(), &step("offene_rechnungen"), today()).unwrap();
    assert_eq!(
        found.lines[0],
        "3 offene Rechnungen, zusammen 193,99 €, davon 1 überfällig mit 49,99 €"
    );
    assert_eq!(found.lines.len(), 4);
    assert!(holds(&found, 19_399) && found.counts.contains(&3));
}

#[test]
fn the_largest_income_is_found() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            what: Some("buchungen".into()),
            year: Some(2026),
            count: Some(2),
            direction: Some(Side::Income),
            ..step("groesste")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.lines[0], "Die größten Einnahmen 2026 nach Buchungen:");
    assert_eq!(
        found.lines[1],
        "1. 2026-03-28 Beispiel Arbeitgeber: 3.100,00 €"
    );
    assert_eq!(found.lines[3], "… und 1 weitere");
    let parties = lookup(
        &conn,
        &Step {
            what: Some("parteien".into()),
            year: Some(2026),
            direction: Some(Side::Income),
            ..step("groesste")
        },
        today(),
    )
    .unwrap();
    assert_eq!(
        parties.lines[1],
        "1. Beispiel Arbeitgeber: 9.100,00 €, 100,0 %"
    );
}

/// Two accounts kept by hand: a cash box opened with 1.000,00 € on 01.01.2026 that pays 200,00 € on 10.02. and gets
/// 50,00 € on 15.03., and a box opened with 500,00 € on 01.02.2026.
fn two_boxes(dir: &std::path::Path) -> (crate::archive::Archive, Connection) {
    let ready = ready_at(dir);
    let conn = ready.connection();
    let open = |name: &str, cents: i64, day: jiff::civil::Date| {
        crate::hand::create_account(
            conn,
            &crate::hand::account(name, crate::hand::HandKind::Cash, Cents::new(cents), day),
            testing::t0(),
        )
        .unwrap()
    };
    let cash = open("Testkasse", 100_000, jiff::civil::date(2026, 1, 1));
    open("Testdose", 50_000, jiff::civil::date(2026, 2, 1));
    for (day, cents) in [("2026-02-10", -20_000), ("2026-03-15", 5_000)] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, ?2, ?3, 'Bar', 'Test')",
            params![cash, day, cents],
        )
        .unwrap();
    }
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

fn balance(conn: &Connection, year: i32, month: Option<i8>, day: Option<i8>) -> LookedUp {
    let asked = Step {
        year: Some(year),
        month,
        day,
        ..step("kontostand")
    };
    lookup(conn, &asked, today()).unwrap()
}

#[test]
fn the_balance_at_a_day_is_the_total_on_that_day() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_boxes(dir.path());
    let found = balance(&conn, 2026, Some(2), Some(20));
    let total = crate::balances::all(&conn).unwrap().total;
    let on_the_day = crate::balances::total_on(&total, jiff::civil::date(2026, 2, 20)).unwrap();
    assert_eq!(on_the_day, Cents::new(130_000));
    assert_eq!(
        found.lines,
        [
            "Testdose am 20.02.2026: 500,00 €",
            "Testkasse am 20.02.2026: 800,00 €",
            "Alle Konten am 20.02.2026: 1.300,00 €",
        ]
    );
}

#[test]
fn a_month_alone_is_its_last_day() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_boxes(dir.path());
    let january = balance(&conn, 2026, Some(1), None);
    assert_eq!(
        january.lines,
        [
            "Testkasse am 31.01.2026: 1.000,00 €",
            "Alle Konten am 31.01.2026: 1.000,00 €"
        ]
    );
}

#[test]
fn a_day_without_a_month_is_of_the_running_month_in_the_year_named() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_boxes(dir.path());
    let asked = Step {
        year: Some(2026),
        day: Some(20),
        ..step("kontostand")
    };
    let found = lookup(&conn, &asked, jiff::civil::date(2027, 2, 14)).unwrap();
    assert_eq!(
        found.lines.last().unwrap(),
        "Alle Konten am 20.02.2026: 1.300,00 €"
    );
}

#[test]
fn a_day_after_the_last_known_is_the_last_known() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_boxes(dir.path());
    let october = balance(&conn, 2026, Some(10), None);
    assert_eq!(
        october.lines.last().unwrap(),
        "Nach dem 15.03.2026 ist kein Kontostand bekannt, genannt ist der letzte bekannte."
    );
    assert!(
        october
            .lines
            .contains(&"Alle Konten am 15.03.2026: 1.350,00 €".to_owned())
    );
}

#[test]
fn before_the_first_opening_no_balance_is_a_fact() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_boxes(dir.path());
    let found = balance(&conn, 2025, None, None);
    assert_eq!(
        found.lines,
        ["31.12.2025: vor der ersten Eröffnung kein Kontostand"]
    );
    assert!(found.none);
}
