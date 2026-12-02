//! A depot kept by hand (FA-94, #160): an account without statements of the kind Depot. What goes from an own account
//! into it is a move (`hand::move_to`), never spending, and "Künftig immer" makes that a rule for the payee of a savings
//! plan. What the depot is worth the owner enters on a day; its balance is the last value plus the bookings after it.
//! Deposits and values are kept apart, and no price or holding is fetched from anywhere.

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::money::Cents;

/// A later booking to the payee of "Umbuchung nach …" with "Künftig immer" was moved by itself.
pub const RULE_ALWAYS: &str = "move.always:1";

#[derive(Debug, thiserror::Error)]
pub enum DepotError {
    #[error("Einen Wert hat nur ein Depot.")]
    NotADepot,
    #[error(
        "Das Depot beginnt mit seinem Startsaldo am {0}. Ein Wert davor zählt in keinem Stand."
    )]
    BeforeOpening(String),
    #[error("Die Buchung nennt keinen Empfänger, an dem sich die nächste erkennen lässt.")]
    NoPayee,
    #[error("Nicht gefunden.")]
    NotFound,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// Whether the account is a depot kept by hand.
pub fn is_depot(conn: &Connection, account: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM accounts WHERE id = ?1 AND kind = 'depot' AND by_hand = 1",
            [account],
            |_| Ok(true),
        )
        .optional()?
        .is_some())
}

/// "Wert am …": what the depot is worth at the end of a day, in whole cents, as a value of the owner. A second value
/// of the same day takes the place of the first, the owner corrects their own word.
pub fn set_value(
    conn: &Connection,
    account: i64,
    day: Date,
    value: Cents,
    now: Timestamp,
) -> Result<(), DepotError> {
    if !is_depot(conn, account)? {
        return Err(DepotError::NotADepot);
    }
    if let Some(opening) = crate::accounts::opening(conn, account)?
        && day < opening.day
    {
        return Err(DepotError::BeforeOpening(
            opening.day.strftime("%d.%m.%Y").to_string(),
        ));
    }
    conn.execute(
        "INSERT INTO depot_values (account_id, day, cents, source, entered_at) VALUES (?1, ?2, ?3, 'owner', ?4)
         ON CONFLICT (account_id, day) DO UPDATE SET cents = excluded.cents, entered_at = excluded.entered_at",
        params![account, day.to_string(), value.value(), now.to_string()],
    )?;
    Ok(())
}

/// Takes the value of a day away again, such as one typed on the wrong day.
pub fn remove_value(conn: &Connection, account: i64, day: Date) -> Result<(), DepotError> {
    let removed = conn.execute(
        "DELETE FROM depot_values WHERE account_id = ?1 AND day = ?2",
        params![account, day.to_string()],
    )?;
    if removed == 0 {
        return Err(DepotError::NotFound);
    }
    Ok(())
}

/// The last value entered up to a day, with its day.
pub fn value_on(
    conn: &Connection,
    account: i64,
    day: Date,
) -> rusqlite::Result<Option<(Date, Cents)>> {
    let found: Option<(String, i64)> = conn
        .query_row(
            "SELECT day, cents FROM depot_values WHERE account_id = ?1 AND day <= ?2 ORDER BY day DESC LIMIT 1",
            params![account, day.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(found.and_then(|(day, cents)| Some((day.parse().ok()?, Cents::new(cents)))))
}

/// Every value of an account, oldest first.
pub fn values(conn: &Connection, account: i64) -> rusqlite::Result<Vec<(Date, Cents)>> {
    let rows: Vec<(String, i64)> = conn
        .prepare("SELECT day, cents FROM depot_values WHERE account_id = ?1 ORDER BY day")?
        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(day, cents)| Some((day.parse().ok()?, Cents::new(cents))))
        .collect())
}

/// A depot as Konten shows it: what was paid in and what it is worth, kept apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depot {
    /// The opening and every deposit and withdrawal, whatever the depot is worth.
    pub paid_in: Cents,
    /// The last value the owner entered, with its day.
    pub value: Option<(Date, Cents)>,
}

/// What stands in a depot as of a day. None for an account that is no depot.
pub fn of(conn: &Connection, account: i64, day: Date) -> rusqlite::Result<Option<Depot>> {
    if !is_depot(conn, account)? {
        return Ok(None);
    }
    Ok(Some(Depot {
        paid_in: crate::accounts::counted_on(conn, account, day)?.unwrap_or(Cents::new(0)),
        value: value_on(conn, account, day)?,
    }))
}

