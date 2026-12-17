//! The categories of an archive: the list a new one starts with, and what the owner adds, renames,
//! removes and chooses for a booking or a party.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use crate::categorize::{is_done, mark_done};
use crate::directions::Direction;

/// The categories a new archive starts with, money in first.
pub const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("Gehalt und Lohn", "in"),
    ("Rente und Sozialleistungen", "in"),
    ("Erstattungen", "in"),
    ("Zinsen und Erträge", "in"),
    ("Sonstige Einnahmen", "in"),
    ("Miete und Wohnen", "out"),
    ("Strom und Heizung", "out"),
    ("Internet und Telefon", "out"),
    ("Versicherungen", "out"),
    ("Lebensmittel", "out"),
    ("Drogerie und Haushalt", "out"),
    ("Restaurant und Café", "out"),
    ("Auto und Tanken", "out"),
    ("Bus und Bahn", "out"),
    ("Gesundheit und Apotheke", "out"),
    ("Kleidung", "out"),
    (SHOPPING, "out"),
    ("Freizeit und Hobby", "out"),
    ("Reisen und Urlaub", "out"),
    ("Abos und Medien", "out"),
    ("Bildung", "out"),
    ("Kinder", "out"),
    ("Geschenke und Spenden", "out"),
    ("Steuern und Abgaben", "out"),
    ("Bankgebühren", "out"),
    ("Kredit und Tilgung", "out"),
    ("Bargeld", "out"),
    ("Sparen und Anlegen", "out"),
    ("Sonstige Ausgaben", "out"),
];

/// The category of retailers with mixed goods and of electronics: Amazon, eBay, a market of
/// electronics. Without it they stand in "Sonstige Ausgaben", which then holds most of the
/// spending of a year without saying anything.
pub const SHOPPING: &str = "Einkäufe und Elektronik";

/// The mark of an archive that was given "Einkäufe und Elektronik", or whose owner had it already.
pub(super) const SHOPPING_ADDED: &str = "categories.shopping_added";

/// Fills the categories once, when the archive has none.
pub fn seed_categories(conn: &Connection) -> rusqlite::Result<usize> {
    // An archive whose migrations stopped early has no table to fill.
    if !has_tables(conn, &["categories"])? {
        return Ok(0);
    }
    let have: i64 = conn.query_row("SELECT count(*) FROM categories", [], |row| row.get(0))?;
    if have > 0 {
        return Ok(0);
    }
    for (position, (name, direction)) in DEFAULT_CATEGORIES.iter().enumerate() {
        // The list is far shorter than the type is wide.
        let position = i64::try_from(position).unwrap_or(i64::MAX);
        conn.execute(
            "INSERT INTO categories (name, direction, position, rule_key) VALUES (?1, ?2, ?3, ?1)",
            params![name, direction, position],
        )?;
    }
    Ok(DEFAULT_CATEGORIES.len())
}

/// Adds "Einkäufe und Elektronik" once to an archive that began without it, after "Kleidung" as
/// in a new one. Never again once the owner renamed or removed it, never twice by name.
pub fn add_shopping_once(conn: &Connection) -> rusqlite::Result<bool> {
    // An archive whose migrations stopped early has nothing to add to.
    if !has_tables(conn, &["categories", "settings"])? || is_done(conn, SHOPPING_ADDED)? {
        return Ok(false);
    }
    let have: i64 = conn.query_row(
        "SELECT count(*) FROM categories WHERE lower(name) = lower(?1)",
        [SHOPPING],
        |row| row.get(0),
    )?;
    let added = have == 0;
    if added {
        insert_after_clothing(conn)?;
    }
    mark_done(conn, SHOPPING_ADDED)?;
    Ok(added)
}

fn insert_after_clothing(conn: &Connection) -> rusqlite::Result<()> {
    let after: Option<i64> = conn
        .query_row(
            "SELECT position FROM categories WHERE coalesce(rule_key, name) = 'Kleidung' AND direction = 'out'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let position = match after {
        Some(position) => position + 1,
        None => conn.query_row(
            "SELECT coalesce(max(position), 0) + 1 FROM categories",
            [],
            |row| row.get(0),
        )?,
    };
    conn.execute(
        "UPDATE categories SET position = position + 1 WHERE position >= ?1",
        [position],
    )?;
    conn.execute(
        "INSERT INTO categories (name, direction, position, rule_key) VALUES (?1, 'out', ?2, ?1)",
        params![SHOPPING, position],
    )?;
    Ok(())
}

