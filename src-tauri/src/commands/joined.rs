//! The command of the picture "Zusammenhang": everything joined to a document or a booking, as the core found it.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::joined::{self, Thing, Undo};
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JoinedCard {
    /// "document:5", the key the lines name.
    pub key: String,
    pub kind: String,
    pub name: String,
    /// ISO day.
    pub day: Option<String>,
    /// "49,99 €", a booking with its sign.
    pub amount: Option<String>,
    pub document: Option<u32>,
    pub booking: Option<u32>,
    pub account: Option<u32>,
    pub party: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JoinedLine {
    pub from: String,
    pub to: String,
    pub why: String,
    pub undo_link: Option<u32>,
    pub undo_move: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JoinedRow {
    pub cards: Vec<JoinedCard>,
    pub lines: Vec<JoinedLine>,
}

/// Everything joined to a document or to a booking: exactly one of the two is given.
#[tauri::command(async)]
#[specta::specta]
pub fn joined_of(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: Option<u32>,
    booking: Option<u32>,
) -> Result<JoinedRow, CommandError> {
    let start = start_of(document, booking)?;
    super::read(&reading, &archive, |conn| joined_row(conn, start))
}

fn start_of(document: Option<u32>, booking: Option<u32>) -> Result<Thing, CommandError> {
    match (document, booking) {
        (Some(document), None) => Ok(Thing::Document(i64::from(document))),
        (None, Some(booking)) => Ok(Thing::Booking(i64::from(booking))),
        _ => Err(CommandError::refused(super::ONE_OF_THE_TWO.into())),
    }
}

pub fn joined_row(conn: &rusqlite::Connection, start: Thing) -> Result<JoinedRow, CommandError> {
    let found = joined::of(conn, start).map_err(|_| CommandError::internal())?;
    let cards = found
        .cards
        .iter()
        .map(|card| {
            Ok(JoinedCard {
                key: card.thing.key(),
                kind: card.kind.clone(),
                name: card.name.clone(),
                day: card.day.clone(),
                amount: card.cents.map(|cents| Cents::new(cents).to_string()),
                document: match card.thing {
                    Thing::Document(id) => Some(id32(id)?),
                    _ => None,
                },
                booking: match card.thing {
                    Thing::Booking(id) => Some(id32(id)?),
                    _ => None,
                },
                account: match card.thing {
                    Thing::Account(id) => Some(id32(id)?),
                    _ => None,
                },
                party: match card.thing {
                    Thing::Party(id) => Some(id32(id)?),
                    _ => None,
                },
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let lines = found
        .joins
        .iter()
        .map(|join| {
            Ok(JoinedLine {
                from: join.from.key(),
                to: join.to.key(),
                why: joined::why(&join.rule).to_owned(),
                undo_link: match join.undo {
                    Some(Undo::Link(id)) => Some(id32(id)?),
                    _ => None,
                },
                undo_move: match join.undo {
                    Some(Undo::Move(id)) => Some(id32(id)?),
                    _ => None,
                },
            })
        })
        .collect::<Result<_, CommandError>>()?;
    Ok(JoinedRow { cards, lines })
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

#[cfg(test)]
mod tests {
    #[test]
    fn joined_of_neither_a_document_nor_a_booking_is_refused() {
        for (document, booking) in [(None, None), (Some(1), Some(2))] {
            let error = super::start_of(document, booking).unwrap_err();
            assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
            assert!(error.message.contains("Buchung"), "{}", error.message);
        }
    }
}
