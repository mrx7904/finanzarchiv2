//! "Ändern" of a read value, "Art ändern …" and "Wert hinzufügen".

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::detail::{DocumentDetail, FIELDS, detail};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::OrInternal;
use crate::commands::{CommandError, with_change, with_ready};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FieldChoice {
    pub field: String,
    pub name: String,
}

/// "Ändern" of a value: the owner's value, parsed as in "Prüfen"; the document is checked again. Returns the values
/// as they stand now.
#[tauri::command(async)]
#[specta::specta]
pub fn correct_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    field: String,
    text: String,
) -> Result<DocumentDetail, CommandError> {
    with_change(&archive, Actor::Window, Action::CorrectValue, |conn| {
        crate::corrections::correct(
            conn,
            i64::from(document),
            &field,
            &text,
            jiff::Timestamp::now(),
        )
        .map_err(refused_or_internal)?;
        detail(conn, i64::from(document))
    })
}

/// "Rückgängig" of a correction: the read value counts again.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_correction(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    field: String,
) -> Result<DocumentDetail, CommandError> {
    with_change(&archive, Actor::Window, Action::UndoCorrection, |conn| {
        crate::corrections::undo(conn, i64::from(document), &field, jiff::Timestamp::now())
            .map_err(refused_or_internal)?;
        detail(conn, i64::from(document))
    })
}

/// "Art ändern …": the document becomes the kind and is read and checked again.
#[tauri::command(async)]
#[specta::specta]
pub fn change_kind(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    kind: crate::kinds::Kind,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::ChangeKind, |conn| {
        crate::corrections::change_kind(conn, i64::from(document), kind, jiff::Timestamp::now())
            .map(|_| ())
            .map_err(refused_or_internal)
    })
}

/// "Art ändern …" of several documents in one transaction. A document refused keeps its kind and the others change;
/// the answer is what the window says then, `None` when all changed.
#[tauri::command(async)]
#[specta::specta]
pub fn change_kinds(
    archive: State<'_, Arc<Mutex<Opened>>>,
    documents: Vec<u32>,
    kind: crate::kinds::Kind,
) -> Result<Option<String>, CommandError> {
    let ids: Vec<i64> = documents.iter().copied().map(i64::from).collect();
    with_change(&archive, Actor::Window, Action::ChangeKinds, |conn| {
        let refused = crate::corrections::change_kinds(conn, &ids, kind, jiff::Timestamp::now())
            .map_err(refused_or_internal)?;
        let said = crate::corrections::kinds_unchanged(&refused, ids.len());
        // When every one was refused, the reason is the answer, not that nothing changed.
        match said {
            Some(said) if refused.len() == ids.len() => Err(CommandError::refused(said)),
            said => Ok(said),
        }
    })
}

/// The fields of the document's kind that the window can show, for "Wert hinzufügen".
#[tauri::command(async)]
#[specta::specta]
pub fn document_fields(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<Vec<FieldChoice>, CommandError> {
    with_ready(&archive, |conn| {
        let fields = crate::corrections::fields(conn, i64::from(document)).or_internal()?;
        Ok(fields
            .into_iter()
            .filter_map(|(field, _)| {
                FIELDS
                    .iter()
                    .find(|known| known.key == field)
                    .map(|known| FieldChoice {
                        field: field.to_owned(),
                        name: known.name.to_owned(),
                    })
            })
            .collect())
    })
}

/// "Zur Frage": the reason a waiting document is asked about first in "Prüfen", none for any other.
#[tauri::command(async)]
#[specta::specta]
pub fn document_question(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<Option<String>, CommandError> {
    with_ready(&archive, |conn| {
        crate::corrections::first_question(conn, i64::from(document)).or_internal()
    })
}

fn refused_or_internal(error: crate::review::AnswerError) -> CommandError {
    match error {
        crate::review::AnswerError::Refused(refused) => CommandError::refused(refused.to_string()),
        crate::review::AnswerError::Database(_) => CommandError::internal(),
    }
}
