use rusqlite::{Connection, params};

use super::*;
use crate::archive;
use crate::directions::BookingDirection;
use crate::kinds::Kind;
use crate::testing;

fn party(conn: &Connection, name: &str) -> i64 {
    crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap()
}

fn document(conn: &Connection, number: u8, kind: Kind, party: i64, values: &[(&str, &str)]) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', 'x', 'filed', ?4)",
        params![format!("{number:064x}"), kind.code(), format!("d{number}.pdf"), party],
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

fn booking(conn: &Connection, day: &str, cents: i64, party: Option<i64>, purpose: &str) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', 'Testhaus Energie AG', ?4, ?5)",
        params![account, day, cents, purpose, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn a_booking_shows_its_document_its_party_over_the_year_and_what_might_be_its_document() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        energy,
        &[
            ("gross", "8500"),
            ("invoice_date", "2026-02-01"),
            ("invoice_number", "R-2026-7"),
            ("sender", "Testhaus Energie AG"),
        ],
    );
    let paid = booking(conn, "2026-02-14", -8_500, Some(energy), "Abschlag Februar");
    let earlier = booking(conn, "2026-01-14", -8_500, Some(energy), "Abschlag Januar");
    booking(
        conn,
        "2025-12-14",
        -8_000,
        Some(energy),
        "Abschlag Dezember",
    );
    let twice = document(
        conn,
        2,
        Kind::Invoice,
        energy,
        &[("gross", "4200"), ("invoice_date", "2026-03-01")],
    );
    let first = booking(conn, "2026-03-03", -4_200, Some(energy), "");
    booking(conn, "2026-03-20", -4_200, Some(energy), "");
    crate::links::find(conn, testing::t0()).unwrap();

    let detail = detail_of(conn, paid).unwrap();
    assert_eq!(detail.purpose, "Abschlag Februar");
    assert!(!detail.incoming && detail.amount.contains("85,00"));
    assert_eq!(detail.documents.len(), 1);
    let card = &detail.documents[0];
    assert_eq!(
        (
            card.document,
            card.sender.as_deref(),
            card.number.as_deref(),
            card.day.as_deref()
        ),
        (
            u32::try_from(invoice).unwrap(),
            Some("Testhaus Energie AG"),
            Some("R-2026-7"),
            Some("2026-02-01")
        )
    );
    assert!(
        card.amount
            .as_deref()
            .is_some_and(|amount| amount.contains("85,00"))
    );
    assert!(!card.why.is_empty());
    let year = detail.party_year.as_ref().unwrap();
    assert_eq!(
        (year.party.as_str(), year.year, year.count),
        ("Testhaus Energie", 2026, 4)
    );
    assert!(year.sum.contains("254,00"), "{}", year.sum);
    assert!(
        !year
            .latest
            .iter()
            .any(|brief| brief.id == u32::try_from(paid).unwrap()),
        "not itself"
    );
    assert_eq!(year.latest.len(), 4, "the year before too");
    assert!(detail.candidates.is_empty() && detail.movement.is_none());
    assert!(detail_of(conn, earlier).unwrap().documents.is_empty());

    let asked = detail_of(conn, first).unwrap();
    assert_eq!(asked.candidates.len(), 1, "a question in Prüfen names it");
    assert_eq!(asked.candidates[0].document, u32::try_from(twice).unwrap());
    assert_eq!(asked.candidates[0].link, None);
    crate::links::answer(conn, twice, Some(first), testing::t0()).unwrap();
    let answered = detail_of(conn, first).unwrap();
    assert!(answered.candidates.is_empty());
    assert_eq!(
        answered.documents[0].document,
        u32::try_from(twice).unwrap()
    );
}

fn filter(around: Option<u32>) -> BookingFilter {
    BookingFilter {
        account: None,
        from: None,
        to: None,
        category: None,
        text: None,
        offset: 0,
        limit: 50,
        around,
        direction: None,
        without_category: None,
        party: None,
        bookings: None,
        except_categories: None,
        document: None,
    }
}

