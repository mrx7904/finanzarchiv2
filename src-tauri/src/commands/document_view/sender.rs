//! What the larger steps of Dokumente show beside the document (#88): the documents that came in per month by kind, for
//! the strip above the list, the documents of the same sender with their day, number, amount and the day they were
//! paid, and the text of a page with the lines that carry a value. Read from what the archive holds, nothing guessed.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

use crate::commands::CommandError;
use crate::money::Cents;

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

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

const KINDS: [&str; 5] = ["invoice", "receipt", "statement", "payslip", "other"];

/// The documents per month by kind, the oldest month first. The month is that of the day the list of Dokumente gives a
/// document (its date, else the day it came in), so a bar of the strip opens the documents it counts through the filter
/// "Zeitraum". A kind the archive does not know counts as "other", so the counts sum to the documents.
pub fn months_in(conn: &Connection) -> Result<Vec<MonthIn>, CommandError> {
    let mut months: BTreeMap<String, [u32; 5]> = BTreeMap::new();
    for row in crate::commands::documents::document_rows(conn)? {
        let day = row.day.unwrap_or(row.imported_at);
        let Some(month) = day.get(0..7) else {
            continue;
        };
        let at = KINDS
            .iter()
            .position(|known| *known == row.kind)
            .unwrap_or(KINDS.len() - 1);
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

/// A document of the same sender.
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

/// The documents of the sender of `document`: its party, the same party on every other document.
pub fn of_document(conn: &Connection, document: i64) -> Result<SenderRow, CommandError> {
    let statement: Option<(i64, String, String, String, i64, i64, i64)> = conn
        .query_row(
            "SELECT s.account_id, a.name, s.opening_day, s.closing_day, s.opening_cents, s.closing_cents, s.bookings_cents
             FROM statements s JOIN accounts a ON a.id = s.account_id WHERE s.document_id = ?1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)),
        )
        .optional()
        .map_err(database)?;
    if let Some((account, account_name, from, to, opening, closing, bookings)) = statement {
        return Ok(SenderRow {
            party: None,
            name: None,
            documents: Vec::new(),
            statement: Some(StatementOf {
                account: id32(account)?,
                account_name,
                from,
                to,
                opening: Cents::new(opening).to_string(),
                closing: Cents::new(closing).to_string(),
                matches: opening + bookings == closing,
            }),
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
    let rows: Vec<(i64, String, String, String)> = conn
        .prepare("SELECT id, coalesce(name, original_name), kind, imported_at FROM documents WHERE party_id = ?1")
        .map_err(database)?
        .query_map([party], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    let mut documents = Vec::new();
    for (id, name, kind, imported) in rows {
        let chosen = crate::checks::chosen(&crate::checks::values(conn, id).map_err(database)?);
        let value = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let cents = value("gross").and_then(|value| value.parse::<i64>().ok());
        let paid: Option<String> = conn
            .query_row(
                "SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = ?1 AND l.undone_at IS NULL",
                [id],
                |row| row.get(0),
            )
            .map_err(database)?;
        documents.push(SenderDocument {
            id: id32(id)?,
            name,
            kind,
            day: value("invoice_date")
                .filter(|day| day.len() == 10)
                .unwrap_or_else(|| imported.chars().take(10).collect()),
            number: value("invoice_number"),
            cents: cents
                .map(|cents| i32::try_from(cents).map_err(|_| CommandError::internal()))
                .transpose()?,
            amount: cents.map(|cents| Cents::new(cents).to_string()),
            paid,
        });
    }
    documents.sort_by(|a, b| b.day.cmp(&a.day).then(b.id.cmp(&a.id)));
    Ok(SenderRow {
        party: Some(id32(party)?),
        name: Some(name),
        documents,
        statement: None,
    })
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

/// The lines of a page as the archive read them, top to bottom, each marked with the value whose place lies on it.
pub fn page_text(
    conn: &Connection,
    document: i64,
    page: i64,
) -> Result<Vec<TextLine>, CommandError> {
    let places: Vec<(String, f64, f64)> = conn
        .prepare("SELECT field, bottom, top FROM field_values WHERE document_id = ?1 AND page = ?2 AND top IS NOT NULL AND bottom IS NOT NULL")
        .map_err(database)?
        .query_map(rusqlite::params![document, page], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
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
            let value = places.iter().find(|(_, low, high)| {
                let middle = (low + high) / 2.0;
                middle >= bottom.min(top) && middle <= bottom.max(top)
            });
            Ok(TextLine {
                line: id32(line)?,
                text,
                value: value.map(|(field, _, _)| crate::checks::field_label(field).to_owned()),
                field: value.map(|(field, _, _)| field.clone()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
