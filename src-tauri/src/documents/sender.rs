//! What the larger steps of Dokumente read beside a document: the sender and its documents with the day each was
//! paid, a statement's account and balance, and the lines of a page with the value whose place lies on each.

use rusqlite::{Connection, OptionalExtension, params};

use crate::kinds::Kind;
use crate::money::Cents;

const ISO_DAY_LETTERS: usize = 10;

pub struct Sender {
    pub party: i64,
    pub name: String,
}

/// The party of a document, none where it has none.
pub fn of_document(conn: &Connection, document: i64) -> rusqlite::Result<Option<Sender>> {
    conn.query_row(
        "SELECT p.id, p.name FROM documents d JOIN parties p ON p.id = d.party_id WHERE d.id = ?1",
        [document],
        |row| {
            Ok(Sender {
                party: row.get(0)?,
                name: row.get(1)?,
            })
        },
    )
    .optional()
}

/// A document of a sender.
pub struct SenderDocument {
    pub id: i64,
    pub name: String,
    pub kind: Kind,
    /// ISO day of the document, else the day it came in.
    pub day: String,
    pub number: Option<String>,
    /// The gross amount the archive chose.
    pub cents: Option<Cents>,
    /// ISO day of the booking that paid it.
    pub paid: Option<String>,
}

/// The documents of a party, the newest first.
pub fn documents_of(conn: &Connection, party: i64) -> rusqlite::Result<Vec<SenderDocument>> {
    struct Stored {
        id: i64,
        name: String,
        kind: String,
        imported_at: String,
    }
    let stored: Vec<Stored> = conn
        .prepare("SELECT id, coalesce(name, original_name), kind, imported_at FROM documents WHERE party_id = ?1")?
        .query_map([party], |row| {
            Ok(Stored {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                imported_at: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut documents = Vec::new();
    for one in stored {
        let chosen = crate::checks::chosen(&crate::checks::values(conn, one.id)?);
        let value = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        documents.push(SenderDocument {
            day: value("invoice_date")
                .filter(|day| day.len() == ISO_DAY_LETTERS)
                .unwrap_or_else(|| one.imported_at.chars().take(ISO_DAY_LETTERS).collect()),
            number: value("invoice_number"),
            // An amount is stored as its cents.
            cents: value("gross")
                .and_then(|value| value.parse::<i64>().ok())
                .map(Cents::new),
            paid: day_paid(conn, one.id)?,
            id: one.id,
            name: one.name,
            kind: Kind::from_code(&one.kind),
        });
    }
    documents.sort_by(|a, b| b.day.cmp(&a.day).then(b.id.cmp(&a.id)));
    Ok(documents)
}

fn day_paid(conn: &Connection, document: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = ?1 AND l.undone_at IS NULL",
        [document],
        |row| row.get(0),
    )
}

/// A statement in place of a sender: its account, its period and its balance against what its bookings sum.
pub struct StatementShown {
    pub account: i64,
    pub account_name: String,
    /// ISO days.
    pub from: String,
    pub to: String,
    pub opening: Cents,
    pub closing: Cents,
    /// Whether the opening and the bookings give the closing the bank printed.
    pub matches: bool,
}

/// None for a document of which no statement was read.
pub fn statement_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<StatementShown>> {
    conn.query_row(
        "SELECT s.account_id, a.name, s.opening_day, s.closing_day, s.opening_cents, s.closing_cents, s.bookings_cents
             FROM statements s JOIN accounts a ON a.id = s.account_id WHERE s.document_id = ?1",
        [document],
        |row| {
            let opening: i64 = row.get(4)?;
            let closing: i64 = row.get(5)?;
            let bookings: i64 = row.get(6)?;
            Ok(StatementShown {
                account: row.get(0)?,
                account_name: row.get(1)?,
                from: row.get(2)?,
                to: row.get(3)?,
                opening: Cents::new(opening),
                closing: Cents::new(closing),
                matches: opening + bookings == closing,
            })
        },
    )
    .optional()
}

/// A line of a page as the archive read it, with the field whose value lies on it.
pub struct PageLine {
    pub line: i64,
    pub text: String,
    pub field: Option<String>,
}

/// The lines of a page, top to bottom.
pub fn page_text(conn: &Connection, document: i64, page: i64) -> rusqlite::Result<Vec<PageLine>> {
    let places = places_on(conn, document, page)?;
    conn.prepare("SELECT line, text, bottom, top FROM page_lines WHERE document_id = ?1 AND page = ?2 ORDER BY line")?
        .query_map(params![document, page], |row| {
            let bottom: f64 = row.get(2)?;
            let top: f64 = row.get(3)?;
            // A value lies on the line whose height holds the middle of its place.
            let value = places.iter().find(|place| {
                let middle = (place.bottom + place.top) / 2.0;
                middle >= bottom.min(top) && middle <= bottom.max(top)
            });
            Ok(PageLine {
                line: row.get(0)?,
                text: row.get(1)?,
                field: value.map(|place| place.field.clone()),
            })
        })?
        .collect()
}

/// The place of a value on a page, by its lower and its upper edge in PDF points.
struct ValuePlace {
    field: String,
    bottom: f64,
    top: f64,
}

fn places_on(conn: &Connection, document: i64, page: i64) -> rusqlite::Result<Vec<ValuePlace>> {
    conn.prepare("SELECT field, bottom, top FROM field_values WHERE document_id = ?1 AND page = ?2 AND top IS NOT NULL AND bottom IS NOT NULL")?
        .query_map(params![document, page], |row| {
            Ok(ValuePlace {
                field: row.get(0)?,
                bottom: row.get(1)?,
                top: row.get(2)?,
            })
        })?
        .collect()
}

#[cfg(test)]
mod tests;