/// What "Künftig immer" knows the payee of a booking by: an IBAN in its text that is not an own account's, else its
/// party.
fn payee_of(
    conn: &Connection,
    booking: i64,
) -> Result<(Option<String>, Option<i64>, String), DepotError> {
    let (other_side, purpose, party, day): (Option<String>, String, Option<i64>, String) = conn
        .query_row(
            "SELECT other_side, purpose, party_id, day FROM bookings WHERE id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?
        .ok_or(DepotError::NotFound)?;
    let text = format!("{} {purpose}", other_side.as_deref().unwrap_or(""));
    let mut iban = None;
    for candidate in crate::moves::ibans_in(&text) {
        let own: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM accounts WHERE iban = ?1)",
            [&candidate],
            |row| row.get(0),
        )?;
        if !own {
            iban = Some(candidate);
            break;
        }
    }
    if iban.is_none() && party.is_none() {
        return Err(DepotError::NoPayee);
    }
    // The IBAN is the surer key, so a rule by IBAN keeps no party.
    let party = if iban.is_some() { None } else { party };
    Ok((iban, party, day))
}

/// Whether "Künftig immer" can know the payee of a booking, asked before the move is made.
pub fn can_always(conn: &Connection, booking: i64) -> Result<(), DepotError> {
    payee_of(conn, booking).map(|_| ())
}

/// "Künftig immer": from the owner's move `pair` of `booking` into `account`, later bookings to the same payee are
/// moved there by themselves. Returns the rule.
pub fn always(
    conn: &Connection,
    booking: i64,
    account: i64,
    pair: i64,
    now: Timestamp,
) -> Result<i64, DepotError> {
    let (iban, party, day) = payee_of(conn, booking)?;
    conn.execute(
        "INSERT INTO move_rules (account_id, iban, party_id, since_day, pair_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![account, iban, party, day, pair, now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// "Rückgängig" of the move a rule came from ends the rule: what the owner took back is not done again. The moves
/// the rule already made stay, each with its own "Rückgängig".
pub(crate) fn end_rule_of(conn: &Connection, pair: i64, now: Timestamp) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE move_rules SET ended_at = ?2 WHERE pair_id = ?1 AND ended_at IS NULL",
        params![pair, now.to_string()],
    )?;
    Ok(())
}

/// A rule as `apply_rules` reads it: id, account, IBAN, party, since.
type Rule = (i64, i64, Option<String>, Option<i64>, String);
/// A booking a rule may move: id, day, cents, kind, other side, purpose, party.
type Open = (
    i64,
    String,
    i64,
    String,
    Option<String>,
    String,
    Option<i64>,
);

/// Moves every booking a rule of "Künftig immer" speaks for: a booking of a statement out of an own account, from the
/// day of the rule on, to the rule's payee, that is half of no move and was never one the owner took back. Each is a
/// pair of `RULE_ALWAYS` with its half on the account of the rule, a decision `moves::undo` takes back. Returns how
/// many were moved.
pub fn apply_rules(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let rules: Vec<Rule> = conn
        .prepare(
            "SELECT r.id, r.account_id, r.iban, r.party_id, r.since_day FROM move_rules r
             JOIN accounts a ON a.id = r.account_id AND a.by_hand = 1 WHERE r.ended_at IS NULL ORDER BY r.id",
        )?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    if rules.is_empty() {
        return Ok(0);
    }
    let open: Vec<Open> = conn
        .prepare(&format!(
            // A pair of any state keeps a booking out: an active one is a move already, an undone one is the owner's no.
            // Only a half alone the app made (#171) gives way: the owner's rule knows where the money went.
            "SELECT b.id, b.day, b.amount_cents, b.kind, b.other_side, b.purpose, b.party_id FROM bookings b
             WHERE b.replaced_by IS NULL AND b.made_by IS NULL AND b.statement_id IS NOT NULL AND b.amount_cents < 0
               AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND NOT ({}))
             ORDER BY b.day, b.id",
            crate::moves::alone_pair("p.")
        ))?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (booking, day, cents, kind, other_side, purpose, party) in open {
        let text = format!("{} {purpose}", other_side.as_deref().unwrap_or(""));
        let ibans = crate::moves::ibans_in(&text);
        let Some((rule, account, by)) = rules.iter().find_map(|(id, account, iban, of, since)| {
            if day < *since {
                return None;
            }
            match (iban, of) {
                (Some(iban), _) => ibans.contains(iban).then_some((*id, *account, "iban")),
                (None, Some(of)) => (party == Some(*of)).then_some((*id, *account, "party")),
                (None, None) => None,
            }
        }) else {
            continue;
        };
        // A booking before the opening of the account would count in no balance (#127), so it stays what it was.
        let Ok(on) = day.parse::<Date>() else {
            continue;
        };
        if crate::accounts::opening(conn, account)?.is_some_and(|opening| on < opening.day) {
            continue;
        }
        // No transaction of its own: the search of the moves runs inside the one of the stage that read a statement.
        let tx = conn;
        crate::moves::release_alone(tx, booking)?;
        tx.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, made_by) VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![account, day, -cents, kind, other_side, purpose, RULE_ALWAYS],
        )?;
        let half = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                booking,
                half,
                RULE_ALWAYS,
                json!({ "rule": rule, "by": by, "day": day, "cents": cents.abs() }).to_string(),
                now.to_string()
            ],
        )?;
        moved += 1;
    }
    Ok(moved)
}

#[cfg(test)]
mod tests;
