//! "Umsätze" by month: for the months the view shows, the bookings of each with its head (count, income, spending,
//! what is left and the spending by category) and the money of each day, every figure under the filter of the page.
//! The window sums nothing: a head is the sum of its rows here, and the days sum to the months.

use rusqlite::OptionalExtension;
use rusqlite::types::Value;
use serde::Serialize;
use specta::Type;

use super::filter::{BookingFilter, FILTER_CONDITION, FILTER_JOINED, filter_values};
use super::page::{BookingRow, every_row};
use super::{CATEGORY, MOVED};
use crate::commands::CommandError;
use crate::money::Cents;

/// The spending of one category in a month, the one without a category with `id` null.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonthShare {
    pub id: Option<u32>,
    pub name: String,
    pub cents: i32,
    /// Of the spending of the month, in whole percent; none without spending.
    pub percent: Option<i32>,
}

/// Its rows newest first.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonthColumn {
    /// `YYYY-MM`.
    pub month: String,
    pub title: String,
    pub count: u32,
    /// Money in and out, moves left out, as whole cents and as text.
    pub income: i32,
    pub spending: i32,
    pub income_text: String,
    pub spending_text: String,
    pub left_text: String,
    pub shares: Vec<MonthShare>,
    pub rows: Vec<BookingRow>,
}

/// Moves left out.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DayMoney {
    pub day: String,
    pub income: i32,
    pub spending: i32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingMonths {
    pub months: Vec<MonthColumn>,
    pub days: Vec<DayMoney>,
    /// The next later month with bookings, for "Später", and the next earlier one, for "Früher".
    pub newer: Option<String>,
    pub older: Option<String>,
    /// How many bookings and how many months the filter finds in all, for the line of counts.
    pub total: u32,
    pub months_with_hits: u32,
}

const MAX_MONTHS: u32 = 12;

/// The `count` newest months with bookings up to `anchor` (`YYYY-MM`), or up to the month of the booking of
/// `filter.around`, or the newest of all.
pub fn booking_months(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
    anchor: Option<String>,
    count: u32,
) -> Result<BookingMonths, CommandError> {
    let values = filter_values(filter);
    let up_to = match filter.around {
        Some(booking) => month_of(conn, booking)?.or(anchor),
        None => anchor,
    };
    let months = newest_months(conn, &values, up_to, count)?;
    let (total, months_with_hits) = found_in_all(conn, &values)?;
    let newer = match months.first() {
        Some(newest) => next_newer(conn, &values, newest)?,
        None => None,
    };
    let older = match months.last() {
        Some(oldest) => next_older(conn, &values, oldest)?,
        None => None,
    };
    let columns = months
        .iter()
        .map(|month| month_column(conn, filter, &values, month))
        .collect::<Result<_, CommandError>>()?;
    let days = match (months.last(), months.first()) {
        (Some(oldest), Some(newest)) => days_between(conn, &values, oldest, newest)?,
        _ => Vec::new(),
    };
    Ok(BookingMonths {
        months: columns,
        days,
        newer,
        older,
        total,
        months_with_hits,
    })
}

/// The German name of the month of `YYYY-MM`.
pub(crate) fn month_word(month: &str) -> &'static str {
    // A month comes from a stored day. One that is none reads as January.
    let at: usize = month.get(5..7).and_then(|at| at.parse().ok()).unwrap_or(1);
    crate::recurring::MONTHS
        .get(at.saturating_sub(1))
        .copied()
        .unwrap_or("")
}

