//! The "Aufstellung" of an answer of the chat: what a lookup over bookings worked out, made by the core from the
//! bookings themselves whenever it is opened, never by the model. Its title, period, count and sum, the mean per month,
//! the highest and the lowest month, each month with its count, share and amount, and the bookings by month, with the
//! filter of "Umsätze" that gives exactly these bookings.

use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use super::CommandError;
use super::money::months::{MonthColumn, booking_months, month_word};
use super::money::page::MAX_PAGE_ROWS;
use super::money::{BookingFilter, BookingParty, CATEGORY};
use crate::chat::{Asked, contains_all, words};
use crate::directions::{BookingDirection, Direction};
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownMonth {
    /// `YYYY-MM`.
    pub month: String,
    pub count: u32,
    pub cents: i32,
    pub text: String,
    /// Its share of the sum in tenths of a percent.
    pub share: u32,
    pub bookings: Vec<u32>,
}

/// The filter of "Umsätze" that opens the bookings of an "Aufstellung".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownJump {
    pub from: String,
    pub to: String,
    pub category: Option<u32>,
    pub party: Option<u32>,
    pub text: Option<String>,
    pub direction: Direction,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    pub title: String,
    pub period: String,
    pub direction: Direction,
    pub count: u32,
    pub sum: i32,
    pub sum_text: String,
    pub mean_text: String,
    pub highest: Option<String>,
    pub lowest: Option<String>,
    pub months: Vec<BreakdownMonth>,
    pub jump: BreakdownJump,
    /// When the archive changed since it was first made: "Seit dem 03.11.2026 hat sich das Archiv geändert".
    pub changed: Option<String>,
}

const MONTHS_OF_A_CALL: u32 = 12;

/// A search over every year asks for the months before those of a call this often at most.
const MAX_CALLS_BACK: u32 = 20;

const TENTHS_OF_A_PERCENT_OF_THE_WHOLE: i64 = 1000;

const ISO_DAY_LETTERS: usize = 10;

/// The "Aufstellung" of what a lookup asked, or none when the lookup names nothing the archive holds.
pub fn of(conn: &Connection, asked: &Asked) -> Result<Option<Breakdown>, CommandError> {
    let range = Range::of(asked);
    let Some(looked_up) = looked_up(conn, asked, &range)? else {
        return Ok(None);
    };
    let filter = looked_up.filter;
    let found = months_found(conn, &filter, &range, asked.year.is_none())?;
    if found.is_empty() {
        return Ok(None);
    }
    let direction = direction_of(&filter, &found);
    let amount_of = |month: &MonthColumn| {
        let (income, spending) = (i64::from(month.income), i64::from(month.spending));
        if direction == Direction::In {
            income - spending
        } else {
            spending - income
        }
    };
    let sum: i64 = found.iter().map(amount_of).sum();
    let mut months: Vec<BreakdownMonth> = found
        .iter()
        .map(|month| breakdown_month(month, amount_of(month), sum))
        .collect::<Result<_, CommandError>>()?;
    months.sort_by(|a, b| a.month.cmp(&b.month));
    let (first, last) = (month_at(months.first()), month_at(months.last()));
    let mean = sum / months_between(&first, &last).max(1);
    let count = months.iter().map(|month| month.count).sum();
    let sum32 = i32::try_from(sum).map_err(|_| CommandError::internal())?;
    Ok(Some(Breakdown {
        title: match asked.year {
            Some(year) => format!("{} {year}", looked_up.title),
            None => looked_up.title,
        },
        period: period_text(&first, &last),
        direction,
        count,
        sum: sum32,
        sum_text: Cents::new(sum).to_string(),
        mean_text: Cents::new(mean).to_string(),
        highest: months
            .iter()
            .max_by_key(|month| month.cents)
            .map(month_with_amount),
        lowest: months
            .iter()
            .min_by_key(|month| month.cents)
            .map(month_with_amount),
        months,
        jump: BreakdownJump {
            from: range.from,
            to: range.to,
            category: filter.category,
            party: filter.party.and_then(BookingParty::id),
            text: filter.text,
            direction,
        },
        changed: changed_since(asked, sum),
    }))
}

