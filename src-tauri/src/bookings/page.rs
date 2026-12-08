//! The bookings a filter finds, newest first, each with its documents and its move.

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension};

use super::filter::{CONDITION, JOINED, values, values_and};
use super::{CATEGORY, Filter, MOVED, OTHER_HALF};

/// Money in and out of the bookings found, moves left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub count: u32,
    pub income: i64,
    pub spending: i64,
}

pub fn totals(conn: &Connection, filter: &Filter) -> rusqlite::Result<Totals> {
    conn.query_row(
        &format!(
            "SELECT count(*),
                        coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT {MOVED} THEN b.amount_cents END), 0),
                        coalesce(sum(CASE WHEN b.amount_cents < 0 AND NOT {MOVED} THEN b.amount_cents END), 0)
                     {JOINED} WHERE {CONDITION}"
        ),
        rusqlite::params_from_iter(values(filter)),
        |row| {
            Ok(Totals {
                count: row.get(0)?,
                income: row.get(1)?,
                spending: row.get(2)?,
            })
        },
    )
}

/// How many bookings the filter finds before `booking`, newest first. `None` when it leaves the booking out or the
/// booking no longer exists.
pub fn newer_than(
    conn: &Connection,
    filter: &Filter,
    booking: i64,
) -> rusqlite::Result<Option<u32>> {
    let found: Option<(String, i64)> = conn
        .query_row(
            &format!("SELECT b.day, b.id {JOINED} WHERE {CONDITION} AND b.id = ?13"),
            rusqlite::params_from_iter(values_and(filter, [Value::Integer(booking)])),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((day, id)) = found else {
        return Ok(None);
    };
    conn.query_row(
        &format!("SELECT count(*) {JOINED} WHERE {CONDITION} AND (b.day > ?13 OR (b.day = ?13 AND b.id > ?14))"),
        rusqlite::params_from_iter(values_and(filter, [Value::Text(day), Value::Integer(id)])),
        |row| row.get(0),
    )
    .map(Some)
}

/// A booking as a row of the list holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: i64,
    pub account: String,
    pub day: String,
    pub party: Option<String>,
    pub other_side: Option<String>,
    pub purpose: String,
    pub kind: String,
    pub cents: i64,
    pub own_category: Option<i64>,
    /// None where the owner said the booking has no category.
    pub party_category: Option<i64>,
    /// The document of the statement it was read from.
    pub statement: Option<i64>,
    pub page: Option<i64>,
}

/// Newest first, `limit` bookings from the `offset`th on.
pub fn listed(
    conn: &Connection,
    filter: &Filter,
    limit: u32,
    offset: u32,
) -> rusqlite::Result<Vec<Listed>> {
    conn.prepare(&format!(
        "SELECT b.id, a.name, b.day, p.name, b.other_side, b.purpose, b.kind, b.amount_cents, b.category_id, iif(b.no_category, NULL, p.category_id), s.document_id, b.page
                 FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
                 LEFT JOIN categories c ON c.id = {CATEGORY}
                 LEFT JOIN statements s ON s.id = b.statement_id
                 WHERE {CONDITION} ORDER BY b.day DESC, b.id DESC LIMIT {limit} OFFSET {offset}"
    ))?
    .query_map(rusqlite::params_from_iter(values(filter)), |row| {
        Ok(Listed {
            id: row.get(0)?,
            account: row.get(1)?,
            day: row.get(2)?,
            party: row.get(3)?,
            other_side: row.get(4)?,
            purpose: row.get(5)?,
            kind: row.get(6)?,
            cents: row.get(7)?,
            own_category: row.get(8)?,
            party_category: row.get(9)?,
            statement: row.get(10)?,
            page: row.get(11)?,
        })
    })?
    .collect()
}

/// A document linked to a booking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linked {
    pub link: i64,
    pub document: i64,
    pub name: String,
    pub rule: String,
    /// As it is stored.
    pub file_type: String,
}

/// In the order they were linked.
pub fn linked(conn: &Connection, booking: i64) -> rusqlite::Result<Vec<Linked>> {
    conn.prepare(
        "SELECT l.id, l.document_id, coalesce(d.name, d.original_name), l.rule, d.file_type FROM links l JOIN documents d ON d.id = l.document_id
                     WHERE l.booking_id = ?1 AND l.undone_at IS NULL ORDER BY l.id",
    )?
    .query_map([booking], |row| {
        Ok(Linked {
            link: row.get(0)?,
            document: row.get(1)?,
            name: row.get(2)?,
            rule: row.get(3)?,
            file_type: row.get(4)?,
        })
    })?
    .collect()
}

/// The move between own accounts a booking is half of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub pair: i64,
    pub rule: String,
    /// None for a half alone, whose other half no statement holds yet.
    pub other_account: Option<String>,
    /// The other half was made by hand.
    pub made: bool,
}

pub fn moved(conn: &Connection, booking: i64) -> rusqlite::Result<Option<Moved>> {
    conn.query_row(
        &format!(
            "SELECT m.id, m.rule, (SELECT a.name FROM bookings o JOIN accounts a ON a.id = o.account_id
                        WHERE o.id = {OTHER_HALF}),
                        (SELECT made_by IS NOT NULL FROM bookings o WHERE o.id = {OTHER_HALF})
                     FROM booking_pairs m WHERE (m.out_booking = ?1 OR m.in_booking = ?1) AND m.undone_at IS NULL"
        ),
        [booking],
        |row| {
            Ok(Moved {
                pair: row.get(0)?,
                rule: row.get(1)?,
                other_account: row.get(2)?,
                made: row.get::<_, Option<bool>>(3)?.unwrap_or(false),
            })
        },
    )
    .optional()
}
