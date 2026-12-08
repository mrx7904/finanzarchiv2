//! What the larger steps of Dokumente show beside the document: the documents that came in per month by kind, for the
//! strip above the list, the documents of the same sender with their day, number, amount and the day they were paid,
//! and the text of a page with the lines that carry a value. Read from what the archive holds, nothing guessed.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use crate::commands::CommandError;
use crate::documents::sender;
use crate::kinds::Kind;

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
    pub kind: Kind,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SenderDocument {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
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
const KINDS: [Kind; 5] = [
    Kind::Invoice,
    Kind::Receipt,
    Kind::Statement,
    Kind::Payslip,
    Kind::Other,
];
const OTHER: usize = KINDS.len() - 1;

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
                .map(|(kind, count)| KindCount { kind: *kind, count })
                .collect(),
        })
        .collect())
}

/// The documents of the sender of `document`: its party, the same party on every other document.
pub fn of_document(conn: &Connection, document: i64) -> Result<SenderRow, CommandError> {
    if let Some(statement) = sender::statement_of(conn, document).map_err(database)? {
        return Ok(SenderRow {
            party: None,
            name: None,
            documents: Vec::new(),
            statement: Some(statement_row(statement)?),
        });
    }
    let Some(found) = sender::of_document(conn, document).map_err(database)? else {
        return Ok(SenderRow {
            party: None,
            name: None,
            documents: Vec::new(),
            statement: None,
        });
    };
    Ok(SenderRow {
        party: Some(id32(found.party)?),
        name: Some(found.name),
        documents: sender::documents_of(conn, found.party)
            .map_err(database)?
            .into_iter()
            .map(document_row)
            .collect::<Result<_, _>>()?,
        statement: None,
    })
}

/// The lines of a page as the archive read them, top to bottom, each marked with the value whose place lies on it.
pub fn page_text(
    conn: &Connection,
    document: i64,
    page: i64,
) -> Result<Vec<TextLine>, CommandError> {
    sender::page_text(conn, document, page)
        .map_err(database)?
        .into_iter()
        .map(|line| {
            Ok(TextLine {
                line: id32(line.line)?,
                text: line.text,
                value: line
                    .field
                    .as_deref()
                    .map(|field| crate::checks::field_label(field).to_owned()),
                field: line.field,
            })
        })
        .collect()
}

fn statement_row(shown: sender::StatementShown) -> Result<StatementOf, CommandError> {
    Ok(StatementOf {
        account: id32(shown.account)?,
        account_name: shown.account_name,
        from: shown.from,
        to: shown.to,
        opening: shown.opening.to_string(),
        closing: shown.closing.to_string(),
        matches: shown.matches,
    })
}

fn document_row(one: sender::SenderDocument) -> Result<SenderDocument, CommandError> {
    Ok(SenderDocument {
        id: id32(one.id)?,
        name: one.name,
        kind: one.kind,
        day: one.day,
        number: one.number,
        cents: one
            .cents
            .map(|cents| i32::try_from(cents.value()).map_err(|_| CommandError::internal()))
            .transpose()?,
        amount: one.cents.map(|cents| cents.to_string()),
        paid: one.paid,
    })
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

#[cfg(test)]
mod tests;
