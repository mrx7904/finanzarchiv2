//! "Einzahlung?": the bookings that may have paid into a depot, proposed at the depot until the owner answers. Which
//! fund company belongs to which depot is no sure case, so nothing is moved before the owner's "Ja" (`hand::move_to`),
//! and a "Nein" is kept and not asked again.

use std::collections::BTreeSet;

use jiff::Timestamp;
use rusqlite::{Connection, params};

use super::DepotError;
use crate::evaluations::CATEGORY;

/// The category whose money out may be a deposit (`parties::categories`).
const SAVING: &str = "Sparen und Anlegen";

/// A booking that may have paid into a depot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposed {
    pub booking: i64,
    pub day: String,
    /// Its party, else the other side the bank printed.
    pub payee: String,
    /// Money out, so below zero.
    pub cents: i64,
}

/// The bookings that may have paid into a depot, newest first: money out of an own account as its statement printed
/// it, from the opening of the depot on, half of no move and never one the owner took back or said "Nein" to here,
/// whose category says saving or investing or whose payee the owner already moved into this depot. Empty for an
/// account that is no depot.
pub fn proposed(conn: &Connection, account: i64) -> rusqlite::Result<Vec<Proposed>> {
    if !super::is_depot(conn, account)? {
        return Ok(Vec::new());
    }
    let Some(opening) = crate::accounts::opening(conn, account)? else {
        return Ok(Vec::new());
    };
    let moved = MovedPayees::of(conn, account)?;
    let candidates = candidates(conn, account, &opening.day.to_string())?;
    Ok(candidates
        .into_iter()
        .filter(|candidate| candidate.saving || moved.knows(candidate))
        .map(|candidate| candidate.proposed)
        .collect())
}

/// "Nein": the booking paid nothing into this depot and is not proposed to it again.
pub fn decline(
    conn: &Connection,
    account: i64,
    booking: i64,
    now: Timestamp,
) -> Result<(), DepotError> {
    if !super::is_depot(conn, account)? {
        return Err(DepotError::NotADepot);
    }
    conn.execute(
        "INSERT INTO depot_declined (account_id, booking_id, decided_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (account_id, booking_id) DO NOTHING",
        params![account, booking, now.to_string()],
    )?;
    Ok(())
}

/// "Rückgängig" of a "Nein": the booking may be proposed to this depot again.
pub fn ask_again(conn: &Connection, account: i64, booking: i64) -> Result<(), DepotError> {
    if !super::is_depot(conn, account)? {
        return Err(DepotError::NotADepot);
    }
    conn.execute(
        "DELETE FROM depot_declined WHERE account_id = ?1 AND booking_id = ?2",
        params![account, booking],
    )?;
    Ok(())
}

struct Candidate {
    proposed: Proposed,
    party: Option<i64>,
    ibans: Vec<String>,
    saving: bool,
}

/// A pair of any state keeps a booking out, as for the rules of "Künftig immer" (`depot::apply_rules`): an active one
/// is a move already, an undone one the owner's no. Only a half alone the app made gives way.
fn candidates(
    conn: &Connection,
    account: i64,
    opening_day: &str,
) -> rusqlite::Result<Vec<Candidate>> {
    let sql = format!(
        "SELECT b.id, b.day, b.amount_cents, coalesce(p.name, b.other_side, ''), b.party_id, b.other_side, b.purpose,
                coalesce(c.name = '{SAVING}' AND c.direction = 'out', 0)
         FROM bookings b
         LEFT JOIN parties p ON p.id = b.party_id
         LEFT JOIN categories c ON c.id = {CATEGORY}
         WHERE b.replaced_by IS NULL AND b.made_by IS NULL AND b.statement_id IS NOT NULL AND b.amount_cents < 0
           AND b.day >= ?2
           AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND NOT ({alone}))
           AND NOT EXISTS (SELECT 1 FROM depot_declined d WHERE d.account_id = ?1 AND d.booking_id = b.id)
         ORDER BY b.day DESC, b.id DESC",
        alone = crate::moves::alone_pair("m.")
    );
    conn.prepare(&sql)?
        .query_map(params![account, opening_day], |row| {
            let other_side: Option<String> = row.get(5)?;
            let purpose: String = row.get(6)?;
            Ok(Candidate {
                proposed: Proposed {
                    booking: row.get(0)?,
                    day: row.get(1)?,
                    cents: row.get(2)?,
                    payee: row.get(3)?,
                },
                party: row.get(4)?,
                ibans: crate::moves::ibans_of(other_side.as_deref(), &purpose),
                saving: row.get(7)?,
            })
        })?
        .collect()
}

/// The payees of the bookings already moved into a depot, by party and by an IBAN that is no own account's.
struct MovedPayees {
    parties: BTreeSet<i64>,
    ibans: BTreeSet<String>,
}

impl MovedPayees {
    fn of(conn: &Connection, account: i64) -> rusqlite::Result<Self> {
        let rows: Vec<(Option<i64>, Option<String>, String)> = conn
            .prepare(
                "SELECT o.party_id, o.other_side, o.purpose FROM booking_pairs m
                 JOIN bookings o ON o.id = m.out_booking JOIN bookings i ON i.id = m.in_booking
                 WHERE m.undone_at IS NULL AND i.account_id = ?1 AND o.statement_id IS NOT NULL",
            )?
            .query_map([account], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut moved = Self {
            parties: BTreeSet::new(),
            ibans: BTreeSet::new(),
        };
        let own: BTreeSet<String> = conn
            .prepare("SELECT iban FROM accounts WHERE iban IS NOT NULL")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for (party, other_side, purpose) in rows {
            moved.parties.extend(party);
            moved.ibans.extend(
                crate::moves::ibans_of(other_side.as_deref(), &purpose)
                    .into_iter()
                    .filter(|iban| !own.contains(iban)),
            );
        }
        Ok(moved)
    }

    fn knows(&self, candidate: &Candidate) -> bool {
        candidate
            .party
            .is_some_and(|party| self.parties.contains(&party))
            || candidate.ibans.iter().any(|iban| self.ibans.contains(iban))
    }
}

#[cfg(test)]
mod tests;
