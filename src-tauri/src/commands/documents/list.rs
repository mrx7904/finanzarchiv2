//! The list of Dokumente: every document with its day, amount, sender, pair and payment, and what Start shows of
//! the filed ones.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::Opened;
use crate::commands::{CommandError, ErrorKind, Reading, read};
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

const MAX_RECENT: u32 = 20;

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
    let facts = Facts::read(conn)?;
    let payments = crate::invoices::payments(conn, crate::days::local_today())
        .map_err(|_| CommandError::internal())?;
    rows.into_iter()
        .map(|row| {
            let payment = payments.get(&row.id);
            let state = DocumentState::from_code(&row.state);
            let paired = pairs.get(&row.id).copied().and_then(|(other, is_receipt)| {
                Some(PairedDocument {
                    document: u32::try_from(other).ok()?,
                    name: names.get(&other)?.clone(),
                    invoice: is_receipt,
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
                cents: facts.cents(row.id),
                sender: facts
                    .of(row.id, "sender")
                    .or_else(|| facts.of(row.id, "employer")),
                number: facts.of(row.id, "invoice_number"),
                payment: payment.and_then(Payment::state),
                payment_day: payment.and_then(Payment::day).map(|day| day.to_string()),
                paid_by: payment
                    .and_then(Payment::payer)
                    .map(|(name, _)| name.to_owned()),
                own_share: payment
                    .and_then(Payment::payer)
                    .map(|(_, share)| crate::money::Cents::new(share).to_string()),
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
    let filed: u32 = conn
        .query_row(
            "SELECT count(*) FROM documents WHERE state = 'filed'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| CommandError::internal())?;
    let recent = conn
        .prepare(&format!(
            "SELECT id, coalesce(name, original_name) FROM documents WHERE state = 'filed' AND imported_at >= ?1
             ORDER BY imported_at DESC, id DESC LIMIT {MAX_RECENT}"
        ))
        .and_then(|mut statement| {
            statement
                .query_map([since], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .map_err(|_| CommandError::internal())?
        .into_iter()
        .map(|(id, name)| {
            Ok(FiledDocument {
                id: u32::try_from(id).map_err(|_| CommandError::internal())?,
                name,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    Ok(FiledSummary { filed, recent })
}

/// The day, amount, sender and number of every document, read in one query: the owner's value first, else the first
/// read.
struct Facts(HashMap<(i64, String), String>);

impl Facts {
    fn read(conn: &rusqlite::Connection) -> Result<Self, CommandError> {
        let mut facts = HashMap::new();
        let rows: Vec<(i64, String, String)> = conn
            .prepare(
                "SELECT document_id, field, value FROM field_values
             WHERE field IN ('sender', 'employer', 'invoice_number', 'invoice_date', 'date', 'period_to', 'period', 'gross', 'netto')
             ORDER BY reader = 'owner' DESC, id",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                    .collect::<rusqlite::Result<_>>()
            })
            .map_err(|_| CommandError::internal())?;
        for (document, field, value) in rows {
            facts.entry((document, field)).or_insert(value);
        }
        Ok(Self(facts))
    }

    fn of(&self, document: i64, field: &str) -> Option<String> {
        self.0.get(&(document, field.to_owned())).cloned()
    }

    /// The date the name carries (`naming::filling`), so the row and its name agree.
    fn day(&self, document: i64) -> Option<String> {
        self.of(document, "invoice_date")
            .or_else(|| self.of(document, "date"))
            .or_else(|| self.of(document, "period_to"))
            .or_else(|| {
                self.of(document, "period")
                    .map(|month| format!("{month}-01"))
            })
    }

    /// The gross, else the Netto. None for an amount that fits no `i32`, which the list then sorts last.
    fn cents(&self, document: i64) -> Option<i32> {
        self.of(document, "gross")
            .or_else(|| self.of(document, "netto"))
            .and_then(|cents| cents.parse::<i64>().ok())
            .and_then(|cents| i32::try_from(cents).ok())
    }
}
