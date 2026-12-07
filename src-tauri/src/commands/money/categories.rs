//! The categories of the bookings and the owner's choice of one.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{database, id32};
use crate::archive::Opened;
use crate::commands::{CommandError, with_ready};
use crate::directions::Direction;
use crate::parties::CategoryError;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    pub id: u32,
    pub name: String,
    pub direction: Direction,
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_categories(
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, categories_of)
}

#[tauri::command(async)]
#[specta::specta]
pub fn add_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    name: String,
    direction: Direction,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::add_category(conn, &name, direction.code()).map_err(refused)?;
        categories_of(conn)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn rename_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    category: u32,
    name: String,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::rename_category(conn, i64::from(category), &name).map_err(refused)?;
        categories_of(conn)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn remove_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    category: u32,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::remove_category(conn, i64::from(category)).map_err(refused)?;
        categories_of(conn)
    })
}

/// The owner's category for a booking, or with `for_party` for all of its party ("Für alle von …").
#[tauri::command(async)]
#[specta::specta]
pub fn choose_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    category: Option<u32>,
    for_party: bool,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::choose_category(
            conn,
            i64::from(booking),
            category.map(i64::from),
            for_party,
            jiff::Timestamp::now(),
        )
        .map_err(refused)
    })
}

fn categories_of(conn: &rusqlite::Connection) -> Result<Vec<CategoryRow>, CommandError> {
    conn.prepare("SELECT id, name, direction FROM categories ORDER BY direction, position, id")
        .map_err(database)?
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(database)?
        .map(|row| {
            let (id, name, direction): (i64, String, String) = row.map_err(database)?;
            Ok(CategoryRow {
                id: id32(id)?,
                name,
                direction: Direction::from_code(&direction),
            })
        })
        .collect()
}

fn refused(error: CategoryError) -> CommandError {
    match error {
        CategoryError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}
