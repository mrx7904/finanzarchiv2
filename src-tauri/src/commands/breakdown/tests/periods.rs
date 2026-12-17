//! The "Aufstellung" of a lookup over months from a first to a last, and of an answer kept before periods.

use super::*;

/// A category booked on the 5th of each of fifteen months, January 2025 to March 2026, a euro more each month.
fn fifteen_months(conn: &Connection) {
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES ('Testkategorie Lebensmittel', 'out', 99)",
        [],
    )
    .unwrap();
    let food = conn.last_insert_rowid();
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    for at in 0..15_i64 {
        let day = format!("{}-{:02}-05", 2025 + at / 12, at % 12 + 1);
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, category_id) VALUES (?1, 0, ?2, ?3, 'Buchung', 'Einkauf', ?4)",
            params![account, day, -(1_000 + at * 100), food],
        )
        .unwrap();
    }
}

#[test]
fn an_aufstellung_over_fifteen_months_keeps_every_month() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    fifteen_months(conn);
    let asked = Asked {
        year: None,
        first_month: Some("2025-01".into()),
        last_month: Some("2026-03".into()),
        ..asked("kategorie", "Lebensmittel")
    };
    let made = of(conn, &asked).unwrap().unwrap();
    assert_eq!(made.months.len(), 15);
    assert_eq!(made.period, "Januar 2025 bis März 2026");
    assert_eq!(
        made.title,
        "Testkategorie Lebensmittel Januar 2025 bis März 2026"
    );
    // Fifteen months of 10,00 € and 1,00 € more each month after the first.
    assert_eq!(made.sum, 15 * 1_000 + 105 * 100);
}

#[test]
fn an_answer_kept_before_periods_opens_its_aufstellung_as_before() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    fifteen_months(conn);
    let kept: Asked = serde_json::from_str(
        r#"{"tool":"kategorie","query":"Lebensmittel","year":2025,"month":null,"made_at":"2026-11-03T10:00:00Z","sum_then":null}"#,
    )
    .unwrap();
    assert_eq!(
        (
            kept.first_month.as_deref(),
            kept.last_month.as_deref(),
            kept.chosen
        ),
        (None, None, None)
    );
    let range = Range::of(&kept);
    assert_eq!(
        (range.from.as_str(), range.to.as_str()),
        ("2025-01-01", "2025-12-31")
    );
    let made = of(conn, &kept).unwrap().unwrap();
    assert_eq!(made.title, "Testkategorie Lebensmittel 2025");
    assert_eq!(made.months.len(), 12);
}
