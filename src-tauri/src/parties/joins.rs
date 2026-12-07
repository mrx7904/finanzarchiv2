//! Joining and parting: two parties become one, a spelling becomes a party of its own, and
//! either is a correction the owner can take back.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use super::fold;

/// A spelling that shares its key with another of its party is stored as "key#id", so it matches
/// nothing by its key.
const MARK: char = '#';

/// Merges `from` into `into`: its spellings, bookings and documents go over, and the change is a
/// correction that `undo` takes back. Returns the id of the correction.
pub fn merge(conn: &Connection, from: i64, into: i64, now: Timestamp) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let ids = |sql: &str| -> rusqlite::Result<Vec<i64>> {
        tx.prepare(sql)?
            .query_map([from], |row| row.get(0))?
            .collect()
    };
    let aliases = ids("SELECT id FROM party_aliases WHERE party_id = ?1")?;
    let bookings = ids("SELECT id FROM bookings WHERE party_id = ?1")?;
    let documents = ids("SELECT id FROM documents WHERE party_id = ?1")?;
    let category: Option<i64> = tx.query_row(
        "SELECT category_id FROM parties WHERE id = ?1",
        [from],
        |row| row.get(0),
    )?;
    tx.execute(
        "UPDATE party_aliases SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    tx.execute(
        "UPDATE bookings SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    tx.execute(
        "UPDATE documents SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    // The invoices the absorbed person paid are paid by the merged one.
    tx.execute(
        "UPDATE paid_by SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    // A rule of "Künftig immer" follows its payee.
    tx.execute(
        "UPDATE move_rules SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    // What the owner said of the party absorbed goes with it: "Braucht keinen Beleg" and "ist keine".
    tx.execute(
        "UPDATE parties SET needs_no_document = max(needs_no_document, (SELECT needs_no_document FROM parties WHERE id = ?1)) WHERE id = ?2",
        params![from, into],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO recurring_none (party_id, incoming, rhythm, since, decided_at)
         SELECT ?2, incoming, rhythm, since, decided_at FROM recurring_none WHERE party_id = ?1",
        params![from, into],
    )?;
    let detail = serde_json::json!({ "from": from, "into": into, "aliases": aliases, "bookings": bookings, "documents": documents, "category": category });
    tx.execute(
        "INSERT INTO corrections (kind, party_id, detail, made_at) VALUES ('merge', ?1, ?2, ?3)",
        params![into, detail.to_string(), now.to_string()],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

/// Splits one spelling off its party into a party of its own, with the bookings of that spelling.
pub fn split(conn: &Connection, alias: i64, now: Timestamp) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let (from, spelling, folded): (i64, String, String) = tx.query_row(
        "SELECT party_id, spelling, folded FROM party_aliases WHERE id = ?1",
        [alias],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    tx.execute(
        "INSERT INTO parties (name, created_at) VALUES (?1, ?2)",
        params![
            crate::naming::without_legal_form(&spelling),
            now.to_string()
        ],
    )?;
    let into = tx.last_insert_rowid();
    tx.execute(
        "UPDATE party_aliases SET party_id = ?2 WHERE id = ?1",
        params![alias, into],
    )?;
    let bookings: Vec<i64> = tx
        .prepare("SELECT id, other_side FROM bookings WHERE party_id = ?1")?
        .query_map([from], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
        })?
        // A spelling `refold` marked ("key#id") matches nothing by its key: its bookings are those of that
        // very spelling.
        .filter_map(|row| match row {
            Ok((id, Some(other))) if of_spelling(&other, &spelling, &folded) => Some(Ok(id)),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<rusqlite::Result<_>>()?;
    for booking in &bookings {
        tx.execute(
            "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
            params![booking, into],
        )?;
    }
    let detail = serde_json::json!({ "from": from, "into": into, "aliases": [alias], "bookings": bookings, "documents": [] });
    tx.execute(
        "INSERT INTO corrections (kind, party_id, detail, made_at) VALUES ('split', ?1, ?2, ?3)",
        params![into, detail.to_string(), now.to_string()],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

/// Takes a merge or split back: the spellings, bookings and documents that moved go back where
/// they came from.
pub fn undo(conn: &Connection, correction: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let row: Option<(String, String)> = tx
        .query_row(
            "SELECT kind, detail FROM corrections WHERE id = ?1 AND undone_at IS NULL AND kind IN ('merge', 'split')",
            [correction],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((_, detail)) = row else {
        return Ok(false);
    };
    // A detail that cannot be read names nothing that moved, so nothing moves back.
    let detail: serde_json::Value = serde_json::from_str(&detail).unwrap_or_default();
    let from = detail["from"].as_i64().unwrap_or_default();
    let list = |key: &str| -> Vec<i64> {
        detail[key]
            .as_array()
            .map(|items| items.iter().filter_map(serde_json::Value::as_i64).collect())
            .unwrap_or_default()
    };
    for (table, key) in [
        ("party_aliases", "aliases"),
        ("bookings", "bookings"),
        ("documents", "documents"),
    ] {
        for id in list(key) {
            tx.execute(
                &format!("UPDATE {table} SET party_id = ?2 WHERE id = ?1"),
                params![id, from],
            )?;
        }
    }
    tx.execute(
        "UPDATE corrections SET undone_at = ?2 WHERE id = ?1",
        params![correction, now.to_string()],
    )?;
    tx.commit()?;
    Ok(true)
}

/// Whether a text of a booking or a document is of a spelling: by its folded key, or, for a spelling
/// marked by `refold`, by the spelling itself.
pub(crate) fn of_spelling(text: &str, spelling: &str, folded: &str) -> bool {
    if folded.contains(MARK) {
        text.trim().eq_ignore_ascii_case(spelling.trim())
    } else {
        fold(text) == folded
    }
}

/// Folds every spelling again as folding reads it now, once at each start, and merges the parties
/// whose spellings then fold alike into the one the owner gave a category, else the one with the
/// most bookings. A party the owner parted keeps its spellings as they were. Each merge is a
/// correction the owner can take back. Returns how many were merged.
pub fn refold(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let aliases = aliases(conn)?;
    if aliases
        .iter()
        .all(|alias| alias.is_marked() || fold(&alias.spelling) == alias.folded)
    {
        return Ok(0);
    }
    let groups = by_key(aliases, &parted_by_the_owner(conn)?);
    let mut merged = 0;
    for (key, members) in &groups {
        merged += merge_into_the_weightiest(conn, members, now)?;
        mark_all_but_the_first(conn, key, members)?;
    }
    for (key, members) in &groups {
        conn.execute(
            "UPDATE party_aliases SET folded = ?2 WHERE id = ?1 AND folded <> ?2",
            params![members[0].id, key],
        )?;
    }
    Ok(merged)
}

struct Alias {
    id: i64,
    party: i64,
    spelling: String,
    folded: String,
}

impl Alias {
    fn is_marked(&self) -> bool {
        self.folded.contains(MARK)
    }
}

fn aliases(conn: &Connection) -> rusqlite::Result<Vec<Alias>> {
    conn.prepare("SELECT id, party_id, spelling, folded FROM party_aliases ORDER BY id")?
        .query_map([], |row| {
            Ok(Alias {
                id: row.get(0)?,
                party: row.get(1)?,
                spelling: row.get(2)?,
                folded: row.get(3)?,
            })
        })?
        .collect()
}

/// The parties a "Trennen" of the owner that still stands made or took from.
fn parted_by_the_owner(conn: &Connection) -> rusqlite::Result<HashSet<i64>> {
    let mut parted = HashSet::new();
    for detail in conn
        .prepare("SELECT detail FROM corrections WHERE kind = 'split' AND undone_at IS NULL")?
        .query_map([], |row| row.get::<_, Option<String>>(0))?
    {
        // A detail that cannot be read names no party.
        if let Some(detail) =
            detail?.and_then(|detail| serde_json::from_str::<serde_json::Value>(&detail).ok())
        {
            parted.extend(
                ["from", "into"]
                    .iter()
                    .filter_map(|key| detail[key].as_i64()),
            );
        }
    }
    Ok(parted)
}

/// The spellings by the key each folds to now. A spelling that folds to nothing, or of a party
/// the owner parted, keeps the key it has. A marked spelling is in no group.
fn by_key(aliases: Vec<Alias>, parted: &HashSet<i64>) -> BTreeMap<String, Vec<Alias>> {
    let mut groups: BTreeMap<String, Vec<Alias>> = BTreeMap::new();
    for alias in aliases {
        if alias.is_marked() {
            continue;
        }
        let refolded = fold(&alias.spelling);
        let key = if refolded.is_empty() || parted.contains(&alias.party) {
            alias.folded.clone()
        } else {
            refolded
        };
        groups.entry(key).or_default().push(alias);
    }
    groups
}

/// What decides which party of a group the others go into: the owner's category first, then the
/// bookings.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Weight {
    category_by_owner: bool,
    bookings: i64,
}

fn weight_of(conn: &Connection, party: i64) -> rusqlite::Result<Weight> {
    conn.query_row(
        "SELECT category_by = 'owner', (SELECT count(*) FROM bookings b WHERE b.party_id = p.id) FROM parties p WHERE p.id = ?1",
        [party],
        |row| {
            Ok(Weight {
                category_by_owner: row.get::<_, Option<bool>>(0)?.unwrap_or(false),
                bookings: row.get(1)?,
            })
        },
    )
}

/// The categories the owner chose for these parties, also "none".
fn owners_categories(
    conn: &Connection,
    parties: &[i64],
) -> rusqlite::Result<BTreeSet<Option<i64>>> {
    let mut chosen = BTreeSet::new();
    for party in parties {
        let category = conn
            .query_row(
                "SELECT category_id FROM parties WHERE id = ?1 AND category_by = 'owner'",
                [party],
                |row| row.get::<_, Option<i64>>(0),
            )
            .optional()?;
        chosen.extend(category);
    }
    Ok(chosen)
}

/// The parties of one key become one. Two parties with different categories of the owner stay
/// two, or one choice of the owner would be lost.
fn merge_into_the_weightiest(
    conn: &Connection,
    members: &[Alias],
    now: Timestamp,
) -> rusqlite::Result<usize> {
    let mut parties: Vec<i64> = members.iter().map(|alias| alias.party).collect();
    parties.sort_unstable();
    parties.dedup();
    let chosen_by_the_owner = owners_categories(conn, &parties)?;
    if parties.len() < 2 || chosen_by_the_owner.len() > 1 {
        return Ok(0);
    }
    let mut weighted = parties
        .iter()
        .map(|party| Ok((weight_of(conn, *party)?, *party)))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    weighted.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let into = weighted[0].1;
    for (_, from) in &weighted[1..] {
        merge(conn, *from, into, now)?;
    }
    Ok(weighted.len() - 1)
}

/// One spelling keeps the key. The others of the group stay as spellings of the party, marked so
/// they match nothing of their own.
fn mark_all_but_the_first(conn: &Connection, key: &str, members: &[Alias]) -> rusqlite::Result<()> {
    for alias in &members[1..] {
        conn.execute(
            "UPDATE party_aliases SET folded = ?2 || '#' || id WHERE id = ?1",
            params![alias.id, key],
        )?;
    }
    let first = &members[0];
    if first.folded != key {
        // Out of the way of the key until every group is marked: the key is unique.
        conn.execute(
            "UPDATE party_aliases SET folded = '#' || id WHERE id = ?1",
            [first.id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
