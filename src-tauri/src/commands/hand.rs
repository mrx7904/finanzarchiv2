//! The commands of accounts without statements and bookings by hand: "Konto anlegen …", "Startsaldo …", a booking by
//! hand with its change, its removal and "Rückgängig", "Umbuchung nach …", and of a depot "Wert am …", a value changed
//! or removed, "Künftig immer" and "Nein" to a proposed deposit.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::{CommandError, with_change, with_ready};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::id32;
use crate::hand::{self, HandError, HandKind};
use crate::money::Cents;

/// Money in positive, money out negative.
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

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountRemoval {
    pub bookings: u32,
    pub moves: u32,
}

impl From<hand::Removal> for AccountRemoval {
    fn from(removal: hand::Removal) -> Self {
        // A count of rows is never below zero, and one beyond the type shows as the largest.
        let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
        Self {
            bookings: count(removal.bookings),
            moves: count(removal.moves),
        }
    }
}

/// An account "Konto anlegen …" makes, of a kind without statements, with its opening balance on a day. For a depot
/// `opening_cents` is what it was worth that day, its first value.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HandAccount {
    pub name: String,
    pub kind: HandKind,
    pub opening_cents: i32,
    pub opening_day: String,
}

/// "Konto anlegen …": an account without statements.
#[tauri::command(async)]
#[specta::specta]
pub fn create_hand_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: HandAccount,
) -> Result<u32, CommandError> {
    with_change(&archive, Actor::Window, Action::CreateHandAccount, |conn| {
        let made = hand::NewAccount {
            name: &account.name,
            kind: account.kind,
            opening: Cents::new(i64::from(account.opening_cents)),
            day: day_of(&account.opening_day)?,
        };
        hand::create_account(conn, &made, jiff::Timestamp::now())
            .map_err(refused)
            .and_then(|id| id32(id))
    })
}

/// "Startsaldo …": the balance an account started with. Refused where its statements give one.
#[tauri::command(async)]
#[specta::specta]
pub fn set_opening_balance(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    cents: i32,
    on: String,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::SetOpeningBalance, |conn| {
        let opening = Cents::new(i64::from(cents));
        crate::accounts::set_owners_opening(conn, i64::from(account), day_of(&on)?, opening)
            .map_err(|error| match error {
                crate::accounts::OpeningError::Database(_) => CommandError::internal(),
                other => CommandError::refused(other.to_string()),
            })
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn add_hand_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    booking: HandBookingInput,
) -> Result<u32, CommandError> {
    with_change(&archive, Actor::Window, Action::AddHandBooking, |conn| {
        hand::add(
            conn,
            i64::from(account),
            &booking.booking(),
            jiff::Timestamp::now(),
        )
        .map_err(refused)
        .and_then(|id| id32(id))
    })
}

/// Returns the change for "Rückgängig".
#[tauri::command(async)]
#[specta::specta]
pub fn change_hand_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    id: u32,
    booking: HandBookingInput,
) -> Result<u32, CommandError> {
    with_change(&archive, Actor::Window, Action::ChangeHandBooking, |conn| {
        hand::change(
            conn,
            i64::from(id),
            &booking.booking(),
            jiff::Timestamp::now(),
        )
        .map_err(refused)
        .and_then(|id| id32(id))
    })
}

/// What "Konto entfernen …" would take with it, for its question.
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

/// "Konto entfernen …": an account without statements goes with its bookings by hand and its moves.
#[tauri::command(async)]
#[specta::specta]
pub fn remove_hand_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
) -> Result<AccountRemoval, CommandError> {
    with_change(&archive, Actor::Window, Action::RemoveHandAccount, |conn| {
        let removal = hand::remove_account(conn, i64::from(account)).map_err(refused)?;
        // A document linked to a booking that went looks for its booking again.
        crate::links::find(conn, jiff::Timestamp::now()).map_err(|_| CommandError::internal())?;
        Ok(AccountRemoval::from(removal))
    })
}