#[test]
fn a_jump_to_a_booking_beyond_the_first_rows_loads_the_rows_around_it() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let market = party(conn, "Beispiel Markt");
    let mut ids = Vec::new();
    let mut day = jiff::civil::date(2026, 10, 31);
    for at in 0..300 {
        ids.push(booking(
            conn,
            &day.to_string(),
            -100 - at,
            Some(market),
            "Einkauf",
        ));
        day = day.yesterday().unwrap();
    }
    let wanted = ids[250];
    let page = bookings_page(conn, &filter(Some(u32::try_from(wanted).unwrap()))).unwrap();
    assert!(!page.missing);
    assert_eq!(page.offset, 250 - ROWS_ABOVE_A_JUMP);
    assert_eq!(page.total, 300);
    assert!(
        page.rows.iter().any(|row| i64::from(row.id) == wanted),
        "the booking stands among the rows loaded"
    );
    assert_eq!(
        i64::from(page.rows[usize::try_from(ROWS_ABOVE_A_JUMP).unwrap()].id),
        wanted
    );

    let first = bookings_page(conn, &filter(Some(u32::try_from(ids[0]).unwrap()))).unwrap();
    assert_eq!(first.offset, 0);

    let gone = bookings_page(conn, &filter(Some(999_999))).unwrap();
    assert!(gone.missing);
    assert_eq!(gone.offset, 0);
    assert_eq!(gone.rows.len(), 50);

    assert_eq!(
        booking_line(conn, ids[0]).unwrap(),
        "Beispiel Markt · 31.10.2026"
    );
    assert_eq!(booking_line(conn, 999_999).unwrap(), "Buchung");
    assert_eq!(document_line(conn, 999_999).unwrap(), "Dokument");
}

/// In cents as booked.
fn listed_sum(conn: &Connection, filter: &BookingFilter) -> (i64, u32) {
    let mut sum = 0;
    let mut count = 0;
    let mut offset = 0;
    loop {
        let page = bookings_page(
            conn,
            &BookingFilter {
                offset,
                limit: 500,
                ..filter.clone()
            },
        )
        .unwrap();
        for row in &page.rows {
            let shown = row.amount.trim_end_matches(" €").replace(['.', ','], "");
            let cents: i64 = shown.parse().unwrap();
            sum += if row.incoming {
                cents.abs()
            } else {
                -cents.abs()
            };
            count += 1;
        }
        offset += u32::try_from(page.rows.len()).unwrap();
        if page.rows.is_empty() || offset >= page.total {
            return (sum, count);
        }
    }
}

/// The year is generated with refunds, money out on a category of income, moves between own accounts and bookings
/// without a category.
#[test]
fn a_figure_of_the_evaluations_opens_the_bookings_that_make_it_to_the_cent() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let category = |name: &str, direction: &str| -> i64 {
        conn.execute(
            "INSERT INTO categories (name, direction, position) VALUES (?1, ?2, 99)",
            params![name, direction],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    let food = category("Testkategorie Essen", "out");
    let salary = category("Testkategorie Gehalt", "in");
    let mut seed: u64 = 2026;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        seed >> 33
    };
    let mut ids = Vec::new();
    for day in 0..300_u64 {
        let date = jiff::civil::date(2026, 1, 1)
            .checked_add(jiff::Span::new().days(i64::try_from(day).unwrap()))
            .unwrap();
        let cents = i64::try_from(next() % 20_000).unwrap() + 1;
        let (amount, category) = match next() % 5 {
            0 => (cents * 10, Some(salary)),
            1 => (cents, Some(food)),
            2 => (-cents, Some(salary)),
            3 => (-cents, None),
            _ => (-cents, Some(food)),
        };
        let id = booking(conn, &date.to_string(), amount, None, "Testbuchung");
        conn.execute(
            "UPDATE bookings SET category_id = ?2 WHERE id = ?1",
            params![id, category],
        )
        .unwrap();
        ids.push(id);
    }
    for pair in ids.chunks(2).take(2) {
        conn.execute(
            "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.test:1', '{}', 'x')",
            params![pair[0], pair[1]],
        )
        .unwrap();
    }
    let year = crate::evaluations::year(conn, 2026).unwrap();
    let year_filter = BookingFilter {
        from: Some("2026-01-01".into()),
        to: Some("2026-12-31".into()),
        ..filter(None)
    };
    let income = year.total(crate::evaluations::Side::Income);
    let spending = year.total(crate::evaluations::Side::Spending);
    let (listed, count) = listed_sum(
        conn,
        &BookingFilter {
            direction: Some(BookingDirection::In),
            ..year_filter.clone()
        },
    );
    assert_eq!((listed, count), (income.cents, income.count), "Einnahmen");
    let (listed, count) = listed_sum(
        conn,
        &BookingFilter {
            direction: Some(BookingDirection::Out),
            ..year_filter.clone()
        },
    );
    assert_eq!(
        (-listed, count),
        (spending.cents, spending.count),
        "Ausgaben"
    );
    let (_, moves) = listed_sum(
        conn,
        &BookingFilter {
            direction: Some(BookingDirection::Moves),
            ..year_filter.clone()
        },
    );
    assert_eq!(moves, 4);
    for (side, direction) in [
        (crate::evaluations::Side::Income, "in"),
        (crate::evaluations::Side::Spending, "out"),
    ] {
        let without = year
            .categories
            .iter()
            .find(|part| part.id.is_none() && part.side == side)
            .map_or((0, 0), |part| (part.sum.cents, part.sum.count));
        let (listed, count) = listed_sum(
            conn,
            &BookingFilter {
                direction: Some(sent(direction)),
                without_category: Some(true),
                ..year_filter.clone()
            },
        );
        let listed = if direction == "out" { -listed } else { listed };
        assert_eq!((listed, count), without, "Ohne Kategorie {direction}");
    }
    let amount = conn
        .query_row(
            "SELECT abs(amount_cents) FROM bookings WHERE id = ?1",
            [ids[10]],
            |row| row.get::<_, i64>(0),
        )
        .unwrap();
    let typed = crate::money::Cents::new(amount)
        .to_string()
        .trim_end_matches(" €")
        .to_owned();
    let found = bookings_page(
        conn,
        &BookingFilter {
            text: Some(typed),
            ..filter(None)
        },
    )
    .unwrap();
    assert!(found.rows.iter().any(|row| i64::from(row.id) == ids[10]));
}

