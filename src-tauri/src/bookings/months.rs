//! The bookings a filter finds by month (`YYYY-MM`): which months hold some, the head of each, its spending by
//! category and the money of each day, every figure under the same filter.

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension};

use super::filter::{CONDITION, JOINED, values, values_and};
use super::{CATEGORY, Filter, MOVED};

/// The month of a booking, none for one that no longer exists.
pub fn month_of(conn: &Connection, booking: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT substr(day, 1, 7) FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get::<_, String>(0),
    )
    .optional()
}

/// The `count` newest months with bookings up to `up_to`, or the newest of all, newest first.
pub fn newest(
    conn: &Connection,
    filter: &Filter,
    up_to: Option<String>,
    count: u32,
) -> rusqlite::Result<Vec<String>> {
    conn.prepare(&format!(
        "SELECT DISTINCT substr(b.day, 1, 7) AS m {JOINED} WHERE {CONDITION} AND (?13 IS NULL OR substr(b.day, 1, 7) <= ?13) ORDER BY m DESC LIMIT ?14"
    ))?
    .query_map(
        rusqlite::params_from_iter(values_and(
            filter,
            [
                up_to.map_or(Value::Null, Value::Text),
                Value::Integer(i64::from(count)),
            ],
        )),
        |row| row.get(0),
    )?
    .collect()
}

/// How many bookings and how many months the filter finds in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub bookings: u32,
    pub months: u32,
}

pub fn found(conn: &Connection, filter: &Filter) -> rusqlite::Result<Found> {
    conn.query_row(
        &format!("SELECT count(*), count(DISTINCT substr(b.day, 1, 7)) {JOINED} WHERE {CONDITION}"),
        rusqlite::params_from_iter(values(filter)),
        |row| {
            Ok(Found {
                bookings: row.get(0)?,
                months: row.get(1)?,
            })
        },
    )
}

/// The next later month with bookings, none after the newest.
pub fn next_newer(
    conn: &Connection,
    filter: &Filter,
    month: &str,
) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        &format!("SELECT min(substr(b.day, 1, 7)) {JOINED} WHERE {CONDITION} AND substr(b.day, 1, 7) > ?13"),
        rusqlite::params_from_iter(values_and(filter, [Value::Text(month.to_owned())])),
        |row| row.get(0),
    )
}

/// The next earlier month with bookings, none before the oldest.
pub fn next_older(
    conn: &Connection,
    filter: &Filter,
    month: &str,
) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        &format!("SELECT max(substr(b.day, 1, 7)) {JOINED} WHERE {CONDITION} AND substr(b.day, 1, 7) < ?13"),
        rusqlite::params_from_iter(values_and(filter, [Value::Text(month.to_owned())])),
        |row| row.get(0),
    )
}

/// The bookings of a month and their money in and out, moves left out. Spending is a positive amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub count: u32,
    pub income: i64,
    pub spending: i64,
}

pub fn head(conn: &Connection, filter: &Filter, month: &str) -> rusqlite::Result<Head> {
    conn.query_row(
        &format!(
            "SELECT count(*),
                        coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT {MOVED} THEN b.amount_cents END), 0),
                        coalesce(-sum(CASE WHEN b.amount_cents < 0 AND NOT {MOVED} THEN b.amount_cents END), 0)
                     {JOINED} WHERE {CONDITION} AND substr(b.day, 1, 7) = ?13"
        ),
        rusqlite::params_from_iter(values_and(filter, [Value::Text(month.to_owned())])),
        |row| {
            Ok(Head {
                count: row.get(0)?,
                income: row.get(1)?,
                spending: row.get(2)?,
            })
        },
    )
}

/// What was spent in a category in a month, as a positive amount. No category has neither id nor name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spent {
    pub category: Option<i64>,
    pub name: Option<String>,
    pub cents: i64,
}

/// The largest first, moves left out.
pub fn spent_by_category(
    conn: &Connection,
    filter: &Filter,
    month: &str,
) -> rusqlite::Result<Vec<Spent>> {
    conn.prepare(&format!(
        "SELECT {CATEGORY}, c.name, -sum(b.amount_cents) {JOINED}
                 WHERE {CONDITION} AND substr(b.day, 1, 7) = ?13 AND b.amount_cents < 0 AND NOT {MOVED}
                 GROUP BY 1 ORDER BY 3 DESC, 2"
    ))?
    .query_map(
        rusqlite::params_from_iter(values_and(filter, [Value::Text(month.to_owned())])),
        |row| {
            Ok(Spent {
                category: row.get(0)?,
                name: row.get(1)?,
                cents: row.get(2)?,
            })
        },
    )?
    .collect()
}

/// The money in and out of a day, moves left out. Spending is a positive amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayMoney {
    /// ISO day.
    pub day: String,
    pub income: i64,
    pub spending: i64,
}

/// Every day with bookings from the first day of `oldest` to the last of `newest`, oldest first.
pub fn days(
    conn: &Connection,
    filter: &Filter,
    oldest: &str,
    newest: &str,
) -> rusqlite::Result<Vec<DayMoney>> {
    conn.prepare(&format!(
        "SELECT b.day,
                    coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT {MOVED} THEN b.amount_cents END), 0),
                    coalesce(-sum(CASE WHEN b.amount_cents < 0 AND NOT {MOVED} THEN b.amount_cents END), 0)
                 {JOINED} WHERE {CONDITION} AND substr(b.day, 1, 7) >= ?13 AND substr(b.day, 1, 7) <= ?14
                 GROUP BY b.day ORDER BY b.day"
    ))?
    .query_map(
        rusqlite::params_from_iter(values_and(
            filter,
            [Value::Text(oldest.to_owned()), Value::Text(newest.to_owned())],
        )),
        |row| {
            Ok(DayMoney {
                day: row.get(0)?,
                income: row.get(1)?,
                spending: row.get(2)?,
            })
        },
    )?
    .collect()
}
