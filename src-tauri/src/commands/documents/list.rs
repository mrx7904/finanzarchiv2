//! The list of Dokumente: every document with its day, amount, sender, pair and payment, and what Start shows of
//! the filed ones.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::Opened;
use crate::commands::{CommandError, ErrorKind, Reading, read};
use crate::documents::facts::{self, Facts};
use crate::documents::{self, DocumentState, FileType, TextState};
use crate::invoices::{Payment, PaymentState};
use crate::kinds::Kind;
use crate::marks::{self, Mark};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRow {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
    /// Null for a type this version does not know, whose page the window asks for as of a PDF.
    pub file_type: Option<FileType>,
    pub pages: Option<u32>,
    /// UTC, ISO 8601.
    pub imported_at: String,
    /// Null while the intake has not read it.
    pub text_state: Option<TextState>,
    pub state: DocumentState,
    /// The name of the file as it came in, which the preview keeps beside the name.
    pub original_name: String,
    pub name_by_owner: bool,
    /// Why the downloads folder took it, null for every other way in.
    pub arrival: Option<String>,
    /// The other document of a pair of an invoice and its PayPal receipt.
    pub paired: Option<PairedDocument>,
    /// The day of the document, ISO: the date of an invoice or a paper, the last day of a statement, the first of the
    /// month of a payslip.
    pub day: Option<String>,
    /// Its amount in cents, the gross or the netto, for sorting by amount.
    pub cents: Option<i32>,
    /// Who sent it and its number, for the quick search.
    pub sender: Option<String>,
    pub number: Option<String>,
    /// Of a filed invoice, null when no booking is to be expected.
    pub payment: Option<PaymentState>,
    /// The day paid, or the day due, ISO.
    pub payment_day: Option<String>,
    /// The person who paid the invoice for the owner, with `payment` "paid".
    pub paid_by: Option<String>,
    /// What the owner transferred to that person for it, "250,00 €".
    pub own_share: Option<String>,
    /// Whether the owner said an account without statements paid it, with `payment` "paid".
    pub paid_outside: bool,
    /// The payment of a filed invoice, else its state.
    pub mark: Mark,
    /// Its state alone, which the filter "Zustand" reads beside `mark`.
    pub state_mark: Mark,
    /// Whether the menu offers to say who or what paid it: a filed invoice not paid yet.
    pub asks_how_paid: bool,
}

/// The invoice of a PayPal receipt, or the PayPal receipt of an invoice.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairedDocument {
    pub document: u32,
    pub name: String,
    /// Whether the other document is the invoice, this one its receipt.
    pub invoice: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FiledDocument {
    pub id: u32,
    pub name: String,
}

/// What Start and the empty "Prüfen" show of the filed documents: their count and the newest since a day, without the
/// whole list of Dokumente.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FiledSummary {
    pub filed: u32,
    /// Filed and imported since the day asked for, newest first, at most 20.
    pub recent: Vec<FiledDocument>,
}

/// The documents of the archive, newest first. None while the archive is not ready.
#[tauri::command(async)]
#[specta::specta]
pub fn list_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
) -> Result<Vec<DocumentRow>, CommandError> {
    match read(&reading, &archive, document_rows) {
        Err(error) if error.kind == ErrorKind::ArchiveNotReady => Ok(Vec::new()),
        other => other,
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn filed_summary(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
    since: String,
) -> Result<FiledSummary, CommandError> {
    read(&reading, &archive, |conn| filed_of(conn, &since))
}

/// How many invoices are overdue, for the step of Start.
#[tauri::command(async)]
#[specta::specta]
pub fn overdue_invoices(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
) -> Result<u32, CommandError> {
    read(&reading, &archive, |conn| {
        crate::invoices::overdue(conn, crate::days::local_today())
            .map_err(|_| CommandError::internal())
    })
}

pub fn document_rows(conn: &rusqlite::Connection) -> Result<Vec<DocumentRow>, CommandError> {
    let rows = documents::list(conn).map_err(|_| CommandError::internal())?;
    let names: HashMap<i64, String> = rows.iter().map(|row| (row.id, row.name.clone())).collect();
    let pairs = crate::payments::pairs(conn).map_err(|_| CommandError::internal())?;
    let facts = Facts::read(conn).map_err(|_| CommandError::internal())?;
    let payments = crate::invoices::payments(conn, crate::days::local_today())
        .map_err(|_| CommandError::internal())?;
    rows.into_iter()
        .map(|row| {
            let payment = payments.get(&row.id);
            let state = DocumentState::from_code(&row.state);
            let paired = pairs.get(&row.id).and_then(|pair| {
                Some(PairedDocument {
                    document: u32::try_from(pair.other).ok()?,
                    name: names.get(&pair.other)?.clone(),
                    invoice: pair.is_receipt,
                })
            });
            Ok(DocumentRow {
                id: u32::try_from(row.id).map_err(|_| CommandError::internal())?,
                name: row.name,
                kind: Kind::from_code(&row.kind),
                file_type: FileType::from_code(&row.file_type),
                // A count of pages is a small number above zero.
                pages: row.pages.and_then(|pages| u32::try_from(pages).ok()),
                imported_at: row.imported_at,
                text_state: row.text_state.as_deref().and_then(TextState::from_code),
                original_name: row.original_name,
                name_by_owner: row.name_by_owner,
                arrival: row.arrival,
                paired,
                day: facts.day(row.id),
                // An amount that fits no `i32` is none, which the list sorts last.
                cents: facts
                    .cents(row.id)
                    .and_then(|cents| i32::try_from(cents).ok()),
                sender: facts.sender(row.id),
                number: facts.of(row.id, "invoice_number"),
                payment: payment.and_then(Payment::state),
                payment_day: payment.and_then(Payment::day).map(|day| day.to_string()),
                paid_by: payment
                    .and_then(Payment::payer)
                    .map(|payer| payer.name.to_owned()),
                own_share: payment
                    .and_then(Payment::payer)
                    .map(|payer| crate::money::Cents::new(payer.share).to_string()),
                paid_outside: payment.is_some_and(Payment::outside),
                mark: marks::of_document(state, payment),
                state_mark: marks::of_state(state),
                asks_how_paid: marks::asks_how_paid(state, payment),
                state,
            })
        })
        .collect()
}

pub fn filed_of(conn: &rusqlite::Connection, since: &str) -> Result<FiledSummary, CommandError> {
    let filed = facts::filed(conn, since).map_err(|_| CommandError::internal())?;
    Ok(FiledSummary {
        filed: filed.count,
        recent: filed
            .recent
            .into_iter()
            .map(|one| {
                Ok(FiledDocument {
                    id: u32::try_from(one.id).map_err(|_| CommandError::internal())?,
                    name: one.name,
                })
            })
            .collect::<Result<_, CommandError>>()?,
    })
}