#[test]
fn a_spending_without_a_document_is_found_and_a_marked_one_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let shop = party(conn, "Beispiel Markt");
    let insurance = party(conn, "Beispiel Versicherung");
    let plain = booking(conn, "2026-03-01", -1250, Some(shop), "Einkauf");
    let linked = booking(conn, "2026-03-02", -4999, Some(shop), "R-1");
    let document = document(conn, 1, Kind::Invoice, shop, &[("gross", "4999")]);
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -4999, 'link.test:1', '{}', 'x')",
        params![document, linked],
    )
    .unwrap();
    let moved = booking(conn, "2026-03-03", -50_000, None, "Umbuchung");
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, NULL, 'move.test:1', '{}', 'x')",
        [moved],
    )
    .unwrap();
    let marked = booking(conn, "2026-03-04", -300, Some(shop), "Trinkgeld");
    conn.execute(
        "UPDATE bookings SET needs_no_document = 1 WHERE id = ?1",
        [marked],
    )
    .unwrap();
    let by_party = booking(conn, "2026-03-05", -8900, Some(insurance), "Beitrag");
    conn.execute(
        "UPDATE parties SET needs_no_document = 1 WHERE id = ?1",
        [insurance],
    )
    .unwrap();
    let income = booking(conn, "2026-03-06", 259_440, None, "Gehalt");
    let ids = |document: &str| -> Vec<i64> {
        bookings_page(
            conn,
            &BookingFilter {
                document: Some(document.into()),
                ..filter(None)
            },
        )
        .unwrap()
        .rows
        .iter()
        .map(|row| i64::from(row.id))
        .collect()
    };
    assert_eq!(ids("without"), [plain]);
    assert_eq!(ids("with"), [linked]);
    assert!(!ids("without").contains(&by_party));
    assert!(!ids("without").contains(&income));
}

