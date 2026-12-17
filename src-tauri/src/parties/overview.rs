//! The parties as the page "Partner" shows them: every party that still holds a spelling, a booking or a
//! document, its spellings with where each was seen, renaming, and its category set by the owner. Joining and parting
//! are `merge`, `split` and `undo` of the parent module.

use std::collections::HashMap;

use jiff::Timestamp;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use rusqlite::{Connection, params};

use super::categories::clean_name;

/// Who chose the category of a party, spelled as `parties.category_by` holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CategoryBy {
    Owner,
    Model,
}

impl FromSql for CategoryBy {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "owner" => Ok(Self::Owner),
            "model" => Ok(Self::Model),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

/// Why a name was not taken. German, for the owner. The cause of a database error is not told.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenameError {
    #[error("Ein Partner braucht einen Namen.")]
    Empty,
    #[error("Datenbank")]
    Database,
}

impl From<rusqlite::Error> for RenameError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyLine {
    pub id: i64,
    pub name: String,
    pub category: Option<i64>,
    /// None without a category, or for a category of an archive that did not note who gave it.
    pub category_by: Option<CategoryBy>,
    pub bookings: u32,
    pub documents: u32,
    /// Every spelling, for the search.
    pub spellings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelling {
    pub id: i64,
    pub spelling: String,
    /// Bookings of the party whose other side is this spelling.
    pub bookings: u32,
    /// Documents of the party whose sender or employer is this spelling.
    pub documents: u32,
}

/// The parties that hold anything, by name. A party emptied by a join is left out.
pub fn list(conn: &Connection) -> rusqlite::Result<Vec<PartyLine>> {
    let mut by_party: HashMap<i64, Vec<String>> = HashMap::new();
    for row in conn
        .prepare("SELECT party_id, spelling FROM party_aliases ORDER BY id")?
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
    {
        let (party, spelling) = row?;
        by_party.entry(party).or_default().push(spelling);
    }
    let lines = conn
        .prepare(
            "SELECT p.id, p.name, p.category_id, p.category_by,
                    (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL),
                    (SELECT count(*) FROM documents d WHERE d.party_id = p.id)
             FROM parties p ORDER BY p.name COLLATE NOCASE, p.id",
        )?
        .query_map([], |row| {
            Ok(PartyLine {
                id: row.get(0)?,
                name: row.get(1)?,
                category: row.get(2)?,
                category_by: row.get(3)?,
                bookings: row.get(4)?,
                documents: row.get(5)?,
                spellings: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lines
        .into_iter()
        .map(|mut line| {
            line.spellings = by_party.remove(&line.id).unwrap_or_default();
            line
        })
        .filter(|line| line.bookings + line.documents > 0 || !line.spellings.is_empty())
        .collect())
}

pub fn spellings(conn: &Connection, party: i64) -> rusqlite::Result<Vec<Spelling>> {
    let mut found: Vec<(Spelling, String)> = conn
        .prepare("SELECT id, spelling, folded FROM party_aliases WHERE party_id = ?1 ORDER BY id")?
        .query_map([party], |row| {
            Ok((
                Spelling {
                    id: row.get(0)?,
                    spelling: row.get(1)?,
                    bookings: 0,
                    documents: 0,
                },
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let sides: Vec<String> = conn
        .prepare("SELECT other_side FROM bookings WHERE party_id = ?1 AND other_side IS NOT NULL AND replaced_by IS NULL")?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let senders: Vec<String> = conn
        .prepare(
            "SELECT v.value FROM field_values v JOIN documents d ON d.id = v.document_id
             WHERE d.party_id = ?1 AND v.field IN ('sender', 'employer')
             GROUP BY v.document_id, v.value",
        )?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for (spelling, folded) in &mut found {
        spelling.bookings = count(&sides, &spelling.spelling, folded);
        spelling.documents = count(&senders, &spelling.spelling, folded);
    }
    Ok(found.into_iter().map(|(spelling, _)| spelling).collect())
}

fn count(texts: &[String], spelling: &str, folded: &str) -> u32 {
    // More texts than the type holds are told as the most it holds.
    u32::try_from(
        texts
            .iter()
            .filter(|text| crate::parties::of_spelling(text, spelling, folded))
            .count(),
    )
    .unwrap_or(u32::MAX)
}

/// "Umbenennen …": the name the window shows. A spelling read later joins the party by its alias and keeps the name.
/// Any name that is refused is refused as empty, the only refusal a name can meet.
pub fn rename(conn: &Connection, party: i64, name: &str) -> Result<(), RenameError> {
    let name = clean_name(name).map_err(|_| RenameError::Empty)?;
    // Marked as the owner's, so it stays also when it folds like a spelling.
    conn.execute(
        "UPDATE parties SET name = ?2, name_by_owner = 1 WHERE id = ?1",
        params![party, name],
    )?;
    Ok(())
}

/// The owner's category of a party, also none. The model never changes it again.
pub fn set_category(
    conn: &Connection,
    party: i64,
    category: Option<i64>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let tx = crate::archive::atomic(conn)?;
    let chosen: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM parties WHERE id = ?1 AND category_id IS ?2 AND category_by = 'owner')",
        params![party, category],
        |row| row.get(0),
    )?;
    if chosen {
        return Ok(());
    }
    tx.execute(
        "UPDATE parties SET category_id = ?2, category_by = 'owner' WHERE id = ?1",
        params![party, category],
    )?;
    tx.execute(
        "INSERT INTO corrections (kind, party_id, category_id, made_at) VALUES ('party-category', ?1, ?2, ?3)",
        params![party, category, now.to_string()],
    )?;
    tx.commit()
}

#[cfg(test)]
mod tests;
