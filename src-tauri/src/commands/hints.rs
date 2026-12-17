//! The commands of the savings hints: the hints the owner did not dismiss, and dismissing one.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{CommandError, with_change, with_ready};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::hints::{self, Hint};
use crate::money::Cents;

/// `key` and `numbers` go back with "Ausblenden".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HintRow {
    pub kind: hints::Kind,
    pub key: String,
    pub numbers: String,
    pub subject: String,
    pub line: String,
    pub cents: i32,
    pub text: String,
    pub bookings: Vec<u32>,
    pub documents: Vec<u32>,
}

/// The hints the owner did not dismiss.
#[tauri::command(async)]
#[specta::specta]
pub fn list_hints(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<HintRow>, CommandError> {
    let today = crate::days::local_today();
    with_ready(&archive, |conn| {
        hints::found(conn, today)
            .map_err(|_| CommandError::internal())?
            .iter()
            .map(row)
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn undismiss_hint(
    archive: State<'_, Arc<Mutex<Opened>>>,
    key: String,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::UndismissHint, |conn| {
        hints::undismiss(conn, &key).map_err(|_| CommandError::internal())
    })
}

/// "Ausblenden": the hint stays away until its numbers change.
#[tauri::command(async)]
#[specta::specta]
pub fn dismiss_hint(
    archive: State<'_, Arc<Mutex<Opened>>>,
    key: String,
    numbers: String,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::DismissHint, |conn| {
        hints::dismiss(conn, &key, &numbers, jiff::Timestamp::now())
            .map_err(|_| CommandError::internal())
    })
}

pub fn row(hint: &Hint) -> Result<HintRow, CommandError> {
    Ok(HintRow {
        kind: hint.kind,
        key: hint.key.clone(),
        numbers: hint.numbers.clone(),
        subject: hint.subject.clone(),
        line: hint.line.clone(),
        cents: i32::try_from(hint.cents).map_err(|_| CommandError::internal())?,
        text: Cents::new(hint.cents).to_string(),
        bookings: ids_of(&hint.bookings)?,
        documents: ids_of(&hint.documents)?,
    })
}

fn ids_of(stored: &[i64]) -> Result<Vec<u32>, CommandError> {
    stored
        .iter()
        .map(|id| u32::try_from(*id).map_err(|_| CommandError::internal()))
        .collect()
}