fn has_tables(conn: &Connection, tables: &[&str]) -> rusqlite::Result<bool> {
    for table in tables {
        let known: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )?;
        if !known {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub direction: Direction,
}

/// Money in first, each direction in the owner's order.
pub fn list_categories(conn: &Connection) -> rusqlite::Result<Vec<Category>> {
    conn.prepare("SELECT id, name, direction FROM categories ORDER BY direction, position, id")?
        .query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                direction: Direction::from_code(&row.get::<_, String>(2)?),
            })
        })?
        .collect()
}

/// Adds a category at the end of the list. Any direction but "in" is "out".
pub fn add_category(conn: &Connection, name: &str, direction: &str) -> Result<i64, CategoryError> {
    let name = clean_name(name)?;
    if taken(conn, &name, None)? {
        return Err(CategoryError::Taken(name));
    }
    let direction = if direction == "in" { "in" } else { "out" };
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, ?2, (SELECT coalesce(max(position), 0) + 1 FROM categories))",
        params![name, direction],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_category(conn: &Connection, id: i64, name: &str) -> Result<(), CategoryError> {
    let name = clean_name(name)?;
    if taken(conn, &name, Some(id))? {
        return Err(CategoryError::Taken(name));
    }
    conn.execute(
        "UPDATE categories SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    Ok(())
}

/// Removes a category. Parties and bookings that carried it carry none, the owner's choices for it
/// stay in the corrections.
pub fn remove_category(conn: &Connection, id: i64) -> Result<(), CategoryError> {
    let tx = crate::archive::atomic(conn)?;
    tx.execute(
        "UPDATE parties SET category_id = NULL WHERE category_id = ?1",
        [id],
    )?;
    tx.execute(
        "UPDATE bookings SET category_id = NULL WHERE category_id = ?1",
        [id],
    )?;
    tx.execute(
        "UPDATE corrections SET category_id = NULL WHERE category_id = ?1",
        [id],
    )?;
    tx.execute("DELETE FROM categories WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// A booking's own category, else its party's.
pub fn category_of(conn: &Connection, booking: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
        [booking],
        |row| row.get(0),
    )
}

/// The booking alone, or every booking of its party ("Für alle von …").
#[derive(Debug, Clone, Copy, serde::Deserialize, specta::Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Booking,
    Party,
}

/// The owner's choice of a category, or of none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub category: Option<i64>,
    pub scope: Scope,
}

/// Seams of the tests: a choice by its category.
#[cfg(test)]
impl Choice {
    pub fn for_booking(category: Option<i64>) -> Self {
        Self {
            category,
            scope: Scope::Booking,
        }
    }

    pub fn for_party(category: Option<i64>) -> Self {
        Self {
            category,
            scope: Scope::Party,
        }
    }
}

