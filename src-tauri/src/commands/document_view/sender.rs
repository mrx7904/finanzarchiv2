//! What the larger steps of Dokumente show beside the document: the documents that came in per month by kind, for the
//! strip above the list, the documents of the same sender with their day, number, amount and the day they were paid,
//! and the text of a page with the lines that carry a value. Read from what the archive holds, nothing guessed.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

use crate::commands::CommandError;
use crate::money::Cents;

/// One month of the strip: how many documents it holds, by kind.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonthIn {
    /// `YYYY-MM`.
    pub month: String,
    /// Kind and count, in the order of the kinds of the archive.
    pub kinds: Vec<KindCount>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KindCount {
    pub kind: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SenderDocument {
    pub id: u32,
    pub name: String,
    pub kind: String,
    /// ISO day of the document, else the day it came in.
    pub day: String,
    pub number: Option<String>,
    /// The gross amount the archive chose, as whole cents and as text.
    pub cents: Option<i32>,
    pub amount: Option<String>,
    /// ISO day of the booking that paid it.
    pub paid: Option<String>,
}

/// A statement in place of a sender: its account, its period and its balance against what its bookings sum.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementOf {
    pub account: u32,
    pub account_name: String,
    /// ISO days.
    pub from: String,
    pub to: String,
    pub opening: String,
    pub closing: String,
    /// Whether the opening and the bookings give the closing the bank printed.
    pub matches: bool,
}

/// The sender of a document and its documents, the newest first, the document itself among them; a statement names
/// its account instead.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SenderRow {
    pub party: Option<u32>,
    pub name: Option<String>,
    pub documents: Vec<SenderDocument>,
    pub statement: Option<StatementOf>,
}

/// A line of the text of a page, with the value it carries.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TextLine {
    pub line: u32,
    pub text: String,
    /// The German name of the field whose value the archive read on this line, such as "Bruttobetrag", and its key.
    pub value: Option<String>,
    pub field: Option<String>,
}

/// The last stands for every kind the archive does not know.
const KINDS: [&str; 5] = ["invoice", "receipt", "statement", "payslip", "other"];
const OTHER: usize = KINDS.len() - 1;

const ISO_DAY_LETTERS: usize = 10;

/// The documents per month by kind, the oldest month first. The month is that of the day the list of Dokumente gives a
/// document (its date, else the day it came in), so a bar of the strip opens the documents it counts through the filter
/// "Zeitraum". A kind the archive does not know counts as "other", so the counts sum to the documents.
pub fn months_in(conn: &Connection) -> Result<Vec<MonthIn>, CommandError> {
    let mut months: BTreeMap<String, [u32; KINDS.len()]> = BTreeMap::new();
    for row in crate::commands::documents::document_rows(conn)? {
        let day = row.day.unwrap_or(row.imported_at);
        let Some(month) = day.get(0..7) else {
            continue;
        };
        let at = KINDS
            .iter()
            .position(|known| *known == row.kind)
            .unwrap_or(OTHER);
        months.entry(month.to_owned()).or_default()[at] += 1;
    }
    Ok(months
        .into_iter()
        .map(|(month, counts)| MonthIn {
            month,
            kinds: KINDS
                .iter()
                .zip(counts)
                .map(|(kind, count)| KindCount {
                    kind: (*kind).to_owned(),
                    count,
                })
                .collect(),
        })
        .collect())
}

