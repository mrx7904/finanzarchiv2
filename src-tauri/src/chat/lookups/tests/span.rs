use jiff::civil::date;

use super::*;

/// The archive of two years with electricity and a market in November and December 2025 and a salary in November,
/// so four months run over the turn of the year.
fn over_the_turn(dir: &std::path::Path) -> (crate::archive::Archive, Connection) {
    let (ready, conn) = two_years(dir);
    let writing = ready.connection();
    let strom: i64 = writing
        .query_row(
            "SELECT id FROM categories WHERE name = ?1",
            [STROM],
            |row| row.get(0),
        )
        .unwrap();
    book(
        writing,
        &[
            ("2025-11-10", -6_000, "Testhaus Energie", Some(strom)),
            ("2025-12-10", -9_000, "Testhaus Energie", Some(strom)),
            ("2025-12-20", -3_000, "Beispiel Markt", None),
            ("2025-11-28", 290_000, "Beispiel Arbeitgeber", None),
        ],
    );
    (ready, conn)
}

fn month(year: i32, month: i8) -> crate::chat::lookups::span::Month {
    crate::chat::lookups::span::Month::new(year, month).unwrap()
}

fn november_to_february() -> Span {
    Span::months(month(2025, 11), month(2026, 2)).unwrap()
}

fn lines_of(conn: &Connection, step: &Step, today: jiff::civil::Date) -> String {
    lookup(conn, step, today).unwrap().lines.join("\n")
}

#[test]
fn a_range_over_the_turn_of_a_year_sums_as_its_four_months() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let whole = november_to_february().totals(&conn).unwrap();
    let months = [(2025, 11), (2025, 12), (2026, 1), (2026, 2)]
        .map(|(year, at)| Span::month(year, at).unwrap().totals(&conn).unwrap());
    for side in [Side::Income, Side::Spending] {
        let summed: i64 = months.iter().map(|one| one.total(side).cents).sum();
        let counted: u32 = months.iter().map(|one| one.total(side).count).sum();
        assert_eq!(whole.total(side).cents, summed, "{side:?}");
        assert_eq!(whole.total(side).count, counted, "{side:?}");
    }
    assert_eq!(whole.total(Side::Spending).cents, 63_000);
    assert_eq!(whole.total(Side::Income).cents, 890_000);
}

#[test]
fn a_quarter_reads_its_three_months() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    assert_eq!(
        Span::quarter(2026, 1),
        Span::months(month(2026, 1), month(2026, 3))
    );
    let lines = lines_of(
        &conn,
        &Step {
            year: Some(2026),
            quarter: Some(1),
            ..step("einnahmen_ausgaben")
        },
        today(),
    );
    assert!(
        lines.starts_with("1. Quartal 2026: Einnahmen 9.100,00 € (3 Buchungen), Ausgaben 575,00 €"),
        "{lines}"
    );
}

#[test]
fn the_label_of_a_span_names_its_months() {
    assert_eq!(Span::year(2026).label(), "2026");
    assert_eq!(Span::month(2026, 5).unwrap().label(), "Mai 2026");
    assert_eq!(Span::quarter(2026, 4).unwrap().label(), "4. Quartal 2026");
    let spring = Span::months(month(2026, 3), month(2026, 8)).unwrap();
    assert_eq!(spring.label(), "März bis August 2026");
    assert_eq!(
        november_to_february().label(),
        "November 2025 bis Februar 2026"
    );
    let years = Span::months(month(2024, 1), month(2026, 12)).unwrap();
    assert_eq!(years.label(), "2024 bis 2026");
}

#[test]
fn a_span_within_a_year_is_only_one_inside_it() {
    assert!(Span::year(2026).within(2026));
    assert!(Span::quarter(2026, 2).unwrap().within(2026));
    assert!(!Span::year(2026).within(2025));
    let turn = november_to_february();
    assert!(!turn.within(2025));
    assert!(!turn.within(2026));
}

#[test]
fn the_course_over_the_turn_of_a_year_and_its_aufstellung_agree_to_the_cent() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let found = lookup(
        &conn,
        &Step {
            query: Some("Strom".into()),
            from: Some("2025-11".into()),
            to: Some("2026-02".into()),
            ..step("verlauf")
        },
        today(),
    )
    .unwrap();
    let asked = found.over_bookings.first().unwrap();
    let made = crate::commands::breakdown::of(&conn, asked)
        .unwrap()
        .unwrap();
    let months: Vec<String> = made.months.iter().map(|month| month.text.clone()).collect();
    assert_eq!(months, ["60,00 €", "90,00 €", "200,00 €", "250,00 €"]);
    assert_eq!(
        made.title,
        "Testkategorie Strom November 2025 bis Februar 2026"
    );
    let summary = found.lines.last().unwrap();
    for part in [
        format!("zusammen {}", made.sum_text),
        made.highest.clone().unwrap(),
        made.lowest.clone().unwrap(),
        format!("im Mittel {}", made.mean_text),
    ] {
        assert!(summary.contains(&part), "{part} in {summary}");
    }
    assert_eq!(made.sum_text, "600,00 €");
}