/// A booking without a party is refused for all of its party and keeps what it had.
pub fn choose_category(
    conn: &Connection,
    booking: i64,
    choice: Choice,
    now: Timestamp,
) -> Result<(), CategoryError> {
    let Choice { category, scope } = choice;
    let for_party = scope == Scope::Party;
    let tx = crate::archive::atomic(conn)?;
    let party: Option<i64> = tx.query_row(
        "SELECT party_id FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get(0),
    )?;
    if already_chosen(&tx, booking, choice)? {
        return Ok(());
    }
    match (for_party, party) {
        (true, Some(party)) => {
            tx.execute(
                // The owner's choice, also of none, is never changed by the model.
                "UPDATE parties SET category_id = ?2, category_by = 'owner' WHERE id = ?1",
                params![party, category],
            )?;
            tx.execute(
                "UPDATE bookings SET category_id = NULL, no_category = 0 WHERE id = ?1",
                [booking],
            )?;
            tx.execute(
                "INSERT INTO corrections (kind, party_id, booking_id, category_id, made_at) VALUES ('party-category', ?1, ?2, ?3, ?4)",
                params![party, booking, category, now.to_string()],
            )?;
        }
        (true, None) => return Err(CategoryError::NoParty),
        (false, _) => {
            // "Keine" for one booking holds against its party's category.
            tx.execute(
                "UPDATE bookings SET category_id = ?2, no_category = ?2 IS NULL WHERE id = ?1",
                params![booking, category],
            )?;
            tx.execute(
                "INSERT INTO corrections (kind, party_id, booking_id, category_id, made_at) VALUES ('booking-category', ?1, ?2, ?3, ?4)",
                params![party, booking, category, now.to_string()],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Whether the choice stands already, so choosing it again writes no correction of its own.
fn already_chosen(conn: &Connection, booking: i64, choice: Choice) -> rusqlite::Result<bool> {
    let sql = match choice.scope {
        Scope::Party => {
            "SELECT EXISTS (SELECT 1 FROM bookings b JOIN parties p ON p.id = b.party_id
                 WHERE b.id = ?1 AND b.category_id IS NULL AND NOT b.no_category
                   AND p.category_id IS ?2 AND p.category_by = 'owner')"
        }
        Scope::Booking => {
            "SELECT EXISTS (SELECT 1 FROM bookings
                 WHERE id = ?1 AND category_id IS ?2 AND no_category = (?2 IS NULL))"
        }
    };
    conn.query_row(sql, params![booking, choice.category], |row| row.get(0))
}

/// The booking takes the category of its party again: its own choice, also "Keine", goes, and the owner's choices
/// for it alone count as taken back.
pub fn follow_party(conn: &Connection, booking: i64, now: Timestamp) -> Result<(), CategoryError> {
    let tx = crate::archive::atomic(conn)?;
    let party: Option<i64> = tx
        .query_row(
            "SELECT party_id FROM bookings WHERE id = ?1",
            [booking],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    if party.is_none() {
        return Err(CategoryError::NothingToFollow);
    }
    tx.execute(
        "UPDATE bookings SET category_id = NULL, no_category = 0 WHERE id = ?1",
        [booking],
    )?;
    tx.execute(
        "UPDATE corrections SET undone_at = ?2
         WHERE booking_id = ?1 AND kind = 'booking-category' AND undone_at IS NULL",
        params![booking, now.to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Why a change of the categories was not taken. German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CategoryError {
    #[error("Eine Kategorie braucht einen Namen.")]
    Empty,
    #[error("Die Kategorie „{0}“ gibt es schon.")]
    Taken(String),
    #[error("Diese Buchung hat keinen Partner, die Kategorie lässt sich nur für sie wählen.")]
    NoParty,
    #[error("Diese Buchung hat keinen Partner, dessen Kategorie sie übernehmen könnte.")]
    NothingToFollow,
    #[error(transparent)]
    Database(#[from] DatabaseError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Datenbank")]
pub struct DatabaseError;

impl From<rusqlite::Error> for CategoryError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database(DatabaseError)
    }
}

pub(super) fn clean_name(name: &str) -> Result<String, CategoryError> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(CategoryError::Empty);
    }
    Ok(name)
}

/// Whether a category other than `other_than` has the name, or has it as its key.
fn taken(conn: &Connection, name: &str, other_than: Option<i64>) -> rusqlite::Result<bool> {
    conn.query_row(
        // Also the key of a renamed category: two categories would answer to one rule.
        "SELECT EXISTS (SELECT 1 FROM categories
             WHERE (lower(name) = lower(?1) OR lower(rule_key) = lower(?1)) AND id IS NOT ?2)",
        params![name, other_than],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn a_scope_is_sent_as_booking_or_party() {
        for (scope, text) in [(Scope::Booking, "booking"), (Scope::Party, "party")] {
            assert_eq!(serde_json::from_value::<Scope>(text.into()).unwrap(), scope);
        }
    }

    #[test]
    fn the_categories_are_listed_money_in_first_each_direction_in_the_owners_order() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let added = add_category(conn, "Haustiere", "out").unwrap();
        let listed = list_categories(conn).unwrap();
        assert_eq!(listed.len(), DEFAULT_CATEGORIES.len() + 1);
        assert_eq!(
            (listed[0].name.as_str(), listed[0].direction),
            ("Gehalt und Lohn", Direction::In)
        );
        assert!(
            listed
                .iter()
                .skip_while(|category| category.direction == Direction::In)
                .all(|category| category.direction == Direction::Out)
        );
        assert_eq!(
            listed.last(),
            Some(&Category {
                id: added,
                name: "Haustiere".into(),
                direction: Direction::Out
            })
        );
    }
}
