//! A depot kept by hand: an account without statements of the kind Depot. What goes from an own account
//! into it is a move (`hand::move_to`), never spending, and "Künftig immer" makes that a rule for the payee of a savings
//! plan. What the depot is worth the owner enters on a day; its balance is the last value plus the bookings after it.
//! Deposits and values are kept apart, and no price or holding is fetched from anywhere. Which bookings may have paid
//! into a depot it proposes itself (`deposits`).

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::money::Cents;

pub mod deposits;

/// A later booking to the payee of "Umbuchung nach …" with "Künftig immer" was moved by itself.
pub const RULE_ALWAYS: &str = "move.always:1";

#[derive(Debug, thiserror::Error)]
pub enum DepotError {
    #[error("Einen Wert hat nur ein Depot.")]
    NotADepot,
    #[error("Das Depot beginnt am {0}. Ein Wert davor zählt in keinem Stand.")]
    BeforeOpening(String),
    #[error("Die Buchung nennt keinen Empfänger, an dem sich die nächste erkennen lässt.")]
    NoPayee,
    #[error("Nicht gefunden.")]
    NotFound,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

pub(crate) fn is_depot(conn: &Connection, account: i64) -> rusqlite::Result<bool> {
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
    value: Valued,
    now: Timestamp,
) -> Result<(), DepotError> {
    let Valued { day, worth: value } = value;
    if !is_depot(conn, account)? {
        return Err(DepotError::NotADepot);
    }
    if let Some(opening) = crate::accounts::opening(conn, account)?
        && day < opening.day
    {
        return Err(DepotError::BeforeOpening(crate::days::german(opening.day)));
    }
    conn.execute(
        "INSERT INTO depot_values (account_id, day, cents, source, entered_at) VALUES (?1, ?2, ?3, 'owner', ?4)
         ON CONFLICT (account_id, day) DO UPDATE SET cents = excluded.cents, entered_at = excluded.entered_at
         WHERE depot_values.cents IS NOT excluded.cents",
        params![account, day.to_string(), value.value(), now.to_string()],
    )?;
    Ok(())
}

/// The value of a day changed to another amount, another day or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Changed {
    pub from: Date,
    pub to: Valued,
}

/// Changes a value. A value the new day already has is replaced, as by "Wert am …".
pub fn change_value(
    conn: &Connection,
    account: i64,
    change: Changed,
    now: Timestamp,
) -> Result<(), DepotError> {
    let Changed { from, to } = change;
    let tx = crate::archive::atomic(conn)?;
    remove_value(&tx, account, from)?;
    set_value(&tx, account, to, now)?;
    tx.commit()?;
    Ok(())
}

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

/// What the owner said a depot was worth at the end of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Valued {
    pub day: Date,
    pub worth: Cents,
}

/// The last value entered up to a day. A stored day that is none is no value.
pub fn value_on(conn: &Connection, account: i64, day: Date) -> rusqlite::Result<Option<Valued>> {
    let found: Option<(String, i64)> = conn
        .query_row(
            "SELECT day, cents FROM depot_values WHERE account_id = ?1 AND day <= ?2 ORDER BY day DESC LIMIT 1",
            params![account, day.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(found.and_then(|(day, cents)| valued(&day, cents)))
}

/// Every value of an account, oldest first. A stored day that is none is left out.
pub fn values(conn: &Connection, account: i64) -> rusqlite::Result<Vec<Valued>> {
    let rows: Vec<(String, i64)> = conn
        .prepare("SELECT day, cents FROM depot_values WHERE account_id = ?1 ORDER BY day")?
        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(day, cents)| valued(&day, cents))
        .collect())
}

fn valued(day: &str, cents: i64) -> Option<Valued> {
    Some(Valued {
        day: day.parse().ok()?,
        worth: Cents::new(cents),
    })
}

/// What the value of a depot changed by beyond what was paid in or taken out, since its first value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gain {
    pub since: Date,
    pub cents: Cents,
}

/// The newest value less the first and less the deposits and withdrawals after the first value's day up to the
/// newest one's: what was in the depot before its first value is inside that value, so it is no gain. None before a
/// second value. A gain is shown, never counted as income (knowledge/decision-evaluations.md).
pub fn gain(conn: &Connection, account: i64) -> rusqlite::Result<Option<Gain>> {
    let values = values(conn, account)?;
    let (Some(first), Some(newest)) = (values.first(), values.last()) else {
        return Ok(None);
    };
    if first.day == newest.day {
        return Ok(None);
    }
    let between: i64 = conn.query_row(
        "SELECT coalesce(sum(amount_cents), 0) FROM bookings WHERE account_id = ?1 AND replaced_by IS NULL AND day > ?2 AND day <= ?3",
        params![account, first.day.to_string(), newest.day.to_string()],
        |row| row.get(0),
    )?;
    Ok(Some(Gain {
        since: first.day,
        cents: Cents::new(newest.worth.value() - first.worth.value() - between),
    }))
}

