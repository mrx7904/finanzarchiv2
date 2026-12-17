//! The categories of the bookings and the owner's choice of one.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::{CommandError, with_change, with_ready};
use crate::commands::{OrInternal, id32};
use crate::directions::Direction;
use crate::parties::CategoryError;
use crate::parties::Scope;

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
    with_change(&archive, Actor::Window, Action::AddCategory, |conn| {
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
    with_change(&archive, Actor::Window, Action::RenameCategory, |conn| {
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
    with_change(&archive, Actor::Window, Action::RemoveCategory, |conn| {
        crate::parties::remove_category(conn, i64::from(category)).map_err(refused)?;
        categories_of(conn)
    })
}

/// The owner's category for a booking, or for all of its party.
#[tauri::command(async)]
#[specta::specta]
pub fn choose_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    category: Option<u32>,
    scope: Scope,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::ChooseCategory, |conn| {
        let choice = crate::parties::Choice {
            category: category.map(i64::from),
            scope,
        };
        crate::parties::choose_category(conn, i64::from(booking), choice, jiff::Timestamp::now())
            .map_err(refused)
    })
}

fn categories_of(conn: &rusqlite::Connection) -> Result<Vec<CategoryRow>, CommandError> {
    crate::parties::list_categories(conn)
        .or_internal()?
        .into_iter()
        .map(|category| {
            Ok(CategoryRow {
                id: id32(category.id)?,
                name: category.name,
                direction: category.direction,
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
