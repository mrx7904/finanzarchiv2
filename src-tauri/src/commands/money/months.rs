//! "Umsätze" by month (#87): for the months the view shows, the bookings of each with its head (count, income, spending,
//! what is left and the spending by category) and the money of each day, every figure under the filter of #64. The
//! window sums nothing: a head is the sum of its rows here, and the days sum to the months.

use serde::Serialize;
use specta::Type;

use super::{
    BookingFilter, BookingRow, FILTER_CONDITION, FILTER_JOINED, bookings_page, filter_values,
};
use crate::commands::CommandError;
use crate::money::Cents;
use rusqlite::OptionalExtension;
use rusqlite::types::Value;

/// The spending of one category in a month, the one without a category with `id` null.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonthShare {
    pub id: Option<u32>,
    pub name: String,
    pub cents: i32,
}

/// A month of "Umsätze": its head and its rows, newest first.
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

/// The money of one day, moves left out.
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

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}

/// Not a move between own accounts.
const NO_MOVE: &str = "NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)";

fn with(values: &[Value], extra: impl IntoIterator<Item = Value>) -> Vec<Value> {
    values.iter().cloned().chain(extra).collect()
}

/// The `count` newest months with bookings up to `anchor` (`YYYY-MM`), or up to the month of the booking of
/// `filter.around`, or the newest of all.
pub fn booking_months(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
    anchor: Option<String>,
    count: u32,
) -> Result<BookingMonths, CommandError> {
    let values = filter_values(filter);
    let anchor = match filter.around {
        Some(booking) => conn
            .query_row(
                "SELECT substr(day, 1, 7) FROM bookings WHERE id = ?1",
                [booking],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(database)?
            .or(anchor),
        None => anchor,
    };
    let anchor_value = anchor.clone().map_or(Value::Null, Value::Text);
    let months: Vec<String> = conn
        .prepare(&format!(
            "SELECT DISTINCT substr(b.day, 1, 7) AS m {FILTER_JOINED} WHERE {FILTER_CONDITION} AND (?13 IS NULL OR substr(b.day, 1, 7) <= ?13) ORDER BY m DESC LIMIT ?14"
        ))
        .map_err(database)?
        .query_map(rusqlite::params_from_iter(with(&values, [anchor_value, Value::Integer(i64::from(count.clamp(1, 12)))])), |row| row.get(0))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    let (total, months_with_hits): (u32, u32) = conn
        .query_row(&format!("SELECT count(*), count(DISTINCT substr(b.day, 1, 7)) {FILTER_JOINED} WHERE {FILTER_CONDITION}"), rusqlite::params_from_iter(values.iter()), |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(database)?;
    let next = |sql: &str, month: &str| -> Result<Option<String>, CommandError> {
        conn.query_row(&format!("SELECT {sql}(substr(b.day, 1, 7)) {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) {} ?13", if sql == "min" { ">" } else { "<" }), rusqlite::params_from_iter(with(&values, [Value::Text(month.to_owned())])), |row| row.get(0))
            .map_err(database)
    };
    let newer = match months.first() {
        Some(first) => next("min", first)?,
        None => None,
    };
    let older = match months.last() {
        Some(last) => next("max", last)?,
        None => None,
    };

    let mut columns = Vec::new();
    for month in &months {
        let month_value = || Value::Text(month.clone());
        let (count, income, spending): (u32, i64, i64) = conn
            .query_row(
                &format!(
                    "SELECT count(*),
                        coalesce(sum(CASE WHEN b.amount_cents > 0 AND {NO_MOVE} THEN b.amount_cents END), 0),
                        coalesce(-sum(CASE WHEN b.amount_cents < 0 AND {NO_MOVE} THEN b.amount_cents END), 0)
                     {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) = ?13"
                ),
                rusqlite::params_from_iter(with(&values, [month_value()])),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(database)?;
        let shares = conn
            .prepare(&format!(
                "SELECT iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)), c.name, -sum(b.amount_cents) {FILTER_JOINED}
                 WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) = ?13 AND b.amount_cents < 0 AND {NO_MOVE}
                 GROUP BY 1 ORDER BY 3 DESC, 2"
            ))
            .map_err(database)?
            .query_map(rusqlite::params_from_iter(with(&values, [month_value()])), |row| {
                Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, i64>(2)?))
            })
            .map_err(database)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(database)?
            .into_iter()
            .map(|(id, name, sum)| {
                Ok(MonthShare { id: id.map(|id| u32::try_from(id).map_err(|_| CommandError::internal())).transpose()?, name: name.unwrap_or_else(|| "Ohne Kategorie".to_owned()), cents: cents(sum)? })
            })
            .collect::<Result<Vec<_>, CommandError>>()?;
        // The rows of the month: the filter's own range narrowed to the month, page by page.
        let first = format!("{month}-01");
        let last = format!("{month}-31");
        let from = filter
            .from
            .clone()
            .map_or(first.clone(), |from| from.max(first));
        let to = filter.to.clone().map_or(last.clone(), |to| to.min(last));
        let mut rows = Vec::new();
        loop {
            let page = bookings_page(
                conn,
                &BookingFilter {
                    from: Some(from.clone()),
                    to: Some(to.clone()),
                    offset: u32::try_from(rows.len()).unwrap_or(u32::MAX),
                    limit: 500,
                    around: None,
                    ..filter.clone()
                },
            )?;
            let done = page.rows.len() < 500;
            rows.extend(page.rows);
            if done {
                break;
            }
        }
        let year: i32 = month
            .get(0..4)
            .and_then(|year| year.parse().ok())
            .unwrap_or(0);
        let at: usize = month.get(5..7).and_then(|at| at.parse().ok()).unwrap_or(1);
        columns.push(MonthColumn {
            month: month.clone(),
            title: format!(
                "{} {year}",
                crate::recurring::MONTHS
                    .get(at.saturating_sub(1))
                    .copied()
                    .unwrap_or("")
            ),
            count,
            income: cents(income)?,
            spending: cents(spending)?,
            income_text: format!("+{}", Cents::new(income)),
            spending_text: Cents::new(spending).to_string(),
            left_text: {
                let left = income - spending;
                if left >= 0 {
                    format!("+{}", Cents::new(left))
                } else {
                    Cents::new(left).to_string()
                }
            },
            shares,
            rows,
        });
    }

    let days = match (months.last(), months.first()) {
        (Some(oldest), Some(newest)) => conn
            .prepare(&format!(
                "SELECT b.day,
                    coalesce(sum(CASE WHEN b.amount_cents > 0 AND {NO_MOVE} THEN b.amount_cents END), 0),
                    coalesce(-sum(CASE WHEN b.amount_cents < 0 AND {NO_MOVE} THEN b.amount_cents END), 0)
                 {FILTER_JOINED} WHERE {FILTER_CONDITION} AND substr(b.day, 1, 7) >= ?13 AND substr(b.day, 1, 7) <= ?14
                 GROUP BY b.day ORDER BY b.day"
            ))
            .map_err(database)?
            .query_map(rusqlite::params_from_iter(with(&values, [Value::Text(oldest.clone()), Value::Text(newest.clone())])), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?))
            })
            .map_err(database)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(database)?
            .into_iter()
            .map(|(day, income, spending)| Ok(DayMoney { day, income: cents(income)?, spending: cents(spending)? }))
            .collect::<Result<Vec<_>, CommandError>>()?,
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
