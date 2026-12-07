//! Moves between own accounts: money moved from one own account to another changes
//! both balances and counts as neither income nor spending. Each move is a pair of bookings found
//! by a rule with a stable id, a decision that "Warum?" explains and "Rückgängig" takes back.

mod halves;
mod search;
mod signs;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use halves::rule_list;
pub(crate) use halves::{Mirrored, alone_pair, detach_pairs, is_alone, release_alone};
pub use halves::{give_way, is_move};
use search::{Round, Search};
pub(crate) use signs::ibans_of;
use signs::owner_names;
#[cfg(test)]
use signs::{MAX_BANK_DAYS_APART, bank_days_apart};

/// The purpose or other side names the IBAN of another own account.
pub const RULE_OWN_IBAN: &str = "move.own-iban:1";

/// The bank marks the booking as a move ("Umbuchung"), its other half is the same amount the
/// other way on the same day on another own account.
pub const RULE_MARKED: &str = "move.marked:1";

/// Out of one own account and the same amount into another of the same bank on the same day.
pub const RULE_SAME_DAY: &str = "move.same-day:1";

/// The bank marks the booking as a move between own accounts and the other account has no booking
/// for it in the archive, as for the years its statements do not reach: the move counts as neither
/// income nor spending, a half without its other half. Made anew at each search, so the other half
/// read later takes its place.
pub const RULE_MARKED_ALONE: &str = "move.marked-alone:1";

/// Both halves stand in the archive on the same day and each speaks of the other: the other side is
/// the owner's full name, or the text names the IBAN of the other's account.
pub const RULE_OWN_NAME: &str = "move.own-name:1";

/// The other side is the owner's full name and no other half stands in the archive: money from or
/// to an own account outside the archive, a half without its other half. Made anew at each search
/// like `RULE_MARKED_ALONE`.
pub const RULE_OWN_NAME_ALONE: &str = "move.own-name-alone:1";

/// A payout of the owner's PayPal balance to the bank: a move from the wallet, a half without its
/// other half. Made anew at each search.
pub const RULE_WALLET: &str = "move.wallet:1";

/// The rules that make a half without its other half. No booking is made for the account outside
/// the archive: the booking of the statement stays in the balance of its account as the bank
/// printed it, and as half of a pair it counts as neither income nor spending.
const ALONE: [&str; 3] = [RULE_MARKED_ALONE, RULE_OWN_NAME_ALONE, RULE_WALLET];

/// The rules whose pairs every search takes back and finds anew: the pairs by amount or name,
/// which a statement read later may know better, and the halves alone. A pair by an own IBAN, the
/// owner's own moves and every pair taken back stay.
const FOUND_ANEW: [&str; 6] = [
    RULE_MARKED,
    RULE_SAME_DAY,
    RULE_OWN_NAME,
    RULE_MARKED_ALONE,
    RULE_OWN_NAME_ALONE,
    RULE_WALLET,
];

const SAVEPOINT: &str = "moves_find";

/// A move as it is recorded: the booking that went out, the one that came in where the archive
/// holds it, the rule that found it and what the rule saw.
pub(crate) struct Pair {
    pub out: i64,
    pub into: Option<i64>,
    pub rule: &'static str,
    pub inputs: serde_json::Value,
}

impl Pair {
    /// Returns the id of the pair.
    pub(crate) fn store(&self, conn: &Connection, now: Timestamp) -> rusqlite::Result<i64> {
        conn.execute(
            "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![self.out, self.into, self.rule, self.inputs.to_string(), now.to_string()],
        )?;
        Ok(conn.last_insert_rowid())
    }
}

/// Finds every move among the bookings and records it. Returns how many pairs are new.
///
/// The pairs by amount or name and the halves alone are taken back and found anew with all
/// bookings, so the order in which statements were read never matters. A pair by an own
/// IBAN, a move the owner made and every pair someone took back stay. The rules run in rounds over
/// all free bookings, the surest first: an own IBAN, the owner's full name, the bank's mark, the
/// same amount on the same day, then "Künftig immer" and last the halves alone.
pub fn find(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    // A savepoint, as the search runs inside the transaction of a stage and also on its own:
    // either way no search leaves the pairs half taken back.
    conn.execute_batch(&format!("SAVEPOINT {SAVEPOINT}"))?;
    match find_whole(conn, now) {
        Ok(made) => {
            conn.execute_batch(&format!("RELEASE {SAVEPOINT}"))?;
            Ok(made)
        }
        Err(error) => {
            // The error of the search is the one to tell, not one of taking it back.
            let _ = conn.execute_batch(&format!("ROLLBACK TO {SAVEPOINT}; RELEASE {SAVEPOINT}"));
            Err(error)
        }
    }
}

