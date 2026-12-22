//! The balance of each account on each day, held against the bank. The balance is the
//! opening balance plus the bookings up to the day, and every balance a statement printed is a
//! proof of it. A difference or a gap between two statements is a finding, never hidden.

pub mod kinds;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use crate::money::Cents;

/// As `accounts.opening_source` holds an opening the owner typed.
pub(crate) const OPENING_BY_OWNER: &str = "owner";

/// Which bookings of account `?1` its opening on day `?2` does not hold already: those after its day,
/// those of the earliest statement a bank dated with the day of the statement before, and on an
/// account without statements those of its day too, as the owner opens it at the start of that day:
/// a booking by hand on the day the owner made the account counts.
pub(crate) const AFTER_OPENING: &str = "(day > ?2 OR statement_id IN (SELECT id FROM statements WHERE account_id = ?1 AND opening_day = ?2)
     OR (day = ?2 AND (SELECT by_hand FROM accounts WHERE id = ?1) = 1))";

/// The balance an account starts with, at the end of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    pub day: Date,
    pub balance: Cents,
    pub by_owner: bool,
}

/// `None` without an opening, or with one whose stored day is none.
pub fn opening(conn: &Connection, account: i64) -> rusqlite::Result<Option<Opening>> {
    let row: Option<(Option<i64>, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT opening_cents, opening_day, opening_source FROM accounts WHERE id = ?1",
            [account],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    Ok(row.and_then(|(cents, day, source)| {
        Some(Opening {
            day: parse_day(&day?)?,
            balance: Cents::new(cents?),
            by_owner: source.as_deref() == Some(OPENING_BY_OWNER),
        })
    }))
}

/// Takes the opening from the earliest statement of the account, so an earlier statement read
/// later moves it back. An opening the owner typed is never written over.
pub fn refresh_opening(conn: &Connection, account: i64) -> rusqlite::Result<()> {
    if opening(conn, account)?.is_some_and(|known| known.by_owner) {
        return Ok(());
    }
    let earliest: Option<(String, i64)> = conn
        .query_row(
            "SELECT opening_day, opening_cents FROM statements WHERE account_id = ?1 ORDER BY opening_day, id LIMIT 1",
            [account],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match earliest {
        Some((day, cents)) => conn.execute(
            "UPDATE accounts SET opening_day = ?2, opening_cents = ?3, opening_source = 'statement' WHERE id = ?1",
            params![account, day, cents],
        )?,
        None => conn.execute(
            "UPDATE accounts SET opening_day = NULL, opening_cents = NULL, opening_source = NULL WHERE id = ?1",
            [account],
        )?,
    };
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum OpeningError {
    #[error("Der Startsaldo kommt vom ersten Kontoauszug.")]
    FromStatement,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// "Startsaldo …": the balance an account started with, by the owner. Refused where its statements give one.
pub fn set_owners_opening(
    conn: &Connection,
    account: i64,
    day: Date,
    balance: Cents,
) -> Result<(), OpeningError> {
    if opening(conn, account)?.is_some_and(|opening| !opening.by_owner) {
        return Err(OpeningError::FromStatement);
    }
    set_opening(conn, account, day, balance)?;
    Ok(())
}

/// The owner's opening balance of an account, kept over every statement.
pub fn set_opening(
    conn: &Connection,
    account: i64,
    day: Date,
    balance: Cents,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE accounts SET opening_day = ?2, opening_cents = ?3, opening_source = 'owner' WHERE id = ?1",
        params![account, day.to_string(), balance.value()],
    )?;
    Ok(())
}

/// The balance at the end of a day. `None` before the opening or without one. For a depot with a value
/// the owner entered up to the day it is the last such value plus the bookings after the value's
/// day, since what a depot is worth is not what was paid in. For every other account it is what its
/// bookings count (`counted_on`).
pub fn balance_on(conn: &Connection, account: i64, day: Date) -> rusqlite::Result<Option<Cents>> {
    if opening_on(conn, account, day)?.is_none() {
        return Ok(None);
    }
    if let Some(valued) = crate::depot::value_on(conn, account, day)? {
        let after: i64 = conn.query_row(
            "SELECT coalesce(sum(amount_cents), 0) FROM bookings WHERE account_id = ?1 AND replaced_by IS NULL AND day > ?2 AND day <= ?3",
            params![account, valued.day.to_string(), day.to_string()],
            |row| row.get(0),
        )?;
        return Ok(valued.worth.checked_add(Cents::new(after)));
    }
    counted_on(conn, account, day)
}

/// What the bookings of an account count at the end of a day: the opening plus the bookings after its
/// day up to this one, those another booking replaced left out. `None` before the opening or without
/// one. For a depot this is what was paid in.
pub fn counted_on(conn: &Connection, account: i64, day: Date) -> rusqlite::Result<Option<Cents>> {
    let Some(start) = opening_on(conn, account, day)? else {
        return Ok(None);
    };
    // A booking of the earliest statement may carry the day of its old balance (a bank dates it
    // with the statement before): its old balance does not hold it, so it counts.
    let amounts: Vec<i64> = conn
        .prepare(
            &format!("SELECT amount_cents FROM bookings WHERE account_id = ?1 AND replaced_by IS NULL AND day <= ?3 AND {AFTER_OPENING}"),
        )?
        .query_map(params![account, start.day.to_string(), day.to_string()], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(amounts.into_iter().try_fold(start.balance, |sum, cents| {
        sum.checked_add(Cents::new(cents))
    }))
}

/// What does not match between the archive and the bank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// The balance the archive counts differs from the one the bank printed on that day.
    Differs {
        day: Date,
        bank: Cents,
        counted: Cents,
    },
    /// The next statement does not start where the one before ended.
    Gap {
        after: Date,
        until: Date,
        closing: Cents,
        opening: Cents,
    },
    /// There is no opening balance to count from.
    NoOpening,
}

impl Finding {
    pub fn is_gap(&self) -> bool {
        matches!(self, Self::Gap { .. })
    }

    /// German, for the owner.
    pub fn sentence(&self) -> String {
        match self {
            Self::Differs { day, bank, counted } => format!(
                "Am {} zeigt die Bank {bank}, das Archiv zählt {counted}.",
                crate::days::german(*day)
            ),
            Self::Gap {
                after,
                until,
                closing,
                opening,
            } if closing == opening => format!(
                "Zwischen dem {} und dem {} fehlt ein Kontoauszug.",
                crate::days::german(*after),
                crate::days::german(*until)
            ),
            Self::Gap {
                after,
                until,
                closing,
                opening,
            } => format!(
                "Der Auszug bis {} endet mit {closing}, der nächste ab {} beginnt mit {opening}: dazwischen fehlt etwas.",
                crate::days::german(*after),
                crate::days::german(*until)
            ),
            Self::NoOpening => "Für dieses Konto gibt es keinen Startsaldo.".into(),
        }
    }
}

/// Every finding of an account, oldest first: the balance on each closing day of a statement
/// against the bank's, and each gap between two statements the account's rhythm expects one in,
/// so none for an account that expects no statements.
pub fn findings(conn: &Connection, account: i64) -> rusqlite::Result<Vec<Finding>> {
    let Some(start) = opening(conn, account)? else {
        return Ok(vec![Finding::NoOpening]);
    };
    let statements = crate::statements::overlap::load(conn, account)?;
    let expects = kinds::of(conn, account)?.expects;
    let mut found = Vec::new();
    let mut before: Option<(Date, Cents)> = None;
    for (at, statement) in statements.iter().enumerate() {
        let (Some(opening_day), Some(closing_day)) = (
            parse_day(&statement.opening_day),
            parse_day(&statement.closing_day),
        ) else {
            // A statement whose stored day is none proves nothing.
            continue;
        };
        let (opening_cents, closing_cents) = (
            Cents::new(statement.opening_cents),
            Cents::new(statement.closing_cents),
        );
        if let Some((after, closing)) = before {
            // A statement may start on the day the one before ended, or cover days of it (a CSV
            // over PDF months). Only a later start or another balance is a gap.
            let apart = if opening_day > after {
                expects.expects_between(after, opening_day)
            } else {
                opening_day == after && opening_cents != closing && expects != kinds::Expects::None
            };
            if apart {
                found.push(Finding::Gap {
                    after,
                    until: opening_day,
                    closing,
                    opening: opening_cents,
                });
            }
        }
        if let Some(counted) = counted_through(start, &statements[..=at])
            && counted != closing_cents
        {
            found.push(Finding::Differs {
                day: closing_day,
                bank: closing_cents,
                counted,
            });
        }
        before = Some(match before {
            Some((after, closing)) if after > closing_day => (after, closing),
            _ => (closing_day, closing_cents),
        });
    }
    Ok(found)
}

/// An account with its balance on a day and the last one the bank printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedAccount {
    pub id: i64,
    pub name: String,
    pub iban: Option<String>,
    pub balance: Option<Cents>,
    pub bank_balance: Option<Printed>,
    pub findings: Vec<Finding>,
    /// Kept by the owner, so no statement can ever reach it.
    pub by_hand: bool,
}

/// A balance the bank printed at the close of a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Printed {
    pub day: Date,
    pub balance: Cents,
}

pub fn list(conn: &Connection, today: Date) -> rusqlite::Result<Vec<ListedAccount>> {
    let accounts: Vec<(i64, String, Option<String>)> = conn
        .prepare("SELECT id, name, iban FROM accounts ORDER BY name, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    accounts
        .into_iter()
        .map(|(id, name, iban)| {
            let bank: Option<(String, i64)> = conn
                .query_row(
                    "SELECT closing_day, closing_cents FROM statements WHERE account_id = ?1 ORDER BY closing_day DESC, id DESC LIMIT 1",
                    [id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            Ok(ListedAccount {
                id,
                name,
                iban,
                balance: balance_on(conn, id, today)?,
                bank_balance: bank.and_then(|(day, cents)| {
                    Some(Printed {
                        day: parse_day(&day)?,
                        balance: Cents::new(cents),
                    })
                }),
                findings: findings(conn, id)?,
                by_hand: crate::hand::is_by_hand(conn, id)?,
            })
        })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum RenameError {
    #[error("Gib dem Konto einen Namen.")]
    Empty,
    #[error("Ein Konto heißt schon so.")]
    Taken,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// "Konto umbenennen …": the name only, bank and IBAN stay. A statement read later does not write
/// over it, the name is set only for a new account.
pub fn rename(conn: &Connection, account: i64, name: &str) -> Result<(), RenameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(RenameError::Empty);
    }
    let taken: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE name = ?1 AND id <> ?2)",
        params![name, account],
        |row| row.get(0),
    )?;
    if taken {
        return Err(RenameError::Taken);
    }
    conn.execute(
        "UPDATE accounts SET name = ?2 WHERE id = ?1",
        params![account, name],
    )?;
    Ok(())
}

/// The balance the archive counts at the end of a statement: the opening plus the bookings of
/// every statement of the account up to this one, each counted with its own statement. A bank
/// that dates a booking with the day of the statement before so does not move it into that one.
/// Of statements that overlap, the newer ones up to this one count: a later statement does
/// not take a booking away from the reckoning of an earlier one. The statements come oldest first.
fn counted_through(
    start: Opening,
    statements: &[crate::statements::overlap::Covered],
) -> Option<Cents> {
    let opening_day = start.day.to_string();
    let up_to: Vec<&crate::statements::overlap::Covered> = statements
        .iter()
        .filter(|statement| statement.opening_day >= opening_day)
        .collect();
    let replaced = crate::statements::overlap::assign(&up_to);
    up_to
        .iter()
        .flat_map(|statement| &statement.bookings)
        .filter(|booking| !replaced.contains_key(&booking.id))
        .try_fold(start.balance, |sum, booking| {
            sum.checked_add(Cents::new(booking.amount))
        })
}

/// The opening of an account when it holds on a day: `None` before the opening or without one.
fn opening_on(conn: &Connection, account: i64, day: Date) -> rusqlite::Result<Option<Opening>> {
    Ok(opening(conn, account)?.filter(|start| day >= start.day))
}

fn parse_day(text: &str) -> Option<Date> {
    text.parse().ok()
}

#[cfg(test)]
mod tests;
