//! A page of "Umsätze": the bookings a filter finds, newest first, each with its documents and its move.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::filter::BookingFilter;
use super::why_of;
use crate::archive::Opened;
use crate::bookings::{self, page};
use crate::commands::{CommandError, Reading, read};
use crate::commands::{OrInternal, id32};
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
    let found = filter.core();
    let totals = page::totals(conn, &found).or_internal()?;
    let start = match filter.around {
        None => Start {
            offset: filter.offset,
            missing: false,
        },
        Some(booking) => start_around(conn, &found, booking)?,
    };
    let limit = filter.limit.clamp(1, MAX_PAGE_ROWS);
    let rows = page::listed(conn, &found, limit, start.offset)
        .or_internal()?
        .into_iter()
        .map(|listed| booking_row(conn, listed))
        .collect::<Result<_, CommandError>>()?;
    Ok(BookingPage {
        rows,
        offset: start.offset,
        missing: start.missing,
        total: totals.count,
        income: Cents::new(totals.income).to_string(),
        spending: Cents::new(totals.spending).to_string(),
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
        let next = bookings_page(
            conn,
            &BookingFilter {
                // More rows than the type holds end the list: no page starts there.
                offset: u32::try_from(rows.len()).unwrap_or(u32::MAX),
                limit: MAX_PAGE_ROWS,
                around: None,
                ..filter.clone()
            },
        )?;
        let was_last = next.rows.len() < full_page;
        rows.extend(next.rows);
        if was_last {
            return Ok(rows);
        }
    }
}

struct Start {
    offset: u32,
    missing: bool,
}

fn start_around(
    conn: &rusqlite::Connection,
    filter: &bookings::Filter,
    booking: u32,
) -> Result<Start, CommandError> {
    Ok(
        match page::newer_than(conn, filter, i64::from(booking)).or_internal()? {
            None => Start {
                offset: 0,
                missing: true,
            },
            Some(newer) => Start {
                offset: newer.saturating_sub(ROWS_ABOVE_A_JUMP),
                missing: false,
            },
        },
    )
}

fn booking_row(
    conn: &rusqlite::Connection,
    listed: page::Listed,
) -> Result<BookingRow, CommandError> {
    let documents = linked_documents(conn, listed.id)?;
    let movement = move_of(conn, listed.id)?;
    Ok(BookingRow {
        id: id32(listed.id)?,
        account: listed.account,
        day: listed.day,
        party: listed.party,
        other_side: listed.other_side,
        purpose: listed.purpose,
        kind: listed.kind,
        incoming: listed.cents > 0,
        amount: Cents::new(listed.cents).to_string(),
        category: listed
            .own_category
            .or(listed.party_category)
            .map(|id| id32(id))
            .transpose()?,
        category_by_party: listed.own_category.is_none() && listed.party_category.is_some(),
        documents,
        movement,
        statement: listed.statement.map(|id| id32(id)).transpose()?,
        // A page is a small number above zero.
        page: listed.page.and_then(|page| u32::try_from(page).ok()),
    })
}

fn linked_documents(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Vec<LinkedDocument>, CommandError> {
    page::linked(conn, booking)
        .or_internal()?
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
    page::moved(conn, booking)
        .or_internal()?
        .map(|moved| {
            Ok(MoveOf {
                pair: id32(moved.pair)?,
                why: why_of(&moved.rule),
                other: moved.other_account,
                made: moved.made,
            })
        })
        .transpose()
}