/// What was paid into a depot and what it is worth, kept apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depot {
    /// The opening and every deposit and withdrawal, whatever the depot is worth.
    pub paid_in: Cents,
    /// The last value the owner entered.
    pub value: Option<Valued>,
}

/// What stands in a depot as of a day. None for an account that is no depot.
pub fn of(conn: &Connection, account: i64, day: Date) -> rusqlite::Result<Option<Depot>> {
    if !is_depot(conn, account)? {
        return Ok(None);
    }
    Ok(Some(Depot {
        // Before its opening nothing was paid in.
        paid_in: crate::accounts::counted_on(conn, account, day)?.unwrap_or(Cents::ZERO),
        value: value_on(conn, account, day)?,
    }))
}

/// Whether "Künftig immer" can know the payee of a booking, asked before the move is made.
pub fn can_always(conn: &Connection, booking: i64) -> Result<(), DepotError> {
    Payee::of(conn, booking).map(|_| ())
}

/// Whether a move holds for this booking alone or also for the later bookings to its payee ("Künftig immer").
#[derive(Debug, Clone, Copy, serde::Deserialize, specta::Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Moving {
    Once,
    Always,
}

/// "Umbuchung nach …" as the owner asked it: a booking into an account by hand, once or "Künftig immer".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveAsked {
    pub booking: i64,
    pub account: i64,
    pub moving: Moving,
}

