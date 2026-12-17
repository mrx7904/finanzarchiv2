//! The page "Bestellungen": "Rechnung zuordnen …" and "Braucht keine Rechnung".

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::{CommandError, with_change, with_ready};
use crate::commands::{OrInternal, id32};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceCandidate {
    pub document: u32,
    pub name: String,
    pub gross: Option<String>,
    /// ISO day.
    pub day: Option<String>,
}

/// "Braucht keine Rechnung" (`needs` false) and its undoing (`needs` true).
#[tauri::command(async)]
#[specta::specta]
pub fn set_order_needs_invoice(
    archive: State<'_, Arc<Mutex<Opened>>>,
    order: u32,
    needs: bool,
) -> Result<(), CommandError> {
    with_change(
        &archive,
        Actor::Window,
        Action::SetOrderNeedsInvoice,
        |conn| {
            crate::orders::set_needs_invoice(conn, i64::from(order), needs, jiff::Timestamp::now())
                .or_internal()?
                .then_some(())
                .ok_or_else(|| CommandError::not_found("Die Bestellung gibt es nicht."))
        },
    )
}

/// The invoices no order holds, the likeliest for this order first.
#[tauri::command(async)]
#[specta::specta]
pub fn order_invoice_candidates(
    archive: State<'_, Arc<Mutex<Opened>>>,
    order: u32,
) -> Result<Vec<InvoiceCandidate>, CommandError> {
    with_ready(&archive, |conn| {
        crate::orders::candidates(conn, i64::from(order))
            .or_internal()?
            .into_iter()
            .map(|candidate| {
                Ok(InvoiceCandidate {
                    document: id32(candidate.document)?,
                    name: candidate.name,
                    gross: candidate.gross.map(|cents| cents.to_string()),
                    day: candidate.day,
                })
            })
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn assign_order_invoice(
    archive: State<'_, Arc<Mutex<Opened>>>,
    order: u32,
    document: u32,
) -> Result<(), CommandError> {
    with_change(
        &archive,
        Actor::Window,
        Action::AssignOrderInvoice,
        |conn| {
            crate::orders::assign(conn, i64::from(order), i64::from(document))
                .or_internal()?
                .then_some(())
                .ok_or_else(|| {
                    CommandError::not_found("Die Bestellung oder die Rechnung gibt es nicht.")
                })
        },
    )
}
