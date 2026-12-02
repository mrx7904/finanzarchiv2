//! The commands of "Von jemand anderem bezahlt …" (#166): what the dialog offers for an invoice, the owner's decision
//! and "Rückgängig". The persons, the transfers, the ticks and the share all come from `crate::paid_by`.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::money::Cents;
use crate::paid_by::{self, MarkError};

/// A transfer of the owner to a person, a row to tick.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidByTransfer {
    pub booking: u32,
    /// ISO day.
    pub day: String,
    /// What of the transfer no other invoice took, "250,00 €".
    pub amount: String,
    pub purpose: String,
    /// Whether the archive ticks it first.
    pub ticked: bool,
}

/// A private person the owner transferred money to, with the transfers in the window of the invoice.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidByPerson {
    pub party: u32,
    pub name: String,
    pub transfers: Vec<PaidByTransfer>,
}

/// What the dialog shows for an invoice.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidByOffer {
    /// The gross of the invoice, "1.000,00 €".
    pub gross: String,
    pub persons: Vec<PaidByPerson>,
    /// The person chosen first: the only one with transfers in the window.
    pub suggested: Option<u32>,
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

pub fn offer_row(conn: &rusqlite::Connection, document: i64) -> Result<PaidByOffer, CommandError> {
    let offer = paid_by::offer(conn, document)
        .map_err(|_| CommandError::internal())?
        .ok_or_else(|| CommandError::refused(paid_by::Refused::Invoice.to_string()))?;
    Ok(PaidByOffer {
        gross: Cents::new(offer.gross).to_string(),
        persons: offer
            .persons
            .into_iter()
            .map(|person| {
                Ok(PaidByPerson {
                    party: id32(person.party)?,
                    name: person.name,
                    transfers: person
                        .transfers
                        .into_iter()
                        .map(|transfer| {
                            Ok(PaidByTransfer {
                                booking: id32(transfer.booking)?,
                                day: transfer.day,
                                amount: Cents::new(transfer.free).to_string(),
                                purpose: transfer.purpose,
                                ticked: transfer.ticked,
                            })
                        })
                        .collect::<Result<_, CommandError>>()?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        suggested: offer.suggested.map(id32).transpose()?,
    })
}

/// The persons and their transfers for "Von jemand anderem bezahlt …" of an invoice.
#[tauri::command(async)]
#[specta::specta]
pub fn paid_by_offer(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
) -> Result<PaidByOffer, CommandError> {
    super::read(&reading, &archive, |conn| {
        offer_row(conn, i64::from(document))
    })
}

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    run(ready.connection())
}

/// The owner's decision: this person paid the invoice, and the ticked transfers gave money back for it.
#[tauri::command(async)]
#[specta::specta]
pub fn mark_paid_by(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    party: u32,
    bookings: Vec<u32>,
) -> Result<(), CommandError> {
    let bookings: Vec<i64> = bookings.into_iter().map(i64::from).collect();
    with_ready(&archive, |conn| {
        paid_by::mark(
            conn,
            i64::from(document),
            i64::from(party),
            &bookings,
            jiff::Timestamp::now(),
        )
        .map(|_| ())
        .map_err(|error| match error {
            MarkError::Refused(refused) => CommandError::refused(refused.to_string()),
            MarkError::Database(_) => CommandError::internal(),
        })
    })
}

/// "Rückgängig" of "bezahlt von …": the invoice is open again, its transfers are free.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_paid_by(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        paid_by::undo(conn, i64::from(document), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(|_| CommandError::internal())
    })
}

/// "Bezahlt über ein Konto ohne Auszüge" (#167): the owner says an account the archive has no statements of paid
/// the invoice. It counts as paid, and its amount as spending on the day of the invoice.
#[tauri::command(async)]
#[specta::specta]
pub fn mark_paid_outside(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::paid_outside::mark(conn, i64::from(document), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(|error| match error {
                crate::paid_outside::MarkError::Refused(refused) => {
                    CommandError::refused(refused.to_string())
                }
                crate::paid_outside::MarkError::Database(_) => CommandError::internal(),
            })
    })
}

/// "Rückgängig" of "Bezahlt über ein Konto ohne Auszüge": the invoice is open again.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_paid_outside(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::paid_outside::undo(conn, i64::from(document), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(|_| CommandError::internal())
    })
}