#[test]
fn a_party_of_the_evaluations_opens_the_bookings_that_make_its_sum() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let shop = party(conn, "Beispiel Markt");
    let employer = party(conn, "Beispiel Software GmbH");
    booking(conn, "2026-02-01", -1250, Some(shop), "Einkauf");
    booking(conn, "2026-02-03", -4999, Some(shop), "Einkauf");
    booking(conn, "2026-02-05", 300, Some(shop), "Erstattung");
    booking(conn, "2026-02-28", 259_440, Some(employer), "Gehalt");
    booking(conn, "2026-03-01", -800, None, "Bargeld");
    booking(conn, "2025-12-30", -700, Some(shop), "Vorjahr");
    let year = crate::evaluations::year(conn, 2026).unwrap();
    let year_filter = BookingFilter {
        from: Some("2026-01-01".into()),
        to: Some("2026-12-31".into()),
        ..filter(None)
    };
    for part in &year.parties {
        let direction = match part.side {
            crate::evaluations::Side::Income => "in",
            crate::evaluations::Side::Spending => "out",
        };
        let party = part.id.map_or(BookingParty::Without, |id| {
            BookingParty::Of(u32::try_from(id).unwrap())
        });
        let (listed, count) = listed_sum(
            conn,
            &BookingFilter {
                direction: Some(sent(direction)),
                party: Some(party),
                ..year_filter.clone()
            },
        );
        let listed = if direction == "out" { -listed } else { listed };
        assert_eq!(
            (listed, count),
            (part.sum.cents, part.sum.count),
            "{:?} {direction}",
            part.name
        );
    }
    assert!(year.parties.iter().any(|part| part.id.is_none()));
    let first = listed_sum(
        conn,
        &BookingFilter {
            bookings: Some(vec![1, 3]),
            ..filter(None)
        },
    );
    assert_eq!(first, (-1250 + 300, 2));
}

#[test]
fn a_cell_of_category_by_month_and_a_part_of_a_week_open_the_bookings_that_make_them_to_the_cent() {
    use crate::evaluations::steps;
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    // Eight categories of spending, so the five largest stand alone and three fall into "Übrige".
    let categories: Vec<i64> = (0..8)
        .map(|at| {
            conn.execute(
                "INSERT INTO categories (name, direction, position) VALUES (?1, 'out', 99)",
                params![format!("Testkategorie {at}")],
            )
            .unwrap();
            conn.last_insert_rowid()
        })
        .collect();
    let mut seed: u64 = 86;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        seed >> 33
    };
    for day in 0..365_u64 {
        let date = jiff::civil::date(2026, 1, 1)
            .checked_add(jiff::Span::new().days(i64::try_from(day).unwrap()))
            .unwrap();
        for _ in 0..2 {
            let cents = i64::try_from(next() % 9_000).unwrap() + 1;
            let pick = usize::try_from(next() % 10).unwrap();
            // Mostly spending, now and then a refund, and some without a category.
            let (amount, category) = match pick {
                8 => (-cents, None),
                9 => (
                    cents / 4 + 1,
                    categories
                        .get(usize::try_from(next() % 8).unwrap())
                        .copied(),
                ),
                _ => (
                    -cents * i64::try_from(pick + 1).unwrap(),
                    categories.get(pick).copied(),
                ),
            };
            let id = booking(conn, &date.to_string(), amount, None, "Testbuchung");
            conn.execute(
                "UPDATE bookings SET category_id = ?2 WHERE id = ?1",
                params![id, category],
            )
            .unwrap();
        }
    }
    let shown = steps::of_year(conn, 2026, jiff::civil::date(2027, 1, 15)).unwrap();
    assert_eq!(shown.groups.len(), steps::GROUPS);
    let out = |from: &str, to: &str| BookingFilter {
        from: Some(from.into()),
        to: Some(to.into()),
        direction: Some(BookingDirection::Out),
        ..filter(None)
    };
    for row in shown.grid.iter().filter(|row| row.id.is_some()) {
        for (month, cents) in row.months.iter().enumerate().step_by(3) {
            let first = jiff::civil::date(2026, i8::try_from(month + 1).unwrap(), 1);
            let (listed, _) = listed_sum(
                conn,
                &BookingFilter {
                    category: row.id.map(|id| u32::try_from(id).unwrap()),
                    ..out(&first.to_string(), &first.last_of_month().to_string())
                },
            );
            assert_eq!(-listed, *cents, "{:?} im Monat {}", row.name, month + 1);
        }
    }
    // "Übrige" is every category but the five of their own.
    let own: Vec<u32> = shown
        .groups
        .iter()
        .filter(|group| !group.rest)
        .filter_map(|group| group.id)
        .map(|id| u32::try_from(id).unwrap())
        .collect();
    for week in shown.weeks.iter().step_by(5) {
        for (group, cents) in shown.groups.iter().zip(&week.parts) {
            let base = out(&week.from.to_string(), &week.to.to_string());
            let filter = if group.rest {
                BookingFilter {
                    except_categories: Some(own.clone()),
                    ..base
                }
            } else {
                BookingFilter {
                    category: group.id.map(|id| u32::try_from(id).unwrap()),
                    ..base
                }
            };
            let (listed, _) = listed_sum(conn, &filter);
            assert_eq!(
                -listed, *cents,
                "{} in der Woche ab {}",
                group.name, week.from
            );
        }
    }
}

