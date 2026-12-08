//! The commands of "Konten" and "Umsätze": the accounts with their balance against the bank, the bookings with their
//! party, category, documents and moves, the categories and the orders.

pub mod accounts;
pub mod categories;
pub mod detail;
pub mod filter;
pub mod months;
pub mod page;
pub mod scope;

use std::sync::{Arc, Mutex};

use rusqlite::OptionalExtension;
use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{CommandError, with_ready};
use crate::archive::Opened;

pub use detail::detail_of;
pub use filter::{BookingFilter, BookingParty};
pub use page::bookings_page;

#[cfg(test)]
use page::{BookingRow, ROWS_ABOVE_A_JUMP};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrderRow {
    pub id: u32,
    pub shop: String,
    pub number: String,
    /// ISO day of the order mail.
    pub day: Option<String>,
    pub total: Option<String>,
    pub invoice: Option<u32>,
    pub invoice_name: Option<String>,
    /// The owner said it needs no invoice.
    pub no_invoice: bool,
    /// Neither an invoice nor the owner's word that it needs none: Start counts these.
    pub lacks_invoice: bool,
    pub mark: crate::marks::Mark,
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_orders(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<OrderRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::orders::list(conn)
            .map_err(database)?
            .into_iter()
            .map(|order| {
                let mark = crate::marks::of_order(&order);
                let lacks_invoice = order.lacks_invoice();
                Ok(OrderRow {
                    id: id32(order.id)?,
                    shop: order.shop,
                    number: order.number,
                    day: order.day,
                    total: order.total.map(|cents| cents.to_string()),
                    invoice: order
                        .invoice
                        .as_ref()
                        .map(|invoice| id32(invoice.document))
                        .transpose()?,
                    invoice_name: order.invoice.map(|invoice| invoice.name),
                    no_invoice: order.no_invoice,
                    lacks_invoice,
                    mark,
                })
            })
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn undo_link(archive: State<'_, Arc<Mutex<Opened>>>, link: u32) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::links::undo(conn, i64::from(link), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(database)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn undo_move(archive: State<'_, Arc<Mutex<Opened>>>, pair: u32) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::moves::undo(conn, i64::from(pair), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(database)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_booking_months(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    filter: BookingFilter,
    anchor: Option<String>,
    count: u32,
) -> Result<months::BookingMonths, CommandError> {
    super::read(&reading, &archive, |conn| {
        months::booking_months(conn, &filter, anchor, count)
    })
}

/// A booking as a source or an entry names it: its party, or the other side, and its day, "Beispiel Markt · 03.11.2026".
/// A booking that no longer exists reads "Buchung".
pub fn booking_line(conn: &rusqlite::Connection, booking: i64) -> Result<String, CommandError> {
    let found: Option<(Option<String>, Option<String>, String)> = conn
        .query_row(
            "SELECT p.name, b.other_side, b.day FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(database)?;
    Ok(match found {
        None => "Buchung".to_owned(),
        Some((party, other, day)) => {
            let day = day
                .parse::<jiff::civil::Date>()
                .map_or(day.clone(), |day| day.strftime("%d.%m.%Y").to_string());
            match party.or(other) {
                Some(who) => format!("{who} · {day}"),
                None => day,
            }
        }
    })
}

/// The name of a document as a source or an entry names it, "Dokument" when it no longer exists.
pub fn document_line(conn: &rusqlite::Connection, document: i64) -> Result<String, CommandError> {
    Ok(conn
        .query_row(
            "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()
        .map_err(database)?
        .unwrap_or_else(|| "Dokument".to_owned()))
}

/// Half of a move between own accounts that was not undone.
pub(crate) const MOVED: &str = "EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)";

/// The category that counts for a booking: its own, else that of its party, none where the owner said none.
pub(crate) const CATEGORY: &str =
    "iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))";

/// The other booking of the pair `m` that the booking `?1` is half of.
const OTHER_HALF: &str = "CASE WHEN m.out_booking = ?1 THEN m.in_booking ELSE m.out_booking END";

fn why_of(rule: &str) -> String {
    crate::joined::why(rule).to_owned()
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

#[cfg(test)]
mod tests;
