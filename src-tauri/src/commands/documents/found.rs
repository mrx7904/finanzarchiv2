//! What is found about documents: the search of Dokumente, the quick search, and the checks of one for "Warum?".

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::{CommandError, NO_DOCUMENT, Reading, read, with_change, with_ready};
use crate::documents::DocumentState;

/// A document found by the search of Dokumente, with the line of a page that matched.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub document: u32,
    pub page: Option<u32>,
    pub line: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CheckRow {
    /// The stable id, for example `check:agree`.
    pub check: String,
    pub field: Option<String>,
    pub passed: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChecks {
    pub state: DocumentState,
    /// The rule that filed it, null when it waits or was never checked.
    pub rule: Option<String>,
    /// UTC, ISO 8601.
    pub decided_at: Option<String>,
    /// The failed checks first.
    pub checks: Vec<CheckRow>,
}

/// A hit of the quick search: what it is called, one line beside it, and its number.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuickHit {
    pub id: u32,
    pub name: String,
    pub detail: Option<String>,
}

/// At most 20 hits per group.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuickHits {
    pub documents: Vec<QuickHit>,
    pub accounts: Vec<QuickHit>,
    pub parties: Vec<QuickHit>,
    pub bookings: Vec<QuickHit>,
}

/// The search of Dokumente: by name, sender, number, amount and the text of the pages.
#[tauri::command(async)]
#[specta::specta]
pub fn search_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
    text: String,
) -> Result<Vec<SearchHit>, CommandError> {
    read(&reading, &archive, |conn| {
        crate::search::documents(conn, &text, crate::search::MAX_DOCUMENTS)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|hit| {
                Ok(SearchHit {
                    document: u32::try_from(hit.document).map_err(|_| CommandError::internal())?,
                    page: hit.page,
                    line: hit.line,
                })
            })
            .collect()
    })
}

/// The quick search asks the core: the folded text of new bookings is kept first on the writing connection, then the
/// search runs on the reading one.
#[tauri::command(async)]
#[specta::specta]
pub fn quick_search(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
    text: String,
) -> Result<QuickHits, CommandError> {
    remember_new_bookings(&archive);
    read(&reading, &archive, |conn| {
        let found =
            crate::search::quick::search(conn, &text).map_err(|_| CommandError::internal())?;
        Ok(QuickHits {
            documents: quick_hits(found.documents)?,
            accounts: quick_hits(found.accounts)?,
            parties: quick_hits(found.parties)?,
            bookings: quick_hits(found.bookings)?,
        })
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn document_checks(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentChecks, CommandError> {
    with_ready(&archive, |conn| checks_of(conn, i64::from(document)))
}

/// "Rückgängig": the document that was filed by itself waits for the owner again.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_filing(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentChecks, CommandError> {
    with_change(&archive, Actor::Window, Action::UndoFiling, |conn| {
        crate::checks::undo(conn, i64::from(document), jiff::Timestamp::now())
            .map_err(|_| CommandError::internal())?;
        checks_of(conn, i64::from(document))
    })
}

/// A search goes on without the text of the newest bookings where it could not be kept.
fn remember_new_bookings(archive: &Mutex<Opened>) {
    let opened = crate::archive::lock(archive);
    if let Opened::Ready(ready) = &*opened
        && crate::search::quick::fill(ready.connection()).is_err()
    {
        crate::log::problem("Der Text neuer Buchungen ließ sich für die Suche nicht merken");
    }
}

fn quick_hits(found: Vec<crate::search::quick::Named>) -> Result<Vec<QuickHit>, CommandError> {
    found
        .into_iter()
        .map(|hit| {
            Ok(QuickHit {
                id: u32::try_from(hit.id).map_err(|_| CommandError::internal())?,
                name: hit.name,
                detail: hit.detail,
            })
        })
        .collect()
}

fn checks_of(conn: &rusqlite::Connection, document: i64) -> Result<DocumentChecks, CommandError> {
    let shown = crate::checks::shown(conn, document).map_err(|error| match error {
        rusqlite::Error::QueryReturnedNoRows => CommandError::not_found(NO_DOCUMENT),
        _ => CommandError::internal(),
    })?;
    Ok(DocumentChecks {
        state: DocumentState::from_code(&shown.state),
        rule: shown.rule,
        decided_at: shown.decided_at,
        checks: shown
            .outcomes
            .into_iter()
            .map(|outcome| CheckRow {
                check: outcome.check,
                field: outcome.field,
                passed: outcome.passed,
                detail: outcome.detail,
            })
            .collect(),
    })
}
