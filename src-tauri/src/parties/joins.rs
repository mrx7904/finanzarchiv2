//! Joining and parting: two parties become one, a spelling becomes a party of its own, and
//! either is a correction the owner can take back.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::fold;

/// A spelling that shares its key with another of its party is stored as "key#id", so it matches
/// nothing by its key.
const MARK: char = '#';

/// Merges `from` into `into`: its spellings, bookings and documents go over, with the invoices
/// it paid, the rules of "Künftig immer" to it, its rules for the taxes, "Braucht keinen Beleg" and "ist keine". The
/// change is a correction that `undo` takes back. Returns the id of the correction.
pub fn merge(conn: &Connection, from: i64, into: i64, now: Timestamp) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let moved = Moved::by_merge(&tx, from, into)?;
    for table in [
        "party_aliases",
        "bookings",
        "documents",
        "paid_by",
        "move_rules",
        "tax_rules",
    ] {
        tx.execute(
            &format!("UPDATE {table} SET party_id = ?2 WHERE party_id = ?1"),
            params![from, into],
        )?;
    }
    tx.execute(
        "UPDATE parties SET needs_no_document = max(needs_no_document, (SELECT needs_no_document FROM parties WHERE id = ?1)) WHERE id = ?2",
        params![from, into],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO recurring_none (party_id, incoming, rhythm, since, decided_at)
         SELECT ?2, incoming, rhythm, since, decided_at FROM recurring_none WHERE party_id = ?1",
        params![from, into],
    )?;
    let id = moved.record(&tx, "merge", now)?;
    tx.commit()?;
    Ok(id)
}

/// What a merge or a split moved from one party to the other, as its correction keeps it for
/// `undo`. A record may lack the last four, and then gives back its spellings, bookings and
/// documents only.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Moved {
    from: i64,
    into: i64,
    aliases: Vec<i64>,
    bookings: Vec<i64>,
    documents: Vec<i64>,
    /// The category of the party merged away, as it stood.
    category: Option<i64>,
    #[serde(default)]
    paid_by: Vec<i64>,
    #[serde(default)]
    move_rules: Vec<i64>,
    #[serde(default)]
    tax_rules: Vec<i64>,
    /// The "ist keine" of the party merged away that the other did not hold yet.
    #[serde(default)]
    recurring_none: Vec<NotRecurring>,
    /// Whether "Braucht keinen Beleg" came with the merge.
    #[serde(default)]
    needs_no_document: bool,
}

/// One "ist keine" by the key of `recurring_none`.
#[derive(Debug, Serialize, Deserialize)]
struct NotRecurring {
    incoming: i64,
    rhythm: String,
    since: String,
}

impl Moved {
    fn by_merge(conn: &Connection, from: i64, into: i64) -> rusqlite::Result<Self> {
        let ids = |sql: &str| -> rusqlite::Result<Vec<i64>> {
            conn.prepare(sql)?
                .query_map([from], |row| row.get(0))?
                .collect()
        };
        Ok(Self {
            from,
            into,
            aliases: ids("SELECT id FROM party_aliases WHERE party_id = ?1")?,
            bookings: ids("SELECT id FROM bookings WHERE party_id = ?1")?,
            documents: ids("SELECT id FROM documents WHERE party_id = ?1")?,
            category: conn.query_row(
                "SELECT category_id FROM parties WHERE id = ?1",
                [from],
                |row| row.get(0),
            )?,
            paid_by: ids("SELECT id FROM paid_by WHERE party_id = ?1")?,
            move_rules: ids("SELECT id FROM move_rules WHERE party_id = ?1")?,
            tax_rules: ids("SELECT id FROM tax_rules WHERE party_id = ?1")?,
            recurring_none: not_recurring_taken(conn, from, into)?,
            needs_no_document: conn.query_row(
                "SELECT f.needs_no_document > i.needs_no_document FROM parties f, parties i WHERE f.id = ?1 AND i.id = ?2",
                params![from, into],
                |row| row.get(0),
            )?,
        })
    }

    /// Keeps what moved as a correction of the party it went to. Returns its id.
    fn record(&self, conn: &Connection, kind: &str, now: Timestamp) -> rusqlite::Result<i64> {
        let detail = serde_json::to_string(self)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        conn.execute(
            "INSERT INTO corrections (kind, party_id, detail, made_at) VALUES (?1, ?2, ?3, ?4)",
            params![kind, self.into, detail, now.to_string()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Everything that moved goes back to the party it came from, and the party it went to loses
    /// what it took.
    fn move_back(&self, conn: &Connection) -> rusqlite::Result<()> {
        for (table, ids) in [
            ("party_aliases", &self.aliases),
            ("bookings", &self.bookings),
            ("documents", &self.documents),
            ("paid_by", &self.paid_by),
            ("move_rules", &self.move_rules),
            ("tax_rules", &self.tax_rules),
        ] {
            for id in ids {
                conn.execute(
                    &format!("UPDATE {table} SET party_id = ?2 WHERE id = ?1"),
                    params![id, self.from],
                )?;
            }
        }
        for none in &self.recurring_none {
            conn.execute(
                "DELETE FROM recurring_none WHERE party_id = ?1 AND incoming = ?2 AND rhythm = ?3 AND since = ?4",
                params![self.into, none.incoming, none.rhythm, none.since],
            )?;
        }
        if self.needs_no_document {
            conn.execute(
                "UPDATE parties SET needs_no_document = 0 WHERE id = ?1",
                [self.into],
            )?;
        }
        Ok(())
    }
}

/// The "ist keine" of `from` that `into` does not hold, which a merge gives `into`.
fn not_recurring_taken(
    conn: &Connection,
    from: i64,
    into: i64,
) -> rusqlite::Result<Vec<NotRecurring>> {
    conn.prepare(
        "SELECT incoming, rhythm, since FROM recurring_none f WHERE party_id = ?1
         AND NOT EXISTS (SELECT 1 FROM recurring_none i WHERE i.party_id = ?2
             AND i.incoming = f.incoming AND i.rhythm = f.rhythm AND i.since = f.since)",
    )?
    .query_map(params![from, into], |row| {
        Ok(NotRecurring {
            incoming: row.get(0)?,
            rhythm: row.get(1)?,
            since: row.get(2)?,
        })
    })?
    .collect()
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
    let moved = Moved {
        from,
        into,
        aliases: vec![alias],
        bookings,
        ..Moved::default()
    };
    let id = moved.record(&tx, "split", now)?;
    tx.commit()?;
    Ok(id)
}

/// Why a merge or a split could not be taken back. German, for the owner.
#[derive(Debug, thiserror::Error)]
pub enum UndoError {
    #[error("Was diese Änderung verschoben hat, lässt sich nicht lesen. Sie bleibt, wie sie ist.")]
    Unreadable,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// Takes a merge or split back: all that moved goes back where it came from. `false` for a
/// correction that is none or was taken back already. A correction whose record cannot be read
/// is refused and stays, since nothing of it could move back.
pub fn undo(conn: &Connection, correction: i64, now: Timestamp) -> Result<bool, UndoError> {
    let tx = conn.unchecked_transaction()?;
    let detail: Option<Option<String>> = tx
        .query_row(
            "SELECT detail FROM corrections WHERE id = ?1 AND undone_at IS NULL AND kind IN ('merge', 'split')",
            [correction],
            |row| row.get(0),
        )
        .optional()?;
    let Some(detail) = detail else {
        return Ok(false);
    };
    let moved: Moved = detail
        .and_then(|detail| serde_json::from_str(&detail).ok())
        .ok_or(UndoError::Unreadable)?;
    moved.move_back(&tx)?;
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
