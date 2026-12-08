//! What the "Aufstellung" of an answer reads of the archive: the days a lookup reaches, and the category or the party
//! it named, found again by the words it asked.

use rusqlite::Connection;

use super::{Asked, contains_all, words};
use crate::directions::Direction;

/// The first and the last day a lookup reaches, as ISO days.
pub struct Range {
    pub from: String,
    pub to: String,
}

impl Range {
    pub fn of(asked: &Asked) -> Self {
        match (
            asked.year,
            asked.month.filter(|month| (1..=12).contains(month)),
        ) {
            // No month has a later day than the 31st, and days are compared as text.
            (Some(year), Some(month)) => Self {
                from: format!("{year}-{month:02}-01"),
                to: format!("{year}-{month:02}-31"),
            },
            (Some(year), None) => Self {
                from: format!("{year}-01-01"),
                to: format!("{year}-12-31"),
            },
            // A search in every year reaches from the first day the archive could hold to the last.
            (None, _) => Self {
                from: "0001-01-01".to_owned(),
                to: "9999-12-31".to_owned(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub direction: Direction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub id: i64,
    pub name: String,
}

/// The category whose name holds every word asked; of several, the one with the most bookings in the range.
pub fn category_named(
    conn: &Connection,
    asked: &Asked,
    range: &Range,
) -> rusqlite::Result<Option<Category>> {
    let wanted = words(Some(&asked.query));
    let categories = conn
        .prepare("SELECT id, name, direction FROM categories ORDER BY position, id")?
        .query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                direction: Direction::from_code(&row.get::<_, String>(2)?),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    most_booked(
        categories
            .into_iter()
            .filter(|category| !wanted.is_empty() && contains_all(&category.name, &wanted)),
        |category| booked(conn, crate::evaluations::CATEGORY, category.id, range),
    )
}

/// The party whose name holds every word asked; of several, the one with the most bookings in the range.
pub fn party_named(
    conn: &Connection,
    asked: &Asked,
    range: &Range,
) -> rusqlite::Result<Option<Party>> {
    let wanted = words(Some(&asked.query));
    let parties = conn
        .prepare("SELECT id, name FROM parties ORDER BY id")?
        .query_map([], |row| {
            Ok(Party {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    most_booked(
        parties
            .into_iter()
            .filter(|party| !wanted.is_empty() && contains_all(&party.name, &wanted)),
        |party| booked(conn, "b.party_id", party.id, range),
    )
}

/// Of the matches, the one with the most bookings, the last of equals.
fn most_booked<T>(
    matches: impl Iterator<Item = T>,
    booked: impl Fn(&T) -> rusqlite::Result<i64>,
) -> rusqlite::Result<Option<T>> {
    let mut most: Option<(i64, T)> = None;
    for one in matches {
        let count = booked(&one)?;
        if most.as_ref().is_none_or(|(highest, _)| count >= *highest) {
            most = Some((count, one));
        }
    }
    Ok(most.map(|(_, one)| one))
}

/// How many bookings of the range a category or a party has. `column` is one of two fixed expressions of this file.
fn booked(conn: &Connection, column: &str, id: i64, range: &Range) -> rusqlite::Result<i64> {
    conn.query_row(
        &format!("SELECT count(*) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE {column} = ?1 AND b.day >= ?2 AND b.day <= ?3 AND b.replaced_by IS NULL"),
        rusqlite::params![id, range.from, range.to],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::testing;

    fn asked(tool: &str, query: &str, year: Option<i32>) -> Asked {
        Asked {
            tool: tool.into(),
            query: query.into(),
            year,
            month: None,
            made_at: String::new(),
            sum_then: None,
        }
    }

    fn party(conn: &Connection, name: &str) -> i64 {
        conn.execute(
            "INSERT INTO parties (name, created_at) VALUES (?1, 'x')",
            [name],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn book(conn: &Connection, party: i64, day: &str) {
        let account = crate::statements::account_of(
            conn,
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            testing::t0(),
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, -500, 'Lastschrift', '', ?3)",
            params![account, day, party],
        )
        .unwrap();
    }

    #[test]
    fn a_lookup_reaches_its_month_its_year_or_every_day() {
        let mut one = asked("buchungen", "Brot", Some(2026));
        let year = Range::of(&one);
        assert_eq!(
            (year.from.as_str(), year.to.as_str()),
            ("2026-01-01", "2026-12-31")
        );
        one.month = Some(3);
        let month = Range::of(&one);
        assert_eq!(
            (month.from.as_str(), month.to.as_str()),
            ("2026-03-01", "2026-03-31")
        );
        one.month = Some(13);
        assert_eq!(Range::of(&one).to, "2026-12-31", "no month 13");
        let every = Range::of(&asked("buchungen", "Brot", None));
        assert_eq!(
            (every.from.as_str(), every.to.as_str()),
            ("0001-01-01", "9999-12-31")
        );
    }

    #[test]
    fn of_two_parties_named_alike_the_one_with_more_bookings_in_the_range_is_found() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let small = party(conn, "Testhaus Nord");
        let large = party(conn, "Testhaus Süd");
        book(conn, small, "2026-02-01");
        book(conn, large, "2026-03-01");
        book(conn, large, "2026-04-01");
        book(conn, small, "2025-04-01");
        book(conn, small, "2025-05-01");
        let in_2026 = asked("partei", "Testhaus", Some(2026));
        let found = party_named(conn, &in_2026, &Range::of(&in_2026)).unwrap();
        assert_eq!(found.map(|party| party.id), Some(large));
        let in_2025 = asked("partei", "Testhaus", Some(2025));
        let found = party_named(conn, &in_2025, &Range::of(&in_2025)).unwrap();
        assert_eq!(found.map(|party| party.id), Some(small));
        let nobody = asked("partei", "Niemand", Some(2026));
        assert_eq!(
            party_named(conn, &nobody, &Range::of(&nobody)).unwrap(),
            None
        );
    }

    #[test]
    fn a_category_is_found_by_the_words_of_its_name_with_its_direction() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        conn.execute(
            "INSERT INTO categories (name, direction, position) VALUES ('Testkategorie Lebensmittel', 'out', 99)",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        let wanted = asked("kategorie", "testkategorie lebensmittel", Some(2026));
        assert_eq!(
            category_named(conn, &wanted, &Range::of(&wanted)).unwrap(),
            Some(Category {
                id,
                name: "Testkategorie Lebensmittel".into(),
                direction: Direction::Out
            })
        );
        let empty = asked("kategorie", "  ", Some(2026));
        assert_eq!(
            category_named(conn, &empty, &Range::of(&empty)).unwrap(),
            None,
            "no words name nothing"
        );
    }
}