#[test]
fn the_head_of_a_month_is_the_sum_of_its_rows_and_the_days_sum_to_the_months_under_any_filter() {
    let dir = tempfile::tempdir().unwrap();
    let archive::Opened::Ready(ready) =
        archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
    else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let food = {
        conn.execute("INSERT INTO categories (name, direction, position) VALUES ('Testkategorie Essen', 'out', 99)", []).unwrap();
        conn.last_insert_rowid()
    };
    let mut seed: u64 = 87;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        seed >> 33
    };
    let mut ids = Vec::new();
    for day in 0..365_u64 {
        let date = jiff::civil::date(2026, 1, 1)
            .checked_add(jiff::Span::new().days(i64::try_from(day).unwrap()))
            .unwrap();
        for _ in 0..(next() % 3) {
            let cents = i64::try_from(next() % 15_000).unwrap() + 1;
            let incoming = next() % 6 == 0;
            let purpose = if next() % 2 == 0 {
                "Markt Einkauf"
            } else {
                "Sonstiges"
            };
            let id = booking(
                conn,
                &date.to_string(),
                if incoming { cents * 10 } else { -cents },
                None,
                purpose,
            );
            if next() % 3 == 0 {
                conn.execute(
                    "UPDATE bookings SET category_id = ?2 WHERE id = ?1",
                    params![id, food],
                )
                .unwrap();
            }
            ids.push(id);
        }
    }
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.test:1', '{}', 'x')",
        params![ids[3], ids[4]],
    )
    .unwrap();
    let cents_of = |row: &BookingRow| -> i64 {
        let shown: i64 = row
            .amount
            .trim_end_matches(" €")
            .replace(['.', ','], "")
            .parse()
            .unwrap();
        shown.abs()
    };
    for filter in [
        filter(None),
        BookingFilter {
            text: Some("Markt".into()),
            ..filter(None)
        },
        BookingFilter {
            category: Some(u32::try_from(food).unwrap()),
            ..filter(None)
        },
    ] {
        let shown = months::booking_months(conn, &filter, Some("2026-10".into()), 4).unwrap();
        assert_eq!(
            shown
                .months
                .iter()
                .map(|month| month.month.as_str())
                .collect::<Vec<_>>(),
            ["2026-10", "2026-09", "2026-08", "2026-07"]
        );
        assert_eq!(
            (shown.newer.as_deref(), shown.older.as_deref()),
            (Some("2026-11"), Some("2026-06"))
        );
        for month in &shown.months {
            assert_eq!(
                u32::try_from(month.rows.len()).unwrap(),
                month.count,
                "{}",
                month.month
            );
            assert!(
                month
                    .rows
                    .iter()
                    .all(|row| row.day.starts_with(&month.month))
            );
            let counted = month.rows.iter().filter(|row| row.movement.is_none());
            let (income, spending) = counted.fold((0, 0), |(income, spending), row| {
                if row.incoming {
                    (income + cents_of(row), spending)
                } else {
                    (income, spending + cents_of(row))
                }
            });
            assert_eq!(
                (i64::from(month.income), i64::from(month.spending)),
                (income, spending),
                "{}",
                month.month
            );
            assert_eq!(
                month
                    .shares
                    .iter()
                    .map(|share| i64::from(share.cents))
                    .sum::<i64>(),
                spending,
                "{}",
                month.month
            );
            let days = shown
                .days
                .iter()
                .filter(|day| day.day.starts_with(&month.month));
            let (day_in, day_out) = days.fold((0, 0), |(a, b), day| {
                (a + i64::from(day.income), b + i64::from(day.spending))
            });
            assert_eq!(
                (day_in, day_out),
                (income, spending),
                "the days of {}",
                month.month
            );
        }
        if filter.text.is_some() {
            assert!(
                shown
                    .months
                    .iter()
                    .flat_map(|month| &month.rows)
                    .all(|row| row.purpose.contains("Markt"))
            );
        }
    }
    let jumped = months::booking_months(
        conn,
        &filter(Some(u32::try_from(ids[10]).unwrap())),
        None,
        3,
    )
    .unwrap();
    assert_eq!(jumped.months[0].month, "2026-01");
    assert!(
        jumped.months[0]
            .rows
            .iter()
            .any(|row| i64::from(row.id) == ids[10])
    );
}