#[derive(Debug, thiserror::Error)]
pub enum MoveError {
    #[error(transparent)]
    Hand(#[from] crate::hand::HandError),
    #[error(transparent)]
    Depot(#[from] DepotError),
}

/// Moves the booking and, for "Künftig immer", makes the rule and moves at once what it takes already in the
/// archive, all as one change. Returns the pair, whose "Rückgängig" also ends the rule.
pub fn move_by_owner(
    conn: &Connection,
    asked: MoveAsked,
    now: Timestamp,
) -> Result<i64, MoveError> {
    let MoveAsked {
        booking,
        account,
        moving,
    } = asked;
    let tx = crate::archive::atomic(conn).map_err(DepotError::from)?;
    if moving == Moving::Always {
        // Asked first, so a booking without a payee is not moved without its rule.
        can_always(&tx, booking)?;
    }
    let pair = crate::hand::move_to(&tx, booking, account, now)?;
    if moving == Moving::Always {
        let made = OwnersMove {
            booking,
            account,
            pair,
        };
        always(&tx, made, now)?;
        apply_rules(&tx, now).map_err(DepotError::from)?;
    }
    tx.commit().map_err(DepotError::from)?;
    Ok(pair)
}

/// The owner's move of a booking into an account by hand, as `hand::move_to` made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnersMove {
    pub booking: i64,
    pub account: i64,
    pub pair: i64,
}

/// "Künftig immer": from the owner's move, later bookings to the same payee are moved into its account by
/// themselves. Returns the rule.
pub fn always(conn: &Connection, made: OwnersMove, now: Timestamp) -> Result<i64, DepotError> {
    let OwnersMove {
        booking,
        account,
        pair,
    } = made;
    let payee = Payee::of(conn, booking)?;
    conn.execute(
        "INSERT INTO move_rules (account_id, iban, party_id, since_day, pair_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![account, payee.iban, payee.party, payee.since_day, pair, now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// What "Künftig immer" knows the payee of a booking by: an IBAN in its text that is not an own account's, else its
/// party. The IBAN is the surer key, so a payee with an IBAN holds no party.
struct Payee {
    iban: Option<String>,
    party: Option<i64>,
    /// The day of the booking, from which the rule holds.
    since_day: String,
}

impl Payee {
    fn of(conn: &Connection, booking: i64) -> Result<Self, DepotError> {
        let (other_side, purpose, party, day): (Option<String>, String, Option<i64>, String) = conn
            .query_row(
                "SELECT other_side, purpose, party_id, day FROM bookings WHERE id = ?1",
                [booking],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
            .ok_or(DepotError::NotFound)?;
        let mut iban = None;
        for candidate in crate::moves::ibans_of(other_side.as_deref(), &purpose) {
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
        let party = if iban.is_some() { None } else { party };
        Ok(Self {
            iban,
            party,
            since_day: day,
        })
    }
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

/// Moves every booking a rule of "Künftig immer" speaks for: a booking of a statement out of an own account, from the
/// day of the rule on, to the rule's payee, that is half of no move and was never one the owner took back. Each is a
/// pair of `RULE_ALWAYS` with its half on the account of the rule, a decision `moves::undo` takes back. Returns how
/// many were moved. No transaction of its own: the search of the moves runs inside the one of the stage that read a
/// statement.
pub fn apply_rules(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let rules = running_rules(conn)?;
    if rules.is_empty() {
        return Ok(0);
    }
    let mut moved = 0;
    for booking in open_bookings(conn)? {
        let Some((rule, by)) = rule_for(&rules, &booking) else {
            continue;
        };
        // A booking before the opening of the account would count in no balance, so it stays what it was. So does
        // one whose day is none.
        let Ok(on) = booking.day.parse::<Date>() else {
            continue;
        };
        if crate::accounts::opening(conn, rule.account)?.is_some_and(|opening| on < opening.day) {
            continue;
        }
        booking.move_by(conn, rule, by, now)?;
        moved += 1;
    }
    Ok(moved)
}

struct Rule {
    id: i64,
    account: i64,
    iban: Option<String>,
    party: Option<i64>,
    since_day: String,
}

/// What a rule knew the payee of a booking by, as the inputs of the pair hold it.
#[derive(Clone, Copy)]
enum By {
    Iban,
    Party,
}

impl By {
    fn code(self) -> &'static str {
        match self {
            By::Iban => "iban",
            By::Party => "party",
        }
    }
}

struct Open {
    id: i64,
    day: String,
    cents: i64,
    kind: String,
    other_side: Option<String>,
    purpose: String,
    party: Option<i64>,
}

fn running_rules(conn: &Connection) -> rusqlite::Result<Vec<Rule>> {
    conn.prepare(
        "SELECT r.id, r.account_id, r.iban, r.party_id, r.since_day FROM move_rules r
             JOIN accounts a ON a.id = r.account_id AND a.by_hand = 1 WHERE r.ended_at IS NULL ORDER BY r.id",
    )?
    .query_map([], |row| {
        Ok(Rule {
            id: row.get(0)?,
            account: row.get(1)?,
            iban: row.get(2)?,
            party: row.get(3)?,
            since_day: row.get(4)?,
        })
    })?
    .collect()
}

/// A pair of any state keeps a booking out: an active one is a move already, an undone one is the owner's no. Only a
/// half alone the app made gives way: the owner's rule knows where the money went.
fn open_bookings(conn: &Connection) -> rusqlite::Result<Vec<Open>> {
    conn.prepare(&format!(
        "SELECT b.id, b.day, b.amount_cents, b.kind, b.other_side, b.purpose, b.party_id FROM bookings b
             WHERE b.replaced_by IS NULL AND b.made_by IS NULL AND b.statement_id IS NOT NULL AND b.amount_cents < 0
               AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND NOT ({}))
             ORDER BY b.day, b.id",
        crate::moves::alone_pair("p.")
    ))?
    .query_map([], |row| {
        Ok(Open {
            id: row.get(0)?,
            day: row.get(1)?,
            cents: row.get(2)?,
            kind: row.get(3)?,
            other_side: row.get(4)?,
            purpose: row.get(5)?,
            party: row.get(6)?,
        })
    })?
    .collect()
}

/// The first rule that speaks for a booking, with what it knows the payee by.
fn rule_for<'a>(rules: &'a [Rule], booking: &Open) -> Option<(&'a Rule, By)> {
    let ibans = crate::moves::ibans_of(booking.other_side.as_deref(), &booking.purpose);
    rules.iter().find_map(|rule| {
        if booking.day < rule.since_day {
            return None;
        }
        match (&rule.iban, rule.party) {
            (Some(iban), _) => ibans.contains(iban).then_some((rule, By::Iban)),
            (None, Some(party)) => (booking.party == Some(party)).then_some((rule, By::Party)),
            (None, None) => None,
        }
    })
}

impl Open {
    fn move_by(
        &self,
        conn: &Connection,
        rule: &Rule,
        by: By,
        now: Timestamp,
    ) -> rusqlite::Result<()> {
        crate::moves::release_alone(conn, self.id)?;
        let half = crate::moves::Mirrored {
            day: &self.day,
            cents: self.cents,
            kind: &self.kind,
            other_side: self.other_side.as_deref(),
            purpose: &self.purpose,
        }
        .store_on(conn, rule.account, RULE_ALWAYS)?;
        crate::moves::Pair {
            out: self.id,
            into: Some(half),
            rule: RULE_ALWAYS,
            inputs: json!({ "rule": rule.id, "by": by.code(), "day": self.day, "cents": self.cents.abs() }),
        }
        .store(conn, now)?;
        Ok(())
    }
}

#[cfg(test)]
mod never_counted;
#[cfg(test)]
mod tests;