/// Returns the change for "Rückgängig".
#[tauri::command(async)]
#[specta::specta]
pub fn remove_hand_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    id: u32,
) -> Result<u32, CommandError> {
    with_change(&archive, Actor::Window, Action::RemoveHandBooking, |conn| {
        hand::remove(conn, i64::from(id), jiff::Timestamp::now())
            .map_err(refused)
            .and_then(|id| id32(id))
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn undo_hand_change(
    archive: State<'_, Arc<Mutex<Opened>>>,
    change: u32,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::UndoHandChange, |conn| {
        hand::undo(conn, i64::from(change), jiff::Timestamp::now()).map_err(refused)
    })
}

/// Whether a move holds for this booking alone or also for the later bookings to its payee.
#[derive(Debug, Clone, Copy, serde::Deserialize, specta::Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Moving {
    Once,
    Always,
}

/// "Umbuchung nach …": a booking of a statement moved money into an account without statements. Returns the pair,
/// which `undo_move` takes back. `Always` ("Künftig immer") moves later bookings to the same payee there by
/// themselves, those already in the archive at once; taking the pair back ends that rule.
#[tauri::command(async)]
#[specta::specta]
pub fn move_to_hand_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    account: u32,
    moving: Moving,
) -> Result<u32, CommandError> {
    with_change(&archive, Actor::Window, Action::MoveToHandAccount, |conn| {
        let asked = crate::depot::MoveAsked {
            booking: i64::from(booking),
            account: i64::from(account),
            always: moving == Moving::Always,
        };
        let pair =
            crate::depot::move_by_owner(conn, asked, jiff::Timestamp::now()).map_err(|error| {
                match error {
                    crate::depot::MoveError::Hand(error) => refused(error),
                    crate::depot::MoveError::Depot(error) => depot_refused(error),
                }
            })?;
        id32(pair)
    })
}

/// "Wert am …": what a depot is worth at the end of a day, in whole cents. A value of the same day is replaced.
#[tauri::command(async)]
#[specta::specta]
pub fn set_depot_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    cents: i32,
    on: String,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::SetDepotValue, |conn| {
        let value = crate::depot::Valued {
            day: day_of(&on)?,
            worth: Cents::new(i64::from(cents)),
        };
        crate::depot::set_value(conn, i64::from(account), value, jiff::Timestamp::now())
            .map_err(depot_refused)
    })
}

/// The value of a depot of the day `from` becomes `cents` on the day `on`, both ISO days.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DepotValueChange {
    pub from: String,
    pub cents: i32,
    pub on: String,
}

/// A value of a depot changed to another amount or day. A value the new day already has is replaced.
#[tauri::command(async)]
#[specta::specta]
pub fn change_depot_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    change: DepotValueChange,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::ChangeDepotValue, |conn| {
        let changed = crate::depot::Changed {
            from: day_of(&change.from)?,
            to: crate::depot::Valued {
                day: day_of(&change.on)?,
                worth: Cents::new(i64::from(change.cents)),
            },
        };
        crate::depot::change_value(conn, i64::from(account), changed, jiff::Timestamp::now())
            .map_err(depot_refused)
    })
}

/// "Nein" to a proposed deposit: the booking is not proposed to this depot again.
#[tauri::command(async)]
#[specta::specta]
pub fn decline_depot_deposit(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    booking: u32,
) -> Result<(), CommandError> {
    with_change(
        &archive,
        Actor::Window,
        Action::DeclineDepotDeposit,
        |conn| {
            let now = jiff::Timestamp::now();
            crate::depot::deposits::decline(conn, i64::from(account), i64::from(booking), now)
                .map_err(depot_refused)
        },
    )
}

/// "Rückgängig" of a "Nein" to a proposed deposit: the booking is proposed to this depot again.
#[tauri::command(async)]
#[specta::specta]
pub fn ask_depot_deposit_again(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    booking: u32,
) -> Result<(), CommandError> {
    with_change(
        &archive,
        Actor::Window,
        Action::AskDepotDepositAgain,
        |conn| {
            crate::depot::deposits::ask_again(conn, i64::from(account), i64::from(booking))
                .map_err(depot_refused)
        },
    )
}

#[tauri::command(async)]
#[specta::specta]
pub fn remove_depot_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    on: String,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::RemoveDepotValue, |conn| {
        crate::depot::remove_value(conn, i64::from(account), day_of(&on)?).map_err(depot_refused)
    })
}

fn refused(error: HandError) -> CommandError {
    match error {
        HandError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

fn day_of(text: &str) -> Result<jiff::civil::Date, CommandError> {
    text.parse().map_err(|_| refused(HandError::Day))
}

fn depot_refused(error: crate::depot::DepotError) -> CommandError {
    match error {
        crate::depot::DepotError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_of_account_that_is_none_is_refused_and_not_other() {
        assert_eq!(
            serde_json::from_value::<HandKind>("other".into()).unwrap(),
            HandKind::Other
        );
        assert!(serde_json::from_value::<HandKind>("bargeld".into()).is_err());
        assert_eq!(
            serde_json::to_value(HandKind::Depot).unwrap(),
            "depot",
            "the word it was sent as before"
        );
    }

    #[test]
    fn a_move_is_sent_as_once_or_always() {
        for (moving, text) in [(Moving::Once, "once"), (Moving::Always, "always")] {
            assert_eq!(
                serde_json::from_value::<Moving>(text.into()).unwrap(),
                moving
            );
        }
    }
}