fn half_alone(conn: &Connection, out: i64) -> i64 {
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, NULL, ?2, '{}', 'x')",
        params![out, crate::moves::RULE_OWN_NAME_ALONE],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn a_booking_that_is_not_there_says_that_the_booking_is_not_there() {
    let (_dir, ready) = testing::ready_archive();
    let error = detail_of(ready.connection(), 999).unwrap_err();
    assert_eq!(error.kind, crate::commands::ErrorKind::NotFound);
    assert!(error.message.contains("Buchung"), "{}", error.message);
}

#[test]
fn a_half_alone_shows_its_move_in_the_detail_as_in_the_list() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let out = booking(conn, "2026-03-02", -50_000, None, "Übertrag");
    let pair = half_alone(conn, out);
    let shown = page::move_of(conn, out)
        .unwrap()
        .expect("a move in the list");
    let detail = detail_of(conn, out).unwrap();
    assert_eq!(detail.movement, Some(shown));
    assert_eq!(
        detail.movement.map(|movement| i64::from(movement.pair)),
        Some(pair)
    );
    assert_eq!(detail.counterpart, None);
}

#[test]
fn a_move_that_cannot_be_read_is_a_fault_and_not_no_move() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let out = booking(conn, "2026-03-02", -50_000, None, "Übertrag");
    half_alone(conn, out);
    conn.execute_batch("ALTER TABLE booking_pairs RENAME TO booking_pairs_away")
        .unwrap();
    assert!(page::move_of(conn, out).is_err(), "the list");
    assert_eq!(
        detail_of(conn, out).unwrap_err().kind,
        crate::commands::ErrorKind::Internal,
        "the detail"
    );
}

#[test]
fn the_other_half_of_a_move_that_cannot_be_read_is_a_fault_and_not_none() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let other = booking(conn, "2026-03-02", 50_000, None, "Übertrag");
    conn.execute_batch("ALTER TABLE accounts RENAME TO accounts_away")
        .unwrap();
    assert!(detail::brief_of(conn, other).is_err());
}

#[test]
fn a_booking_the_archive_cannot_read_is_a_fault_and_not_a_booking_that_is_gone() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let id = booking(conn, "2026-03-02", -1_000, None, "Einkauf");
    conn.execute_batch("ALTER TABLE accounts RENAME TO accounts_away")
        .unwrap();
    assert_eq!(
        detail_of(conn, id).unwrap_err().kind,
        crate::commands::ErrorKind::Internal
    );
}

#[test]
fn a_stored_list_of_candidates_that_is_no_list_is_a_fault_and_not_empty() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let id = booking(conn, "2026-03-02", -1_000, None, "Abschlag");
    let invoice = document(conn, 1, Kind::Invoice, energy, &[]);
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, 'keine Liste', 'x')",
        [invoice],
    )
    .unwrap();
    assert_eq!(
        detail_of(conn, id).unwrap_err().kind,
        crate::commands::ErrorKind::Internal
    );
}

#[test]
fn a_day_whose_year_is_no_number_is_a_fault_and_not_the_year_0() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let id = booking(conn, "XXXX-03-02", -1_000, Some(energy), "Abschlag");
    assert_eq!(
        detail_of(conn, id).unwrap_err().kind,
        crate::commands::ErrorKind::Internal
    );
}

/// The direction of the filter as the window sends it.
fn sent(direction: &str) -> BookingDirection {
    serde_json::from_value(direction.into()).unwrap()
}

#[test]
fn the_party_of_the_filter_is_one_party_or_none_never_the_id_0() {
    assert_eq!(
        serde_json::from_value::<BookingParty>(serde_json::json!({ "of": 5 })).unwrap(),
        BookingParty::Of(5)
    );
    assert_eq!(
        serde_json::from_value::<BookingParty>("without".into()).unwrap(),
        BookingParty::Without
    );
    assert_eq!(BookingParty::Without.id(), None);
}