fn find_whole(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let before = take_back(conn)?;
    let mut search = Search::load(conn, now)?;
    search.by_iban(conn)?;
    // The names come from the pairs by an own IBAN, and a name breaks a tie among them.
    search.owner_names = owner_names(conn)?;
    search.by_iban(conn)?;
    for round in [Round::Name, Round::Marked, Round::SameDay] {
        search.by_day(conn, round)?;
    }
    // What the owner made a rule of with "Künftig immer": a move between two own accounts
    // with statements stays what the rounds above found, and a half alone never takes its booking.
    let always = crate::depot::apply_rules(conn, now)?;
    search.refresh(conn)?;
    search.alone(conn)?;
    let kept = keep_identity(conn, &before)?;
    Ok((search.made + always).saturating_sub(kept))
}

/// A pair as it stood before a search took it back.
struct Before {
    id: i64,
    out: i64,
    into: Option<i64>,
    rule: String,
    decided_at: String,
}

/// Returns the pairs as they stood.
fn take_back(conn: &Connection) -> rusqlite::Result<Vec<Before>> {
    let anew = rule_list(&FOUND_ANEW);
    let before: Vec<Before> = conn
        .prepare(&format!(
            "SELECT id, out_booking, in_booking, rule, decided_at FROM booking_pairs
             WHERE undone_at IS NULL AND rule IN ({anew}) ORDER BY id"
        ))?
        .query_map([], |row| {
            Ok(Before {
                id: row.get(0)?,
                out: row.get(1)?,
                into: row.get(2)?,
                rule: row.get(3)?,
                decided_at: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    conn.execute(
        &format!("DELETE FROM booking_pairs WHERE undone_at IS NULL AND rule IN ({anew})"),
        [],
    )?;
    Ok(before)
}

/// A pair found again as it stood keeps its id and the time it was first decided, so "Rückgängig"
/// in an open window still finds it. Returns how many were found again.
fn keep_identity(conn: &Connection, before: &[Before]) -> rusqlite::Result<usize> {
    let mut kept = 0;
    for pair in before {
        // The ids only grow (AUTOINCREMENT), so the id a pair had is free again.
        kept += conn.execute(
            "UPDATE booking_pairs SET id = ?1, decided_at = ?2
             WHERE out_booking = ?3 AND in_booking IS ?4 AND rule = ?5 AND undone_at IS NULL",
            params![pair.id, pair.decided_at, pair.out, pair.into, pair.rule],
        )?;
    }
    Ok(kept)
}

/// "Rückgängig": the pair is no move any more, and the rules do not pair those bookings again. A
/// half the app made stays for the record but counts no more (`replaced_by` itself).
pub fn undo(conn: &Connection, pair: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let row: Option<(i64, Option<i64>)> = tx
        .query_row(
            "SELECT out_booking, in_booking FROM booking_pairs WHERE id = ?1 AND undone_at IS NULL",
            [pair],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((out, into)) = row else {
        return Ok(false);
    };
    tx.execute(
        "UPDATE booking_pairs SET undone_at = ?2 WHERE id = ?1",
        params![pair, now.to_string()],
    )?;
    // A "Künftig immer" that came with this move ends with it.
    crate::depot::end_rule_of(&tx, pair, now)?;
    for booking in [Some(out), into].into_iter().flatten() {
        let made: Option<String> = tx.query_row(
            "SELECT made_by FROM bookings WHERE id = ?1",
            [booking],
            |row| row.get(0),
        )?;
        if made.is_some() {
            tx.execute(
                "UPDATE bookings SET replaced_by = id WHERE id = ?1",
                [booking],
            )?;
        }
    }
    tx.commit()?;
    Ok(true)
}

#[cfg(test)]
mod tests;
