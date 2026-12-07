//! The commands of the view "Dokumente": the read values of a document with where each stands and the bookings that
//! paid it, deleting a document, showing its file, what stands beside a document at the larger steps, and the page
//! "Bestellungen".

pub mod corrections;
pub mod detail;
pub mod files;
pub mod orders;
pub mod sender;
pub mod table;

use std::sync::{Arc, Mutex};

use tauri::State;

use super::CommandError;
use crate::archive::Opened;

pub use detail::{detail, source_of};

#[cfg(test)]
use crate::checks;
#[cfg(test)]
use files::delete_all;

/// The documents that came in per month by kind, for the strip of Dokumente.
#[tauri::command(async)]
#[specta::specta]
pub fn documents_by_month(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<sender::MonthIn>, CommandError> {
    super::read(&reading, &archive, sender::months_in)
}

#[tauri::command(async)]
#[specta::specta]
pub fn sender_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
) -> Result<sender::SenderRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        sender::of_document(conn, i64::from(document))
    })
}

/// The text of a page with the lines that carry a value.
#[tauri::command(async)]
#[specta::specta]
pub fn page_text(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
    page: u32,
) -> Result<Vec<sender::TextLine>, CommandError> {
    super::read(&reading, &archive, |conn| {
        sender::page_text(conn, i64::from(document), i64::from(page))
    })
}

/// A statement exported as CSV as a table, in place of its page. `not_found` for any other document.
#[tauri::command(async)]
#[specta::specta]
pub fn statement_table(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
) -> Result<table::StatementTable, CommandError> {
    super::read(&reading, &archive, |conn| {
        table::of_document(conn, i64::from(document))
    })
}

fn internal<E>(_: E) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(internal)
}

#[cfg(test)]
mod tests;