fn month_of(conn: &rusqlite::Connection, booking: u32) -> Result<Option<String>, CommandError> {
    conn.query_row(
        "SELECT substr(day, 1, 7) FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(database)
}

fn newest_months(
    conn: &rusqlite::Connection,
    values: &[Value],
    up_to: Option<String>,
    count: u32,
) -> Result<Vec<String>, CommandError> {
    conn.prepare(&format!(
        "SELECT DISTINCT substr(b.day, 1, 7) AS m {FILTER_JOINED} WHERE {FILTER_CONDITION} AND (?13 IS NULL OR substr(b.day, 1, 7) <= ?13) ORDER BY m DESC LIMIT ?14"
    ))
    .map_err(database)?
    .query_map(
        rusqlite::params_from_iter(with_more(
            values,
            [
                up_to.map_or(Value::Null, Value::Text),
                Value::Integer(i64::from(count.clamp(1, MAX_MONTHS))),
            ],
        )),
        |row| row.get(0),
    )
    .map_err(database)?
    .collect::<rusqlite::Result<_>>()
    .map_err(database)
}

fn found_in_all(conn: &rusqlite::Connection, values: &[Value]) -> Result<(u32, u32), CommandError> {
    conn.query_row(
        &format!("SELECT count(*), count(DISTINCT substr(b.day, 1, 7)) {FILTER_JOINED} WHERE {FILTER_CONDITION}"),
        rusqlite::params_from_iter(values.iter()),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .map_err(database)
}

fn next_newer(
    conn: &rusqlite::Connection,
    values: &[Value],
    month: &str,
) -> Result<Option<String>, CommandError> {
    conn.query_row(
        &format!("SELECT min(substr(b.day, 1, 7)) {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) > ?13"),
        rusqlite::params_from_iter(with_more(values, [Value::Text(month.to_owned())])),
        |row| row.get(0),
    )
    .map_err(database)
}

fn next_older(
    conn: &rusqlite::Connection,
    values: &[Value],
    month: &str,
) -> Result<Option<String>, CommandError> {
    conn.query_row(
        &format!("SELECT max(substr(b.day, 1, 7)) {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) < ?13"),
        rusqlite::params_from_iter(with_more(values, [Value::Text(month.to_owned())])),
        |row| row.get(0),
    )
    .map_err(database)
}

fn month_column(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
    values: &[Value],
    month: &str,
) -> Result<MonthColumn, CommandError> {
    let head = head_of(conn, values, month)?;
    let shares = shares_of(conn, values, month, head.spending)?;
    let rows = rows_of(conn, filter, month)?;
    let left = head.income - head.spending;
    // A month comes from a stored day, so its year is a number.
    let year: i32 = month
        .get(0..4)
        .and_then(|year| year.parse().ok())
        .unwrap_or(0);
    Ok(MonthColumn {
        month: month.to_owned(),
        title: format!("{} {year}", month_word(month)),
        count: head.count,
        income: cents(head.income)?,
        spending: cents(head.spending)?,
        income_text: format!("+{}", Cents::new(head.income)),
        spending_text: Cents::new(head.spending).to_string(),
        left_text: if left >= 0 {
            format!("+{}", Cents::new(left))
        } else {
            Cents::new(left).to_string()
        },
        shares,
        rows,
    })
}

struct Head {
    count: u32,
    income: i64,
    spending: i64,
}

fn head_of(
    conn: &rusqlite::Connection,
    values: &[Value],
    month: &str,
) -> Result<Head, CommandError> {
    conn.query_row(
        &format!(
            "SELECT count(*),
                        coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT {MOVED} THEN b.amount_cents END), 0),
                        coalesce(-sum(CASE WHEN b.amount_cents < 0 AND NOT {MOVED} THEN b.amount_cents END), 0)
                     {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) = ?13"
        ),
        rusqlite::params_from_iter(with_more(values, [Value::Text(month.to_owned())])),
        |row| {
            Ok(Head {
                count: row.get(0)?,
                income: row.get(1)?,
                spending: row.get(2)?,
            })
        },
    )
    .map_err(database)
}

fn shares_of(
    conn: &rusqlite::Connection,
    values: &[Value],
    month: &str,
    spending: i64,
) -> Result<Vec<MonthShare>, CommandError> {
    struct Spent {
        category: Option<i64>,
        name: Option<String>,
        cents: i64,
    }
    conn.prepare(&format!(
        "SELECT {CATEGORY}, c.name, -sum(b.amount_cents) {FILTER_JOINED}
                 WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) = ?13 AND b.amount_cents < 0 AND NOT {MOVED}
                 GROUP BY 1 ORDER BY 3 DESC, 2"
    ))
    .map_err(database)?
    .query_map(
        rusqlite::params_from_iter(with_more(values, [Value::Text(month.to_owned())])),
        |row| {
            Ok(Spent {
                category: row.get(0)?,
                name: row.get(1)?,
                cents: row.get(2)?,
            })
        },
    )
    .map_err(database)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(database)?
    .into_iter()
    .map(|spent| {
        Ok(MonthShare {
            id: spent
                .category
                .map(|id| u32::try_from(id).map_err(|_| CommandError::internal()))
                .transpose()?,
            name: spent.name.unwrap_or_else(|| "Ohne Kategorie".to_owned()),
            cents: cents(spent.cents)?,
            percent: crate::shares::percent(spent.cents, spending)
                .map(cents)
                .transpose()?,
        })
    })
    .collect()
}

/// The filter's own range narrowed to the month.
fn rows_of(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
    month: &str,
) -> Result<Vec<BookingRow>, CommandError> {
    let first = format!("{month}-01");
    // No month has a later day, and days are compared as text.
    let last = format!("{month}-31");
    let from = filter
        .from
        .clone()
        .map_or(first.clone(), |from| from.max(first));
    let to = filter.to.clone().map_or(last.clone(), |to| to.min(last));
    every_row(
        conn,
        &BookingFilter {
            from: Some(from),
            to: Some(to),
            ..filter.clone()
        },
    )
}

fn days_between(
    conn: &rusqlite::Connection,
    values: &[Value],
    oldest: &str,
    newest: &str,
) -> Result<Vec<DayMoney>, CommandError> {
    conn.prepare(&format!(
        "SELECT b.day,
                    coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT {MOVED} THEN b.amount_cents END), 0),
                    coalesce(-sum(CASE WHEN b.amount_cents < 0 AND NOT {MOVED} THEN b.amount_cents END), 0)
                 {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) >= ?13 AND substr(b.day, 1, 7) <= ?14
                 GROUP BY b.day ORDER BY b.day"
    ))
    .map_err(database)?
    .query_map(
        rusqlite::params_from_iter(with_more(
            values,
            [Value::Text(oldest.to_owned()), Value::Text(newest.to_owned())],
        )),
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        },
    )
    .map_err(database)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(database)?
    .into_iter()
    .map(|(day, income, spending)| {
        Ok(DayMoney {
            day,
            income: cents(income)?,
            spending: cents(spending)?,
        })
    })
    .collect()
}

fn with_more(values: &[Value], more: impl IntoIterator<Item = Value>) -> Vec<Value> {
    values.iter().cloned().chain(more).collect()
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}