/// The first and the last day a lookup reaches, as ISO days.
struct Range {
    from: String,
    to: String,
}

impl Range {
    fn of(asked: &Asked) -> Self {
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

/// The filter of "Umsätze" that finds what a lookup named, and what it is called.
struct LookedUp {
    filter: BookingFilter,
    title: String,
}

fn looked_up(
    conn: &Connection,
    asked: &Asked,
    range: &Range,
) -> Result<Option<LookedUp>, CommandError> {
    let in_range = BookingFilter {
        account: None,
        from: Some(range.from.clone()),
        to: Some(range.to.clone()),
        category: None,
        text: None,
        offset: 0,
        limit: MAX_PAGE_ROWS,
        around: None,
        direction: None,
        without_category: None,
        party: None,
        bookings: None,
        document: None,
        except_categories: None,
    };
    match asked.tool.as_str() {
        "kategorie" => category_asked(conn, asked, range, in_range),
        "partei" => party_asked(conn, asked, range, in_range),
        "buchungen" if !asked.query.trim().is_empty() => bookings_asked(conn, asked, in_range),
        _ => Ok(None),
    }
}

fn category_asked(
    conn: &Connection,
    asked: &Asked,
    range: &Range,
    in_range: BookingFilter,
) -> Result<Option<LookedUp>, CommandError> {
    struct Category {
        id: i64,
        name: String,
        direction: Direction,
    }
    let wanted = words(Some(&asked.query));
    let categories = conn
        .prepare("SELECT id, name, direction FROM categories ORDER BY position, id")
        .map_err(database)?
        .query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                direction: Direction::from_code(&row.get::<_, String>(2)?),
            })
        })
        .map_err(database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(database)?;
    let found = most_booked(
        categories
            .into_iter()
            .filter(|category| !wanted.is_empty() && contains_all(&category.name, &wanted)),
        |category| booked(conn, CATEGORY, category.id, range),
    )?;
    Ok(found.map(|category| LookedUp {
        filter: BookingFilter {
            // An id of the archive fits the type.
            category: u32::try_from(category.id).ok(),
            direction: Some(category.direction.into()),
            ..in_range
        },
        title: category.name,
    }))
}

fn party_asked(
    conn: &Connection,
    asked: &Asked,
    range: &Range,
    in_range: BookingFilter,
) -> Result<Option<LookedUp>, CommandError> {
    let wanted = words(Some(&asked.query));
    let parties = conn
        .prepare("SELECT id, name FROM parties ORDER BY id")
        .map_err(database)?
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(database)?;
    let found = most_booked(
        parties
            .into_iter()
            .filter(|(_, name)| !wanted.is_empty() && contains_all(name, &wanted)),
        |(id, _)| booked(conn, "b.party_id", *id, range),
    )?;
    Ok(found.map(|(id, name)| LookedUp {
        filter: BookingFilter {
            // An id of the archive fits the type.
            party: u32::try_from(id).ok().map(BookingParty::Of),
            ..in_range
        },
        title: name,
    }))
}

/// Exactly the bookings the answer found: the whole query as one text would find others.
fn bookings_asked(
    conn: &Connection,
    asked: &Asked,
    in_range: BookingFilter,
) -> Result<Option<LookedUp>, CommandError> {
    let hits = crate::chat::booking_hits(conn, Some(&asked.query), asked.year, asked.month)
        .map_err(database)?;
    if hits.is_empty() {
        return Ok(None);
    }
    Ok(Some(LookedUp {
        filter: BookingFilter {
            bookings: Some(
                hits.iter()
                    .filter_map(|hit| u32::try_from(hit.id).ok())
                    .collect(),
            ),
            ..in_range
        },
        title: format!("„{}“", asked.query.trim()),
    }))
}

