//! A command that changes the archive runs as one change of the log, and says when nothing changed. Here too stand
//! the generic "Rückgängig" of a change and a booking taking the category of its party again.

use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use rusqlite::Connection;
use tauri::State;

use super::{CommandError, with_ready};
use crate::archive::Opened;
use crate::changes::{self, Action, Actor, KeepError, Kept, Made, UndoError};
use crate::parties::CategoryError;

/// Runs `run` on the archive as one change `actor` made. That nothing changed is an answer of its own, never "ok",
/// but for an action that reaches outside the archive, whose rows do not tell all it did.
pub(crate) fn with_change<T>(
    archive: &Mutex<Opened>,
    actor: Actor<'_>,
    action: Action,
    run: impl FnOnce(&Connection) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    with_ready(archive, |conn| {
        change_on(conn, actor, action, run).map(|(_, value)| value)
    })
}

/// As [`with_change`] on a connection already held, with the entry of the log that holds the change: the one
/// "Rückgängig" takes. `None` only for an action outside the archive that changed no row.
pub(crate) fn change_on<T>(
    conn: &Connection,
    actor: Actor<'_>,
    action: Action,
    run: impl FnOnce(&Connection) -> Result<T, CommandError>,
) -> Result<(Option<i64>, T), CommandError> {
    let made = Made {
        action,
        actor,
        at: Timestamp::now(),
        summary: None,
    };
    let kept = changes::keep(conn, made, run).map_err(|error| match error {
        KeepError::Change(error) => error,
        KeepError::Log(_) | KeepError::Nested => CommandError::internal(),
    })?;
    match kept {
        Kept::Changed { change, value } => Ok((Some(change), value)),
        Kept::Unchanged { value } if action.reaches_outside() => Ok((None, value)),
        Kept::Unchanged { .. } => Err(CommandError::unchanged()),
    }
}

/// "Rückgängig" of any change the log holds: every row it touched comes back as it stood, or nothing does.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_change(
    archive: State<'_, Arc<Mutex<Opened>>>,
    change: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| undo_on(conn, i64::from(change)))
}

/// "Wie der Partner": the booking takes the category of its party again.
#[tauri::command(async)]
#[specta::specta]
pub fn booking_follows_party(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::FollowParty, |conn| {
        follow_party(conn, i64::from(booking))
    })
}

fn undo_on(conn: &Connection, change: i64) -> Result<(), CommandError> {
    let undone = changes::undo(conn, change, Actor::Window, Timestamp::now());
    undone.map(|_| ()).map_err(|error| match error {
        UndoError::NotFound => CommandError::not_found(&error.to_string()),
        UndoError::Nested | UndoError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    })
}

fn follow_party(conn: &Connection, booking: i64) -> Result<(), CommandError> {
    crate::parties::follow_party(conn, booking, Timestamp::now()).map_err(|error| match error {
        CategoryError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    })
}

#[cfg(test)]
mod tests;
