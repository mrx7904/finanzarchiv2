//! The commands of accounts without statements and bookings by hand (#68): "Konto anlegen …", "Startsaldo …", a
//! booking by hand with its change, its removal and "Rückgängig", and "Umbuchung nach …". Since #160 also a depot:
//! "Wert am …" and "Künftig immer".

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::hand::{self, HandError, HandKind};
use crate::money::Cents;

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

fn refused(error: HandError) -> CommandError {
    match error {
        HandError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

fn day(text: &str) -> Result<jiff::civil::Date, CommandError> {
    text.parse()
        .map_err(|_| CommandError::refused("Bitte ein Datum wählen.".to_owned()))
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

fn depot_refused(error: crate::depot::DepotError) -> CommandError {
    match error {
        crate::depot::DepotError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

/// "Konto anlegen …": an account without statements, "cash", "depot" (#160) or "other", with its opening balance on a
/// day.
#[tauri::command(async)]
#[specta::specta]
pub fn create_hand_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    name: String,
    kind: String,
    opening_cents: i32,
    opening_day: String,
) -> Result<u32, CommandError> {
    let kind = match kind.as_str() {
        "cash" => HandKind::Cash,
        "depot" => HandKind::Depot,
        _ => HandKind::Other,
    };
    with_ready(&archive, |conn| {
        hand::create_account(
            conn,
            &name,
            kind,
            Cents::new(i64::from(opening_cents)),
            day(&opening_day)?,
            jiff::Timestamp::now(),
        )
        .map_err(refused)
        .and_then(id32)
    })
}

/// "Startsaldo …": the balance an account started with, where its statements give none. Stored as the owner's value.
#[tauri::command(async)]
#[specta::specta]
pub fn set_opening_balance(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    cents: i32,
    on: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        let account = i64::from(account);
        let opening =
            crate::accounts::opening(conn, account).map_err(|_| CommandError::internal())?;
        if opening.is_some_and(|opening| !opening.by_owner) {
            return Err(CommandError::refused(
                "Der Startsaldo kommt vom ersten Kontoauszug.".to_owned(),
            ));
        }
        crate::accounts::set_opening(conn, account, day(&on)?, Cents::new(i64::from(cents)))
            .map_err(|_| CommandError::internal())
    })
}

/// A booking by hand as the window sends it: money in positive, money out negative.
#[derive(Debug, Clone, Deserialize, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HandBookingInput {
    /// ISO day.
    pub day: String,
    pub cents: i32,
    pub party: String,
    pub purpose: String,
    pub category: Option<u32>,
}

impl HandBookingInput {
    fn booking(&self) -> hand::Booking {
        hand::Booking {
            day: self.day.clone(),
            cents: i64::from(self.cents),
            party: self.party.clone(),
            purpose: self.purpose.clone(),
            category: self.category.map(i64::from),
        }
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn add_hand_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    booking: HandBookingInput,
) -> Result<u32, CommandError> {
    with_ready(&archive, |conn| {
        hand::add(
            conn,
            i64::from(account),
            &booking.booking(),
            jiff::Timestamp::now(),
        )
        .map_err(refused)
        .and_then(id32)
    })
}

/// Changes a booking by hand; returns the change for "Rückgängig".
#[tauri::command(async)]
#[specta::specta]
pub fn change_hand_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    id: u32,
    booking: HandBookingInput,
) -> Result<u32, CommandError> {
    with_ready(&archive, |conn| {
        hand::change(
            conn,
            i64::from(id),
            &booking.booking(),
            jiff::Timestamp::now(),
        )
        .map_err(refused)
        .and_then(id32)
    })
}

/// What goes with an account without statements: its bookings by hand and its moves.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountRemoval {
    pub bookings: u32,
    pub moves: u32,
}

impl From<hand::Removal> for AccountRemoval {
    fn from(removal: hand::Removal) -> Self {
        let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
        Self {
            bookings: count(removal.bookings),
            moves: count(removal.moves),
        }
    }
}

/// What "Konto entfernen …" would take with it, for its question (#123).
#[tauri::command(async)]
#[specta::specta]
pub fn hand_account_removal(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
) -> Result<AccountRemoval, CommandError> {
    with_ready(&archive, |conn| {
        hand::removal_of(conn, i64::from(account))
            .map(AccountRemoval::from)
            .map_err(refused)
    })
}

/// "Konto entfernen …": an account without statements goes with its bookings by hand and its moves (#123).
#[tauri::command(async)]
#[specta::specta]
pub fn remove_hand_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
) -> Result<AccountRemoval, CommandError> {
    with_ready(&archive, |conn| {
        let removal = hand::remove_account(conn, i64::from(account)).map_err(refused)?;
        // A document linked to a booking that went looks for its booking again.
        crate::links::find(conn, jiff::Timestamp::now()).map_err(|_| CommandError::internal())?;
        Ok(AccountRemoval::from(removal))
    })
}

/// Removes a booking by hand; returns the change for "Rückgängig".
#[tauri::command(async)]
#[specta::specta]
pub fn remove_hand_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    id: u32,
) -> Result<u32, CommandError> {
    with_ready(&archive, |conn| {
        hand::remove(conn, i64::from(id), jiff::Timestamp::now())
            .map_err(refused)
            .and_then(id32)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn undo_hand_change(
    archive: State<'_, Arc<Mutex<Opened>>>,
    change: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        hand::undo(conn, i64::from(change), jiff::Timestamp::now()).map_err(refused)
    })
}

/// "Umbuchung nach …": a booking of a statement moved money into an account without statements. Returns the pair,
/// which `undo_move` takes back. With `always` ("Künftig immer", #160) later bookings to the same payee are moved
/// there by themselves, those already in the archive at once; taking the pair back ends that rule.
#[tauri::command(async)]
#[specta::specta]
pub fn move_to_hand_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    account: u32,
    always: bool,
) -> Result<u32, CommandError> {
    with_ready(&archive, |conn| {
        let (booking, account, now) = (
            i64::from(booking),
            i64::from(account),
            jiff::Timestamp::now(),
        );
        if always {
            // Asked first, so a booking without a payee is not moved without its rule.
            crate::depot::can_always(conn, booking).map_err(depot_refused)?;
        }
        let pair = hand::move_to(conn, booking, account, now).map_err(refused)?;
        if always {
            crate::depot::always(conn, booking, account, pair, now).map_err(depot_refused)?;
            crate::depot::apply_rules(conn, now).map_err(|_| CommandError::internal())?;
        }
        id32(pair)
    })
}

/// "Wert am …" (#160): what a depot is worth at the end of a day, whole cents, a value of the owner. A value of the
/// same day is replaced.
#[tauri::command(async)]
#[specta::specta]
pub fn set_depot_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    cents: i32,
    on: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::depot::set_value(
            conn,
            i64::from(account),
            day(&on)?,
            Cents::new(i64::from(cents)),
            jiff::Timestamp::now(),
        )
        .map_err(depot_refused)
    })
}

/// Takes the value of a depot on a day away again (#160).
#[tauri::command(async)]
#[specta::specta]
pub fn remove_depot_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    on: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::depot::remove_value(conn, i64::from(account), day(&on)?).map_err(depot_refused)
    })
}
