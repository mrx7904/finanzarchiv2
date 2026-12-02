use rusqlite::params;

use super::*;
use crate::archive;
use crate::testing;

#[test]
fn an_aufstellung_sums_its_months_to_the_cent_and_its_bookings_to_their_month() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    conn.execute("INSERT INTO categories (name, direction, position) VALUES ('Testkategorie Lebensmittel', 'out', 99)", []).unwrap();
    let food = conn.last_insert_rowid();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let mut seed: u64 = 90;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        seed >> 33
    };
    for day in 0..300_u64 {
        let date = jiff::civil::date(2026, 1, 1)
            .checked_add(jiff::Span::new().days(i64::try_from(day).unwrap()))
            .unwrap();
        let cents = i64::try_from(next() % 8_000).unwrap() + 1;
        // Spending of the category, a refund now and then, and bookings of no category.
        let (amount, category) = match next() % 6 {
            0 => (cents / 3 + 1, Some(food)),
            1 | 2 => (-cents, None),
            _ => (-cents, Some(food)),
        };
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, category_id) VALUES (?1, 0, ?2, ?3, 'Buchung', 'Einkauf', ?4)",
            params![account, date.to_string(), amount, category],
        )
        .unwrap();
    }
    let asked = Asked {
        tool: "kategorie".into(),
        query: "Lebensmittel".into(),
        year: Some(2026),
        month: None,
        made_at: "2026-11-03T10:00:00Z".into(),
        sum_then: None,
    };
    let made = of(conn, &asked).unwrap().expect("an Aufstellung");
    assert_eq!(made.direction, "out");
    assert_eq!(
        made.months
            .iter()
            .map(|month| i64::from(month.cents))
            .sum::<i64>(),
        i64::from(made.sum)
    );
    assert_eq!(
        made.months.iter().map(|month| month.count).sum::<u32>(),
        made.count
    );
    for month in &made.months {
        assert_eq!(
            u32::try_from(month.bookings.len()).unwrap(),
            month.count,
            "{}",
            month.month
        );
        for booking in &month.bookings {
            let (day, category): (String, Option<i64>) = conn
                .query_row(
                    "SELECT day, category_id FROM bookings WHERE id = ?1",
                    [booking],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap();
            assert!(day.starts_with(&month.month), "{day} in {}", month.month);
            assert_eq!(category, Some(food));
        }
    }
    // The sum is the spending of the category as "Auswertungen" counts it, refunds lowering it.
    let year = crate::evaluations::year(conn, 2026).unwrap();
    let counted = year
        .categories
        .iter()
        .find(|part| part.id == Some(food) && part.side == crate::evaluations::Side::Spending)
        .unwrap();
    assert_eq!(i64::from(made.sum), counted.sum.cents);
    // Opened again after the archive changed, it says so.
    let changed = of(
        conn,
        &Asked {
            sum_then: Some(i64::from(made.sum) + 1),
            ..asked.clone()
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        changed.changed.as_deref(),
        Some("Seit dem 03.11.2026 hat sich das Archiv geändert")
    );
    assert!(
        of(
            conn,
            &Asked {
                sum_then: Some(i64::from(made.sum)),
                ..asked
            }
        )
        .unwrap()
        .unwrap()
        .changed
        .is_none()
    );
}