/// The documents of the sender of `document`: its party, the same party on every other document.
pub fn of_document(conn: &Connection, document: i64) -> Result<SenderRow, CommandError> {
    if let Some(statement) = statement_of(conn, document)? {
        return Ok(SenderRow {
            party: None,
            name: None,
            documents: Vec::new(),
            statement: Some(statement),
        });
    }
    let party: Option<(i64, String)> = conn
        .query_row(
            "SELECT p.id, p.name FROM documents d JOIN parties p ON p.id = d.party_id WHERE d.id = ?1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(database)?;
    let Some((party, name)) = party else {
        return Ok(SenderRow {
            party: None,
            name: None,
            documents: Vec::new(),
            statement: None,
        });
    };
    Ok(SenderRow {
        party: Some(id32(party)?),
        name: Some(name),
        documents: documents_of(conn, party)?,
        statement: None,
    })
}

/// The lines of a page as the archive read them, top to bottom, each marked with the value whose place lies on it.
pub fn page_text(
    conn: &Connection,
    document: i64,
    page: i64,
) -> Result<Vec<TextLine>, CommandError> {
    let places = places_on(conn, document, page)?;
    let lines: Vec<(i64, String, f64, f64)> = conn
        .prepare("SELECT line, text, bottom, top FROM page_lines WHERE document_id = ?1 AND page = ?2 ORDER BY line")
        .map_err(database)?
        .query_map(rusqlite::params![document, page], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    lines
        .into_iter()
        .map(|(line, text, bottom, top)| {
            // A value lies on the line whose height holds the middle of its place.
            let value = places.iter().find(|place| {
                let middle = (place.bottom + place.top) / 2.0;
                middle >= bottom.min(top) && middle <= bottom.max(top)
            });
            Ok(TextLine {
                line: id32(line)?,
                text,
                value: value.map(|place| crate::checks::field_label(&place.field).to_owned()),
                field: value.map(|place| place.field.clone()),
            })
        })
        .collect()
}

fn statement_of(conn: &Connection, document: i64) -> Result<Option<StatementOf>, CommandError> {
    struct Stored {
        account: i64,
        account_name: String,
        from: String,
        to: String,
        opening: i64,
        closing: i64,
        bookings: i64,
    }
    conn.query_row(
        "SELECT s.account_id, a.name, s.opening_day, s.closing_day, s.opening_cents, s.closing_cents, s.bookings_cents
             FROM statements s JOIN accounts a ON a.id = s.account_id WHERE s.document_id = ?1",
        [document],
        |row| {
            Ok(Stored {
                account: row.get(0)?,
                account_name: row.get(1)?,
                from: row.get(2)?,
                to: row.get(3)?,
                opening: row.get(4)?,
                closing: row.get(5)?,
                bookings: row.get(6)?,
            })
        },
    )
    .optional()
    .map_err(database)?
    .map(|stored| {
        Ok(StatementOf {
            account: id32(stored.account)?,
            account_name: stored.account_name,
            from: stored.from,
            to: stored.to,
            opening: Cents::new(stored.opening).to_string(),
            closing: Cents::new(stored.closing).to_string(),
            matches: stored.opening + stored.bookings == stored.closing,
        })
    })
    .transpose()
}

/// The newest first.
fn documents_of(conn: &Connection, party: i64) -> Result<Vec<SenderDocument>, CommandError> {
    struct Stored {
        id: i64,
        name: String,
        kind: String,
        imported_at: String,
    }
    let stored: Vec<Stored> = conn
        .prepare("SELECT id, coalesce(name, original_name), kind, imported_at FROM documents WHERE party_id = ?1")
        .map_err(database)?
        .query_map([party], |row| {
            Ok(Stored {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                imported_at: row.get(3)?,
            })
        })
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    let mut documents = Vec::new();
    for one in stored {
        let chosen = crate::checks::chosen(&crate::checks::values(conn, one.id).map_err(database)?);
        let value = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        // An amount is stored as its cents.
        let cents = value("gross").and_then(|value| value.parse::<i64>().ok());
        documents.push(SenderDocument {
            id: id32(one.id)?,
            name: one.name,
            kind: one.kind,
            day: value("invoice_date")
                .filter(|day| day.len() == ISO_DAY_LETTERS)
                .unwrap_or_else(|| one.imported_at.chars().take(ISO_DAY_LETTERS).collect()),
            number: value("invoice_number"),
            cents: cents
                .map(|cents| i32::try_from(cents).map_err(|_| CommandError::internal()))
                .transpose()?,
            amount: cents.map(|cents| Cents::new(cents).to_string()),
            paid: day_paid(conn, one.id)?,
        });
    }
    documents.sort_by(|a, b| b.day.cmp(&a.day).then(b.id.cmp(&a.id)));
    Ok(documents)
}

fn day_paid(conn: &Connection, document: i64) -> Result<Option<String>, CommandError> {
    conn.query_row(
        "SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = ?1 AND l.undone_at IS NULL",
        [document],
        |row| row.get(0),
    )
    .map_err(database)
}

/// The place of a value on a page, by its lower and its upper edge in PDF points.
struct ValuePlace {
    field: String,
    bottom: f64,
    top: f64,
}

fn places_on(conn: &Connection, document: i64, page: i64) -> Result<Vec<ValuePlace>, CommandError> {
    conn.prepare("SELECT field, bottom, top FROM field_values WHERE document_id = ?1 AND page = ?2 AND top IS NOT NULL AND bottom IS NOT NULL")
        .map_err(database)?
        .query_map(rusqlite::params![document, page], |row| {
            Ok(ValuePlace {
                field: row.get(0)?,
                bottom: row.get(1)?,
                top: row.get(2)?,
            })
        })
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

#[cfg(test)]
mod tests;
