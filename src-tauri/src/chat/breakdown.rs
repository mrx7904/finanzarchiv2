//! What the "Aufstellung" of an answer reads of the archive: the days a lookup reaches, the category or the party it
//! named, found again by the words it asked, and the course over its months, which the lookup "verlauf" reckons by
//! the same function.

use rusqlite::{Connection, OptionalExtension};

use super::lookups::names::{self, Spellings};
use super::lookups::{BookingsWanted, Span, bookings_found};
use super::{Asked, words};
use crate::bookings::{Filter, PartyFilter, months};
use crate::directions::{BookingDirection, Direction};

/// The first and the last day a lookup reaches, as ISO days.
pub struct Range {
    pub from: String,
    pub to: String,
}

impl Range {
    /// The months it was asked for, else its year or its month, else every day the archive could hold.
    pub fn of(asked: &Asked) -> Self {
        let (from, to) = Span::of_asked(asked).map_or_else(
            || ("0001-01-01".to_owned(), "9999-12-31".to_owned()),
            Span::days,
        );
        Self { from, to }
    }
}

/// The period an "Aufstellung" was asked for in words, "März bis August 2026", none for every year.
pub fn span_label(asked: &Asked) -> Option<String> {
    Span::of_asked(asked).map(Span::label)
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

/// The category whose name holds every word asked, folded; of several, the one with the most bookings in the range.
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
            .filter(|category| names::named(&category.name, &wanted)),
        |category| booked(conn, crate::evaluations::CATEGORY, category.id, range),
    )
}

/// The party whose name or one of whose spellings holds every word asked, folded; of several, the one with the most
/// bookings in the range.
pub fn party_named(
    conn: &Connection,
    asked: &Asked,
    range: &Range,
) -> rusqlite::Result<Option<Party>> {
    let wanted = words(Some(&asked.query));
    let spellings = Spellings::of(conn)?;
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
            .filter(|party| spellings.names(party.id, &party.name, &wanted)),
        |party| booked(conn, "b.party_id", party.id, range),
    )
}

/// What a lookup over bookings named: a category, a party, or the bookings a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    Category(Category),
    Party(Party),
    Bookings(Found),
}

/// The bookings a search found, with its title and the side it was asked for, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub ids: Vec<i64>,
    pub title: String,
    pub direction: Option<BookingDirection>,
}

impl Named {
    /// What the "Aufstellung" is called.
    pub fn title(&self) -> String {
        match self {
            Named::Category(category) => category.name.clone(),
            Named::Party(party) => party.name.clone(),
            Named::Bookings(found) => found.title.clone(),
        }
    }

    /// The direction a category keeps, whatever its bookings hold, and the one a search was asked for. A party or a
    /// search of both sides counts on the side that holds more money.
    pub fn direction(&self) -> Option<BookingDirection> {
        match self {
            Named::Category(category) => Some(category.direction.into()),
            Named::Party(_) => None,
            Named::Bookings(found) => found.direction,
        }
    }

    /// The bookings it names in the range, as the filter of "Umsätze" finds them.
    pub fn filter(&self, range: &Range) -> Filter {
        let in_range = Filter {
            from: Some(range.from.clone()),
            to: Some(range.to.clone()),
            direction: self.direction(),
            ..Filter::default()
        };
        match self {
            Named::Category(category) => Filter {
                category: Some(category.id),
                ..in_range
            },
            Named::Party(party) => Filter {
                party: Some(PartyFilter::Of(party.id)),
                ..in_range
            },
            Named::Bookings(found) => Filter {
                bookings: Some(found.ids.clone()),
                ..in_range
            },
        }
    }
}

/// What a lookup over bookings named, found again by what it asked. None where it names nothing the archive holds.
pub fn named(conn: &Connection, asked: &Asked, range: &Range) -> rusqlite::Result<Option<Named>> {
    Ok(match asked.tool.as_str() {
        "kategorie" => match chosen_category(conn, asked.id)? {
            Some(category) => Some(Named::Category(category)),
            None => category_named(conn, asked, range)?.map(Named::Category),
        },
        "partei" => match chosen_party(conn, asked.id)? {
            Some(party) => Some(Named::Party(party)),
            None => party_named(conn, asked, range)?.map(Named::Party),
        },
        "buchungen" => searched(conn, asked)?.map(Named::Bookings),
        _ => None,
    })
}

/// The category a lookup chose, where it chose one the archive still holds.
fn chosen_category(conn: &Connection, id: Option<i64>) -> rusqlite::Result<Option<Category>> {
    let Some(id) = id else {
        return Ok(None);
    };
    conn.query_row(
        "SELECT id, name, direction FROM categories WHERE id = ?1",
        [id],
        |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                direction: Direction::from_code(&row.get::<_, String>(2)?),
            })
        },
    )
    .optional()
}

