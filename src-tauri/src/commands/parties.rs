//! The commands of the page "Partner" (#66): the parties with their spellings, renaming, the owner's category, joining,
//! parting and "Rückgängig". The rules stand in `knowledge/decision-parties.md`.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::parties::{self, overview};

/// A party in the list of "Partner".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PartyRow {
    pub id: u32,
    pub name: String,
    pub category: Option<u32>,
    /// "owner" or "model" (FA-46), null without a category.
    pub category_by: Option<String>,
    pub bookings: u32,
    pub documents: u32,
    pub spellings: Vec<String>,
}

/// A spelling of a party, with the bookings and documents it was seen on.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpellingRow {
    pub id: u32,
    pub spelling: String,
    pub bookings: u32,
    pub documents: u32,
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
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

pub fn rows(conn: &rusqlite::Connection) -> Result<Vec<PartyRow>, CommandError> {
    overview::list(conn)
        .map_err(database)?
        .into_iter()
        .map(|line| {
            Ok(PartyRow {
                id: id32(line.id)?,
                name: line.name,
                category: line.category.map(id32).transpose()?,
                category_by: line.category_by,
                bookings: line.bookings,
                documents: line.documents,
                spellings: line.spellings,
            })
        })
        .collect()
}

/// The parties that hold a spelling, a booking or a document, by name.
#[tauri::command(async)]
#[specta::specta]
pub fn list_parties(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<PartyRow>, CommandError> {
    super::read(&reading, &archive, rows)
}

/// The spellings of a party with where each was seen.
#[tauri::command(async)]
#[specta::specta]
pub fn party_spellings(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    party: u32,
) -> Result<Vec<SpellingRow>, CommandError> {
    super::read(&reading, &archive, |conn| {
        overview::spellings(conn, i64::from(party))
            .map_err(database)?
            .into_iter()
            .map(|one| {
                Ok(SpellingRow {
                    id: id32(one.id)?,
                    spelling: one.spelling,
                    bookings: one.bookings,
                    documents: one.documents,
                })
            })
            .collect()
    })
}

/// "Umbenennen …" of a party.
#[tauri::command(async)]
#[specta::specta]
pub fn rename_party(
    archive: State<'_, Arc<Mutex<Opened>>>,
    party: u32,
    name: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        overview::rename(conn, i64::from(party), &name).map_err(|error| match error {
            overview::RenameError::Empty => CommandError::refused(error.to_string()),
            overview::RenameError::Database => CommandError::internal(),
        })
    })
}

/// The owner's category of a party, also none.
#[tauri::command(async)]
#[specta::specta]
pub fn set_party_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    party: u32,
    category: Option<u32>,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        overview::set_category(
            conn,
            i64::from(party),
            category.map(i64::from),
            jiff::Timestamp::now(),
        )
        .map_err(database)
    })
}

/// "Zusammenführen …": `from` goes into `into`, whose name and category stay. Returns the decision for "Rückgängig".
#[tauri::command(async)]
#[specta::specta]
pub fn merge_parties(
    archive: State<'_, Arc<Mutex<Opened>>>,
    from: u32,
    into: u32,
) -> Result<u32, CommandError> {
    if from == into {
        return Err(CommandError::refused(
            "Ein Partner lässt sich nicht mit sich selbst zusammenführen.".into(),
        ));
    }
    with_ready(&archive, |conn| {
        id32(
            parties::merge(
                conn,
                i64::from(from),
                i64::from(into),
                jiff::Timestamp::now(),
            )
            .map_err(database)?,
        )
    })
}

/// "Schreibweise abtrennen": the spelling becomes a party of its own. Returns the decision for "Rückgängig".
#[tauri::command(async)]
#[specta::specta]
pub fn split_spelling(
    archive: State<'_, Arc<Mutex<Opened>>>,
    spelling: u32,
) -> Result<u32, CommandError> {
    with_ready(&archive, |conn| {
        id32(parties::split(conn, i64::from(spelling), jiff::Timestamp::now()).map_err(database)?)
    })
}

/// "Rückgängig" of a join or a parting.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_party_change(
    archive: State<'_, Arc<Mutex<Opened>>>,
    change: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        parties::undo(conn, i64::from(change), jiff::Timestamp::now())
            .map_err(database)
            .map(|_| ())
    })
}
