//! A page of "Umsätze": the bookings a filter finds, newest first, each with its documents and its move.

use std::sync::{Arc, Mutex};

use rusqlite::OptionalExtension;
use rusqlite::types::Value;
use serde::Serialize;
use specta::Type;
use tauri::State;

use super::filter::{BookingFilter, FILTER_CONDITION, FILTER_JOINED, filter_values};
use super::{CATEGORY, MOVED, OTHER_HALF, database, id32, why_of};
use crate::archive::Opened;
use crate::commands::{CommandError, Reading, read};
use crate::documents::FileType;
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinkedDocument {
    pub link: u32,
    pub document: u32,
    pub name: String,
    /// A mail has no page to show, its text stands in its place. Null for a type this version does not know.
    pub file_type: Option<FileType>,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MoveOf {
    pub pair: u32,
    pub why: String,
    /// The name of the other account.
    pub other: Option<String>,
    pub made: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingRow {
    pub id: u32,
    pub account: String,
    pub day: String,
    pub party: Option<String>,
    pub other_side: Option<String>,
    pub purpose: String,
    pub kind: String,
    /// Money in, not out. The amount itself is the formatted text, cents never cross as a float.
    pub incoming: bool,
    pub amount: String,
    pub category: Option<u32>,
    pub category_by_party: bool,
    pub documents: Vec<LinkedDocument>,
    pub movement: Option<MoveOf>,
    /// The document of the statement it was read from.
    pub statement: Option<u32>,
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingPage {
    pub rows: Vec<BookingRow>,
    /// Where `rows` start in the whole list, so a page around a booking can load the newer rows too.
    pub offset: u32,
    /// The booking of `around` is not in the list, because it no longer exists or the filter leaves it out.
    pub missing: bool,
    pub total: u32,
    /// Money in and out of the bookings found, moves left out.
    pub income: String,
    pub spending: String,
}

/// A booking a jump leads to is seen with what came before it.
pub(super) const ROWS_ABOVE_A_JUMP: u32 = 20;

pub(crate) const MAX_PAGE_ROWS: u32 = 500;

#[tauri::command(async)]
#[specta::specta]
pub fn list_bookings(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
    filter: BookingFilter,
) -> Result<BookingPage, CommandError> {
    read(&reading, &archive, |conn| bookings_page(conn, &filter))
}

/// Newest first.
pub fn bookings_page(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
) -> Result<BookingPage, CommandError> {
    let values = filter_values(filter);
    let found = totals(conn, &values)?;
    let start = match filter.around {
        None => Start {
            offset: filter.offset,
            missing: false,
        },
        Some(booking) => start_around(conn, &values, booking)?,
    };
    let limit = filter.limit.clamp(1, MAX_PAGE_ROWS);
    let rows = stored_rows(conn, &values, limit, start.offset)?
        .into_iter()
        .map(|stored| booking_row(conn, stored))
        .collect::<Result<_, CommandError>>()?;
    Ok(BookingPage {
        rows,
        offset: start.offset,
        missing: start.missing,
        total: found.count,
        income: Cents::new(found.income).to_string(),
        spending: Cents::new(found.spending).to_string(),
    })
}

/// Every booking a filter leaves, page by page, whatever its `offset`, `limit` and `around` say.
pub(crate) fn every_row(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
) -> Result<Vec<BookingRow>, CommandError> {
    let full_page = usize::try_from(MAX_PAGE_ROWS).map_err(|_| CommandError::internal())?;
    let mut rows = Vec::new();
    loop {
        let page = bookings_page(
            conn,
            &BookingFilter {
                // More rows than the type holds end the list: no page starts there.
                offset: u32::try_from(rows.len()).unwrap_or(u32::MAX),
                limit: MAX_PAGE_ROWS,
                around: None,
                ..filter.clone()
            },
        )?;
        let was_last = page.rows.len() < full_page;
        rows.extend(page.rows);
        if was_last {
            return Ok(rows);
        }
    }
}

struct Totals {
    count: u32,
    income: i64,
    spending: i64,
}

fn totals(conn: &rusqlite::Connection, values: &[Value]) -> Result<Totals, CommandError> {
    conn.query_row(
        &format!(
            "SELECT count(*),
                        coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT {MOVED} THEN b.amount_cents END), 0),
                        coalesce(sum(CASE WHEN b.amount_cents < 0 AND NOT {MOVED} THEN b.amount_cents END), 0)
                     {FILTER_JOINED} WHERE {FILTER_CONDITION}"
        ),
        rusqlite::params_from_iter(values.iter()),
        |row| {
            Ok(Totals {
                count: row.get(0)?,
                income: row.get(1)?,
                spending: row.get(2)?,
            })
        },
    )
    .map_err(database)
}

struct Start {
    offset: u32,
    missing: bool,
}

fn start_around(
    conn: &rusqlite::Connection,
    values: &[Value],
    booking: u32,
) -> Result<Start, CommandError> {
    let found: Option<(String, i64)> = conn
        .query_row(
            &format!("SELECT b.day, b.id {FILTER_JOINED} WHERE {FILTER_CONDITION} AND b.id = ?13"),
            rusqlite::params_from_iter(
                values
                    .iter()
                    .cloned()
                    .chain([Value::Integer(i64::from(booking))]),
            ),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(database)?;
    let Some((day, id)) = found else {
        return Ok(Start {
            offset: 0,
            missing: true,
        });
    };
    let newer: u32 = conn
        .query_row(
            &format!("SELECT count(*) {FILTER_JOINED} WHERE {FILTER_CONDITION} AND (b.day > ?13 OR (b.day = ?13 AND b.id > ?14))"),
            rusqlite::params_from_iter(values.iter().cloned().chain([Value::Text(day), Value::Integer(id)])),
            |row| row.get(0),
        )
        .map_err(database)?;
    Ok(Start {
        offset: newer.saturating_sub(ROWS_ABOVE_A_JUMP),
        missing: false,
    })
}

struct StoredBooking {
    id: i64,
    account: String,
    day: String,
    party: Option<String>,
    other_side: Option<String>,
    purpose: String,
    kind: String,
    cents: i64,
    own_category: Option<i64>,
    party_category: Option<i64>,
    statement: Option<i64>,
    page: Option<i64>,
}

fn stored_rows(
    conn: &rusqlite::Connection,
    values: &[Value],
    limit: u32,
    offset: u32,
) -> Result<Vec<StoredBooking>, CommandError> {
    conn.prepare(&format!(
        "SELECT b.id, a.name, b.day, p.name, b.other_side, b.purpose, b.kind, b.amount_cents, b.category_id, iif(b.no_category, NULL, p.category_id), s.document_id, b.page
                 FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
                 LEFT JOIN categories c ON c.id = {CATEGORY}
                 LEFT JOIN statements s ON s.id = b.statement_id
                 WHERE {FILTER_CONDITION} ORDER BY b.day DESC, b.id DESC LIMIT {limit} OFFSET {offset}"
    ))
    .map_err(database)?
    .query_map(rusqlite::params_from_iter(values.iter()), |row| {
        Ok(StoredBooking {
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
    })
    .map_err(database)?
    .collect::<rusqlite::Result<_>>()
    .map_err(database)
}

fn booking_row(
    conn: &rusqlite::Connection,
    stored: StoredBooking,
) -> Result<BookingRow, CommandError> {
    let documents = linked_documents(conn, stored.id)?;
    let movement = move_of(conn, stored.id)?;
    Ok(BookingRow {
        id: id32(stored.id)?,
        account: stored.account,
        day: stored.day,
        party: stored.party,
        other_side: stored.other_side,
        purpose: stored.purpose,
        kind: stored.kind,
        incoming: stored.cents > 0,
        amount: Cents::new(stored.cents).to_string(),
        category: stored
            .own_category
            .or(stored.party_category)
            .map(id32)
            .transpose()?,
        category_by_party: stored.own_category.is_none() && stored.party_category.is_some(),
        documents,
        movement,
        statement: stored.statement.map(id32).transpose()?,
        // A page is a small number above zero.
        page: stored.page.and_then(|page| u32::try_from(page).ok()),
    })
}

fn linked_documents(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Vec<LinkedDocument>, CommandError> {
    struct Linked {
        link: i64,
        document: i64,
        name: String,
        rule: String,
        file_type: String,
    }
    conn.prepare(
        "SELECT l.id, l.document_id, coalesce(d.name, d.original_name), l.rule, d.file_type FROM links l JOIN documents d ON d.id = l.document_id
                     WHERE l.booking_id = ?1 AND l.undone_at IS NULL ORDER BY l.id",
    )
    .map_err(database)?
    .query_map([booking], |row| {
        Ok(Linked {
            link: row.get(0)?,
            document: row.get(1)?,
            name: row.get(2)?,
            rule: row.get(3)?,
            file_type: row.get(4)?,
        })
    })
    .map_err(database)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(database)?
    .into_iter()
    .map(|linked| {
        Ok(LinkedDocument {
            link: id32(linked.link)?,
            document: id32(linked.document)?,
            name: linked.name,
            file_type: FileType::from_code(&linked.file_type),
            why: why_of(&linked.rule),
        })
    })
    .collect()
}

pub(super) fn move_of(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Option<MoveOf>, CommandError> {
    struct Paired {
        pair: i64,
        rule: String,
        other_account: Option<String>,
        made: Option<bool>,
    }
    conn.query_row(
        &format!(
            "SELECT m.id, m.rule, (SELECT a.name FROM bookings o JOIN accounts a ON a.id = o.account_id
                        WHERE o.id = {OTHER_HALF}),
                        (SELECT made_by IS NOT NULL FROM bookings o WHERE o.id = {OTHER_HALF})
                     FROM booking_pairs m WHERE (m.out_booking = ?1 OR m.in_booking = ?1) AND m.undone_at IS NULL"
        ),
        [booking],
        |row| {
            Ok(Paired {
                pair: row.get(0)?,
                rule: row.get(1)?,
                other_account: row.get(2)?,
                made: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(database)?
    .map(|paired| {
        Ok(MoveOf {
            pair: id32(paired.pair)?,
            why: why_of(&paired.rule),
            other: paired.other_account,
            made: paired.made.unwrap_or(false),
        })
    })
    .transpose()
}