/// The party a lookup chose, where it chose one the archive still holds.
fn chosen_party(conn: &Connection, id: Option<i64>) -> rusqlite::Result<Option<Party>> {
    let Some(id) = id else {
        return Ok(None);
    };
    conn.query_row("SELECT id, name FROM parties WHERE id = ?1", [id], |row| {
        Ok(Party {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })
    .optional()
}

/// Of the categories with these ids, the one with the most bookings in the range, as an "Aufstellung" chooses.
pub fn most_booked_category(
    conn: &Connection,
    ids: &[i64],
    range: &Range,
) -> rusqlite::Result<Option<i64>> {
    most_booked(ids.iter().copied(), |id| {
        booked(conn, crate::evaluations::CATEGORY, *id, range)
    })
}

/// Of the parties with these ids, the one with the most bookings in the range, as an "Aufstellung" chooses.
pub fn most_booked_party(
    conn: &Connection,
    ids: &[i64],
    range: &Range,
) -> rusqlite::Result<Option<i64>> {
    most_booked(ids.iter().copied(), |id| {
        booked(conn, "b.party_id", *id, range)
    })
}

/// Exactly the bookings the answer found, the whole query as one text would find others. An answer kept before a
/// search could go without words has only its words.
fn searched(conn: &Connection, asked: &Asked) -> rusqlite::Result<Option<Found>> {
    let wanted = match &asked.wanted {
        Some(wanted) => wanted.clone(),
        None if words(Some(&asked.query)).is_empty() => return Ok(None),
        None => BookingsWanted::of_words(&asked.query, Span::of_asked(asked)),
    };
    let ids: Vec<i64> = bookings_found(conn, &wanted)?
        .iter()
        .map(|hit| hit.id)
        .collect();
    if ids.is_empty() {
        return Ok(None);
    }
    Ok(Some(Found {
        ids,
        title: wanted.title(conn)?,
        direction: wanted.direction,
    }))
}

/// The money of one month under a filter, moves left out. Spending is a positive amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthMoney {
    /// `YYYY-MM`.
    pub month: String,
    pub count: u32,
    pub income: i64,
    pub spending: i64,
}

/// A month of a course with its amount on the side the course counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthAmount {
    /// `YYYY-MM`.
    pub month: String,
    pub count: u32,
    pub cents: i64,
}

/// The course over the months with bookings: the sum, the mean per month from the first to the last, and where the
/// highest and the lowest month stand in `months`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Course {
    pub direction: Direction,
    /// The oldest first.
    pub months: Vec<MonthAmount>,
    pub sum: i64,
    pub mean: i64,
    pub highest: Option<usize>,
    pub lowest: Option<usize>,
}

/// The months a filter finds, the oldest first, each with its money.
pub fn months_of(conn: &Connection, filter: &Filter) -> rusqlite::Result<Vec<MonthMoney>> {
    let mut found = Vec::new();
    for month in months::newest(conn, filter, None, u32::MAX)?
        .into_iter()
        .rev()
    {
        let head = months::head(conn, filter, &month)?;
        found.push(MonthMoney {
            month,
            count: head.count,
            income: head.income,
            spending: head.spending,
        });
    }
    Ok(found)
}

/// The course of `months`, the "Aufstellung" and the lookup "verlauf" alike. `fixed` is the direction a category
/// keeps; without it the course counts on the side that holds more money. Money the other way lowers it, as
/// "Auswertungen" counts a refund (knowledge/decision-evaluations.md).
pub fn reckon(months: &[MonthMoney], fixed: Option<BookingDirection>) -> Course {
    let income: i64 = months.iter().map(|month| month.income).sum();
    let spending: i64 = months.iter().map(|month| month.spending).sum();
    let direction = match fixed {
        Some(BookingDirection::In) => Direction::In,
        Some(BookingDirection::Out | BookingDirection::Moves) => Direction::Out,
        None if income > spending => Direction::In,
        None => Direction::Out,
    };
    let mut amounts: Vec<MonthAmount> = months
        .iter()
        .map(|month| MonthAmount {
            month: month.month.clone(),
            count: month.count,
            cents: match direction {
                Direction::In => month.income - month.spending,
                Direction::Out => month.spending - month.income,
            },
        })
        .collect();
    amounts.sort_by(|a, b| a.month.cmp(&b.month));
    let sum: i64 = amounts.iter().map(|month| month.cents).sum();
    let between = match (amounts.first(), amounts.last()) {
        (Some(first), Some(last)) => months_between(&first.month, &last.month),
        _ => 1,
    };
    Course {
        direction,
        sum,
        mean: sum / between.max(1),
        highest: position_of(&amounts, |cents, best| cents >= best),
        lowest: position_of(&amounts, |cents, best| cents < best),
        months: amounts,
    }
}

/// The month that `better` keeps against the best so far, from the oldest on.
fn position_of(months: &[MonthAmount], better: impl Fn(i64, i64) -> bool) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (at, month) in months.iter().enumerate() {
        if best.is_none_or(|kept| better(month.cents, months[kept].cents)) {
            best = Some(at);
        }
    }
    best
}

/// How many months lie from the first to the last, both counted.
fn months_between(first: &str, last: &str) -> i64 {
    // A month comes from a stored day, so its year and its month are numbers.
    let number = |month: &str| {
        month
            .get(0..4)
            .and_then(|year| year.parse::<i64>().ok())
            .unwrap_or(0)
            * 12
            + month
                .get(5..7)
                .and_then(|at| at.parse::<i64>().ok())
                .unwrap_or(1)
    };
    number(last) - number(first) + 1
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
            ..Asked::default()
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
