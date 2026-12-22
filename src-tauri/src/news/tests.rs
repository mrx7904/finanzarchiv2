use rusqlite::params;

use super::*;
use crate::testing;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn document(conn: &Connection, number: u8, name: &str, came: &str, state: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state) VALUES (?1, 'pdf', 'other', ?2, 1, 'dialog', ?3, ?4)",
        params![format!("{number:064x}"), name, came, state],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn names(news: &News) -> Vec<&str> {
    news.documents.iter().map(|one| one.name.as_str()).collect()
}

/// A statement of a month with the payments of one subscription, that came with `document`.
fn statement(
    conn: &Connection,
    document: i64,
    closing: &str,
    off_by: i64,
    payments: &[(&str, i64)],
) {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let party = crate::parties::party_of(conn, "Beispiel Musik", None, testing::t0())
        .unwrap()
        .unwrap();
    let sum: i64 = payments.iter().map(|(_, cents)| cents).sum();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'A', '2026-01-01', ?3, 100000, ?4, ?5, 'x')",
        params![document, account, closing, 100_000 + sum + off_by, sum],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    for (position, (day, cents)) in payments.iter().enumerate() {
        conn.execute(
            "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, ?2, ?3, ?4, ?5, 'Buchung', '', ?6)",
            params![account, statement, i64::try_from(position).unwrap(), day, cents, party],
        )
        .unwrap();
    }
}

#[test]
fn the_news_are_what_came_since_and_without_any_the_last_that_came() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    document(conn, 1, "alt", "2026-10-01T09:00:00Z", "filed");
    document(conn, 2, "gestern", "2026-10-30T09:00:00.25Z", "filed");
    document(conn, 3, "heute", "2026-10-31T09:00:00Z", "waiting");
    let now = at("2026-10-31T18:00:00Z");
    let since = |text: &str| news(conn, now, Some(at(text)), 5).unwrap();

    let two = since("2026-10-30T09:00:00Z");
    assert_eq!((two.came, names(&two)), (2, vec!["heute", "gestern"]));
    assert_eq!(two.documents[0].line, "wartet auf Prüfung");
    assert_eq!(two.documents[1].line, "abgelegt");

    let none = since("2026-10-31T10:00:00Z");
    assert_eq!(
        (none.came, names(&none)),
        (0, vec!["heute", "gestern", "alt"])
    );
    // Without a last look those of the last seven days.
    let first = news(conn, now, None, 1).unwrap();
    assert_eq!((first.came, names(&first)), (2, vec!["heute"]));
}

#[test]
fn a_statement_says_its_bookings_and_whether_it_agrees_with_the_bank() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let good = document(conn, 1, "Auszug 1", "2026-10-31T09:00:00Z", "filed");
    statement(
        conn,
        good,
        "2026-10-31",
        0,
        &[("2026-10-05", -1_199), ("2026-10-06", -500)],
    );
    let off = document(conn, 2, "Auszug 2", "2026-10-31T08:00:00Z", "filed");
    statement(conn, off, "2026-09-30", 5, &[("2026-09-05", -1_199)]);
    let shown = news(conn, at("2026-10-31T18:00:00Z"), None, 5).unwrap();
    assert_eq!(
        shown
            .documents
            .iter()
            .map(|one| one.line.as_str())
            .collect::<Vec<_>>(),
        [
            "2 Buchungen, stimmt mit der Bank",
            "1 Buchung, stimmt nicht mit der Bank"
        ]
    );
}

#[test]
fn a_subscription_is_dearer_only_with_the_statement_that_shows_it_and_not_of_the_past() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let old = document(conn, 1, "Auszug 1", "2026-09-30T09:00:00Z", "filed");
    statement(
        conn,
        old,
        "2026-09-30",
        0,
        &[
            ("2026-06-05", -999),
            ("2026-07-05", -999),
            ("2026-08-05", -999),
            ("2026-09-05", -999),
        ],
    );
    let new = document(conn, 2, "Auszug 2", "2026-10-31T09:00:00Z", "filed");
    statement(conn, new, "2026-10-31", 0, &[("2026-10-05", -1_149)]);
    let now = at("2026-10-31T18:00:00Z");
    let dearer = |since: &str| news(conn, now, Some(at(since)), 5).unwrap().dearer;
    let shown = dearer("2026-10-30T09:00:00Z");
    assert_eq!(
        shown
            .iter()
            .map(|one| (one.name.as_str(), one.line.as_str()))
            .collect::<Vec<_>>(),
        [("Beispiel Musik", "seit Oktober 2026 1,50 € mehr")]
    );
    assert_eq!(dearer("2026-10-31T10:00:00Z"), []);
    // The same statement read a year later is of the past.
    conn.execute(
        "UPDATE documents SET imported_at = '2027-10-31T09:00:00Z' WHERE id = ?1",
        [new],
    )
    .unwrap();
    assert_eq!(
        news(conn, at("2027-10-31T18:00:00Z"), None, 5)
            .unwrap()
            .dearer,
        []
    );
}
