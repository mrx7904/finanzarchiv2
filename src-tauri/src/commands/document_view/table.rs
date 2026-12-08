//! A statement exported as CSV shown as a table where a PDF shows its page, as `statements::csv_table` reads it, so
//! the window parses nothing.

use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use crate::commands::CommandError;
use crate::statements::csv_table::{self, CsvTable};

const NO_TABLE: &str = "Dieses Dokument ist kein Kontoauszug als Tabelle.";

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementTable {
    /// "Kontoname" of the head, when the export names one.
    pub name: Option<String>,
    /// The IBAN in groups of four, as it is printed.
    pub iban: String,
    pub bank: Option<String>,
    /// "Zeitraum", ISO days.
    pub from: String,
    pub to: String,
    /// "Saldo" of the head in cents: the balance at the end of the period.
    pub closing: i32,
    /// Newest first, as the file lists them.
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    /// The line of the file, 1 for the first, unique in the table.
    pub line: u32,
    /// ISO day of "Buchung".
    pub day: String,
    pub other_side: Option<String>,
    /// "Buchungstext", such as "Lastschrift".
    pub kind: String,
    pub purpose: String,
    /// Money in positive, money out negative, in cents.
    pub cents: i32,
    /// The balance after the booking, in cents.
    pub balance: i32,
    /// The booking of the archive that counts for this line, so the row can open it. A booking another export or
    /// statement took over leads to the one that counts.
    pub booking: Option<u32>,
}

/// The table of a CSV statement. `not_found` for a document that is no CSV of layout B.
pub fn of_document(conn: &Connection, document: i64) -> Result<StatementTable, CommandError> {
    let csv = csv_table::of_document(conn, document)
        .map_err(database)?
        .ok_or_else(|| CommandError::not_found(NO_TABLE))?;
    let rows = csv
        .table
        .rows
        .iter()
        .map(|row| {
            let booking = &row.booking;
            Ok(TableRow {
                line: u32::try_from(CsvTable::line(row)).map_err(|_| CommandError::internal())?,
                day: booking.day.to_string(),
                other_side: booking.other_side.clone(),
                kind: booking.kind.clone(),
                purpose: booking.purpose.clone(),
                cents: cents32(booking.amount)?,
                balance: cents32(row.balance_after)?,
                booking: csv
                    .booking(row)
                    .map(|id| u32::try_from(id).map_err(|_| CommandError::internal()))
                    .transpose()?,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let table = csv.table;
    Ok(StatementTable {
        name: table.account_name,
        iban: grouped(&table.iban),
        bank: table.bank,
        from: table.from.to_string(),
        to: table.to.to_string(),
        closing: cents32(table.closing)?,
        rows,
    })
}

/// The IBAN in groups of four, the last group shorter.
fn grouped(iban: &str) -> String {
    iban.chars()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn cents32(cents: crate::money::Cents) -> Result<i32, CommandError> {
    i32::try_from(cents.value()).map_err(|_| CommandError::internal())
}
