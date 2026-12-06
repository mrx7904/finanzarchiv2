//! A statement read again: whether its bookings read as before, and booking it anew where they do
//! not, so that what hangs on the old bookings goes to the new ones.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use super::{Statement, drop_bookings, insert_bookings, older_twin, overlap};

/// The old bookings of a statement being booked anew, marked by a negative position.
const OLD_OF: &str = "(SELECT id FROM bookings WHERE statement_id = ?1 AND position < 0)";

/// Books a statement read again with changed bookings: the new bookings come in beside the old,
/// each old booking hands what hangs on it (the owner's category and "Braucht keinen Beleg", links,
/// moves, corrections, tax assignments) to its new one, open questions of "Zahlung zuordnen" follow,
/// and then the old ones go.
pub(super) fn rebook(
    conn: &Connection,
    id: i64,
    account: i64,
    statement: &Statement,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE bookings SET position = -1 - position WHERE statement_id = ?1",
        [id],
    )?;
    let old = Stored::of(
        conn,
        id,
        "SELECT id, day, amount_cents, kind, other_side, purpose FROM bookings WHERE statement_id = ?1 AND position < 0 ORDER BY position DESC",
    )?;
    insert_bookings(conn, id, account, statement)?;
    let new = Stored::of(
        conn,
        id,
        "SELECT id, day, amount_cents, kind, other_side, purpose FROM bookings WHERE statement_id = ?1 AND position >= 0 ORDER BY position",
    )?;
    let successors = successors(&old, &new);
    // An old booking with no new one hands what it held back to the older twin that gave way to it,
    // as `forget` does, before that twin counts again.
    for booking in old
        .iter()
        .filter(|booking| !successors.contains_key(&booking.id))
    {
        if let Some(twin) = older_twin(conn, booking.id)? {
            overlap::hand_back(conn, booking.id, twin)?;
        }
    }
    // What points at an old booking from another counts again until the join of the account.
    conn.execute(
        &format!("UPDATE bookings SET replaced_by = NULL WHERE replaced_by IN {OLD_OF}"),
        [id],
    )?;
    for booking in &old {
        if let Some(new) = successors.get(&booking.id) {
            overlap::hand_over(conn, booking.id, *new)?;
        }
    }
    follow_questions(
        conn,
        &successors,
        &old.iter().map(|booking| booking.id).collect(),
    )?;
    drop_bookings(conn, OLD_OF, id)
}

/// Whether the stored bookings of a statement are the ones read now, position by position.
pub(super) fn same_bookings(
    conn: &Connection,
    id: i64,
    statement: &Statement,
) -> rusqlite::Result<bool> {
    let stored = Stored::of(
        conn,
        id,
        "SELECT id, day, amount_cents, kind, other_side, purpose FROM bookings WHERE statement_id = ?1 ORDER BY position",
    )?;
    Ok(stored.len() == statement.bookings.len()
        && stored
            .iter()
            .zip(&statement.bookings)
            .all(|(stored, read)| {
                stored.day == read.day.to_string()
                    && stored.cents == read.amount.value()
                    && stored.kind == read.kind
                    && stored.other_side == read.other_side
                    && stored.purpose == read.purpose
            }))
}

/// The new booking of each old one: the same day and amount, the same text first, pair by pair.
fn successors(old: &[Stored], new: &[Stored]) -> HashMap<i64, i64> {
    let mut successors: HashMap<i64, i64> = HashMap::new();
    let mut taken: HashSet<i64> = HashSet::new();
    for text_must_agree in [true, false] {
        for booking in old {
            if successors.contains_key(&booking.id) {
                continue;
            }
            if let Some(successor) = new.iter().find(|candidate| {
                !taken.contains(&candidate.id)
                    && candidate.same_day_and_amount(booking)
                    && (!text_must_agree || candidate.same_text(booking))
            }) {
                taken.insert(successor.id);
                successors.insert(booking.id, successor.id);
            }
        }
    }
    successors
}

/// Open questions of "Zahlung zuordnen" offer the new bookings in place of the old. A question
/// left with no booking goes, so the rules look at its document again.
fn follow_questions(
    conn: &Connection,
    successors: &HashMap<i64, i64>,
    old: &HashSet<i64>,
) -> rusqlite::Result<()> {
    let questions: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (document, candidates) in questions {
        // Candidates that cannot be read offer no old booking.
        let ids: Vec<i64> = serde_json::from_str(&candidates).unwrap_or_default();
        if !ids.iter().any(|id| old.contains(id)) {
            continue;
        }
        let followed: Vec<i64> = ids
            .iter()
            .filter_map(|id| {
                if old.contains(id) {
                    successors.get(id).copied()
                } else {
                    Some(*id)
                }
            })
            .collect();
        if followed.is_empty() {
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1",
                [document],
            )?;
        } else {
            conn.execute(
                "UPDATE link_questions SET candidates = ?2 WHERE document_id = ?1",
                params![document, serde_json::json!(followed).to_string()],
            )?;
        }
    }
    Ok(())
}

/// A booking as the archive holds it.
struct Stored {
    id: i64,
    day: String,
    cents: i64,
    kind: String,
    other_side: Option<String>,
    purpose: String,
}

impl Stored {
    fn of(conn: &Connection, statement: i64, sql: &str) -> rusqlite::Result<Vec<Self>> {
        conn.prepare(sql)?
            .query_map([statement], |row| {
                Ok(Self {
                    id: row.get(0)?,
                    day: row.get(1)?,
                    cents: row.get(2)?,
                    kind: row.get(3)?,
                    other_side: row.get(4)?,
                    purpose: row.get(5)?,
                })
            })?
            .collect()
    }

    fn same_day_and_amount(&self, other: &Stored) -> bool {
        self.day == other.day && self.cents == other.cents
    }

    fn same_text(&self, other: &Stored) -> bool {
        self.other_side == other.other_side && self.purpose == other.purpose
    }
}