/// How many bookings of the range a category or a party has, so of several that match the words the one with
/// bookings is taken. `column` is one of two fixed expressions of this file.
/// Of the matches, the one with the most bookings, the last of equals.
fn most_booked<T>(
    matches: impl Iterator<Item = T>,
    booked: impl Fn(&T) -> Result<i64, CommandError>,
) -> Result<Option<T>, CommandError> {
    let mut most: Option<(i64, T)> = None;
    for one in matches {
        let count = booked(&one)?;
        if most.as_ref().is_none_or(|(highest, _)| count >= *highest) {
            most = Some((count, one));
        }
    }
    Ok(most.map(|(_, one)| one))
}

fn booked(conn: &Connection, column: &str, id: i64, range: &Range) -> Result<i64, CommandError> {
    conn.query_row(
        &format!("SELECT count(*) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE {column} = ?1 AND b.day >= ?2 AND b.day <= ?3 AND b.replaced_by IS NULL"),
        rusqlite::params![id, range.from, range.to],
        |row| row.get(0),
    )
    .map_err(database)
}

/// The months with bookings, the newest first. A search over every year holds more than the months a call gives: the
/// older ones are fetched too, so the "Aufstellung" sums what the answer summed.
fn months_found(
    conn: &Connection,
    filter: &BookingFilter,
    range: &Range,
    of_every_year: bool,
) -> Result<Vec<MonthColumn>, CommandError> {
    let last_month = range.to.get(0..7).map(str::to_owned);
    let newest = booking_months(conn, filter, last_month, MONTHS_OF_A_CALL)?;
    let mut months = newest.months;
    if of_every_year {
        let mut older = newest.older;
        for _ in 0..MAX_CALLS_BACK {
            let Some(anchor) = older.take() else { break };
            let more = booking_months(conn, filter, Some(anchor), MONTHS_OF_A_CALL)?;
            older = more.older;
            months.extend(more.months);
        }
    }
    Ok(months)
}

/// A party or a search counts on the side that holds more money, a category on its own; money the other way lowers
/// it, as "Auswertungen" counts a refund (knowledge/decision-evaluations.md).
fn direction_of(filter: &BookingFilter, months: &[MonthColumn]) -> Direction {
    let income: i64 = months.iter().map(|month| i64::from(month.income)).sum();
    let spending: i64 = months.iter().map(|month| i64::from(month.spending)).sum();
    match filter.direction {
        Some(BookingDirection::In) => Direction::In,
        Some(BookingDirection::Out | BookingDirection::Moves) => Direction::Out,
        None if income > spending => Direction::In,
        None => Direction::Out,
    }
}

fn breakdown_month(
    month: &MonthColumn,
    cents: i64,
    sum: i64,
) -> Result<BreakdownMonth, CommandError> {
    Ok(BreakdownMonth {
        month: month.month.clone(),
        count: month.count,
        cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
        text: Cents::new(cents).to_string(),
        share: if sum == 0 {
            0
        } else {
            // A month against the sum of its side is below zero: its share shows as 0.
            u32::try_from((cents * TENTHS_OF_A_PERCENT_OF_THE_WHOLE + sum / 2) / sum).unwrap_or(0)
        },
        bookings: month.rows.iter().map(|row| row.id).collect(),
    })
}

fn month_at(end: Option<&BreakdownMonth>) -> String {
    end.map(|month| month.month.clone()).unwrap_or_default()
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

fn month_with_amount(month: &BreakdownMonth) -> String {
    format!("{} mit {}", month_title(&month.month), month.text)
}

fn period_text(first: &str, last: &str) -> String {
    if first == last {
        month_title(first)
    } else {
        format!("{} bis {}", month_title(first), month_title(last))
    }
}

/// "Januar 2026" of `YYYY-MM`.
fn month_title(month: &str) -> String {
    format!("{} {}", month_word(month), month.get(0..4).unwrap_or(""))
}

/// Told when the sum is another than on the day the "Aufstellung" was first made.
fn changed_since(asked: &Asked, sum: i64) -> Option<String> {
    asked.sum_then.filter(|then| *then != sum).map(|_| {
        format!(
            "Seit dem {} hat sich das Archiv geändert",
            asked
                .made_at
                .get(0..ISO_DAY_LETTERS)
                .map(|day| day.split('-').rev().collect::<Vec<_>>().join("."))
                .unwrap_or_default()
        )
    })
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

#[cfg(test)]
mod tests;