#[test]
fn seit_without_a_year_asked_in_january_reads_into_the_year_before() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let lines = lines_of(
        &conn,
        &Step {
            from: Some("11".into()),
            ..step("einnahmen_ausgaben")
        },
        date(2026, 1, 20),
    );
    assert!(
        lines.starts_with(
            "November 2025 bis Januar 2026: Einnahmen 5.900,00 € (2 Buchungen), Ausgaben 380,00 €"
        ),
        "{lines}"
    );
}

#[test]
fn all_reads_from_the_first_to_the_last_year_of_the_archive() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let lines = lines_of(
        &conn,
        &Step {
            all: true,
            year: Some(2026),
            ..step("einnahmen_ausgaben")
        },
        today(),
    );
    let spent = |year| {
        evaluations::year(&conn, year)
            .unwrap()
            .total(Side::Spending)
            .cents
    };
    let both = Cents::new(spent(2025) + spent(2026)).to_string();
    assert!(
        lines.starts_with(&format!(
            "2025 bis 2026: Einnahmen 9.100,00 € (3 Buchungen), Ausgaben {both}"
        )),
        "{lines}"
    );
}

#[test]
fn a_comparison_of_a_quarter_without_a_second_compares_the_same_quarter_a_year_before() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            quarter: Some(1),
            ..step("vergleich")
        },
        today(),
    )
    .unwrap();
    let spending = found
        .lines
        .iter()
        .find(|line| line.starts_with("Ausgaben"))
        .unwrap();
    assert!(
        spending.starts_with(
            "Ausgaben: 1. Quartal 2026 575,00 €, 1. Quartal 2025 100,00 €, Unterschied 475,00 €"
        ),
        "{spending}"
    );
}

#[test]
fn a_month_without_a_year_is_searched_in_the_year_of_the_day_given() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let march = Step {
        query: Some("Energie".into()),
        month: Some(3),
        ..step("buchungen")
    };
    let lines = lines_of(&conn, &march, date(2025, 4, 14));
    assert!(
        lines.starts_with("1 Buchung März 2025 mit „Energie“: Ausgaben 100,00 € in 1 Buchung"),
        "{lines}"
    );
    let a_year_later = lookup(&conn, &march, date(2026, 4, 14)).unwrap();
    assert!(a_year_later.empty, "{:?}", a_year_later.lines);
}

#[test]
fn a_first_month_after_the_last_is_answered_why() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            from: Some("2026-03".into()),
            to: Some("2026-01".into()),
            ..step("einnahmen_ausgaben")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.lines, ["from liegt nach to."]);
    assert!(found.empty);
}

#[test]
fn a_month_named_without_a_year_that_has_not_begun_is_of_the_year_before() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let december = Step {
        month: Some(12),
        ..step("einnahmen_ausgaben")
    };
    let lines = lines_of(&conn, &december, date(2026, 4, 14));
    assert!(lines.starts_with("Dezember 2025: "), "{lines}");
}

#[test]
fn a_quarter_named_without_a_year_that_has_not_begun_is_of_the_year_before() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let fourth = Step {
        quarter: Some(4),
        ..step("einnahmen_ausgaben")
    };
    let lines = lines_of(&conn, &fourth, date(2026, 4, 14));
    assert!(lines.starts_with("4. Quartal 2025: "), "{lines}");
}

#[test]
fn a_first_month_without_a_year_before_a_last_with_one_is_the_last_such_month_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let over_the_turn = Step {
        from: Some("11".into()),
        to: Some("2026-02".into()),
        ..step("einnahmen_ausgaben")
    };
    let lines = lines_of(&conn, &over_the_turn, date(2026, 12, 17));
    assert!(
        lines.starts_with("November 2025 bis Februar 2026: "),
        "{lines}"
    );
}

#[test]
fn a_last_month_without_a_first_starts_in_the_year_the_step_names() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let the_year_to_december = Step {
        year: Some(2026),
        to: Some("2026-12".into()),
        ..step("einnahmen_ausgaben")
    };
    let lines = lines_of(&conn, &the_year_to_december, date(2026, 12, 17));
    assert!(lines.starts_with("2026: "), "{lines}");
}

#[test]
fn a_course_longer_than_the_months_kept_keeps_its_newest_months() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready_at(dir.path());
    let days: Vec<String> = (0..40)
        .map(|at| format!("{}-{:02}-10", 2021 + at / 12, at % 12 + 1))
        .collect();
    let bookings: Vec<(&str, i64, &str, Option<i64>)> = days
        .iter()
        .map(|day| (day.as_str(), -1_000, "Beispiel Markt", None))
        .collect();
    book(ready.connection(), &bookings);
    let conn = read_only(ready.path()).unwrap();
    let found = lookup(
        &conn,
        &Step {
            from: Some("2021-01".into()),
            to: Some("2024-04".into()),
            ..step("verlauf")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.count, 40);
    assert_eq!(found.rows.len(), 36);
    assert_eq!(found.rows[0].label, "Mai 2021");
    assert_eq!(found.rows[35].label, "April 2024");
}

#[test]
fn a_last_month_without_a_first_starts_where_the_quarter_the_step_names_starts() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = over_the_turn(dir.path());
    let fourth_to_december = Step {
        year: Some(2025),
        quarter: Some(4),
        to: Some("2025-12".into()),
        ..step("einnahmen_ausgaben")
    };
    let lines = lines_of(&conn, &fourth_to_december, date(2026, 12, 17));
    assert!(lines.starts_with("4. Quartal 2025: "), "{lines}");
}
