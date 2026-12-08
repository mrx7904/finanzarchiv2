//! "Umsätze" by month: for the months the view shows, the bookings of each with its head (count, income, spending,
//! what is left and the spending by category) and the money of each day, every figure under the filter of the page.
//! The window sums nothing: a head is the sum of its rows here, and the days sum to the months.

use serde::Serialize;
use specta::Type;

use super::filter::BookingFilter;
use super::page::{BookingRow, every_row};
use crate::bookings::{Filter, months};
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
    let found = filter.core();
    let up_to = match filter.around {
        Some(booking) => months::month_of(conn, i64::from(booking))
            .map_err(database)?
            .or(anchor),
        None => anchor,
    };
    let shown =
        months::newest(conn, &found, up_to, count.clamp(1, MAX_MONTHS)).map_err(database)?;
    let in_all = months::found(conn, &found).map_err(database)?;
    let newer = match shown.first() {
        Some(newest) => months::next_newer(conn, &found, newest).map_err(database)?,
        None => None,
    };
    let older = match shown.last() {
        Some(oldest) => months::next_older(conn, &found, oldest).map_err(database)?,
        None => None,
    };
    let columns = shown
        .iter()
        .map(|month| month_column(conn, filter, month))
        .collect::<Result<_, CommandError>>()?;
    let days = match (shown.last(), shown.first()) {
        (Some(oldest), Some(newest)) => days_between(conn, &found, oldest, newest)?,
        _ => Vec::new(),
    };
    Ok(BookingMonths {
        months: columns,
        days,
        newer,
        older,
        total: in_all.bookings,
        months_with_hits: in_all.months,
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

fn month_column(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
    month: &str,
) -> Result<MonthColumn, CommandError> {
    let found = filter.core();
    let head = months::head(conn, &found, month).map_err(database)?;
    let shares = shares_of(conn, &found, month, head.spending)?;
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

fn shares_of(
    conn: &rusqlite::Connection,
    filter: &Filter,
    month: &str,
    spending: i64,
) -> Result<Vec<MonthShare>, CommandError> {
    months::spent_by_category(conn, filter, month)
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
    filter: &Filter,
    oldest: &str,
    newest: &str,
) -> Result<Vec<DayMoney>, CommandError> {
    months::days(conn, filter, oldest, newest)
        .map_err(database)?
        .into_iter()
        .map(|day| {
            Ok(DayMoney {
                day: day.day,
                income: cents(day.income)?,
                spending: cents(day.spending)?,
            })
        })
        .collect()
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}
