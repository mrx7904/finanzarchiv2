//! The money of everyday life: the current accounts and the cash, each with its last known balance, and the runs that
//! pay from them. The owner's word (2026-12-22): what lies on a savings account or in a depot is not available. A
//! credit card holds no money, but what is bought with it goes out, so its spending counts and its balance does not.

use std::collections::HashSet;

use jiff::civil::Date;
use rusqlite::{Connection, params};

use super::expected::everyday;
use super::{Everyday, plus_days};
use crate::accounts::kinds::Kind;
use crate::recurring::{self, Recurring};
use crate::{
    balances,
    recurring::moves::{RegularMove, regular_moves},
};

/// An account whose last statement is older than this says nothing of a week of today: a quarter of a year and some
/// days, so a statement by quarter still counts.
const MAX_DAYS_KNOWN: i64 = 100;

/// An account money is spent from.
pub(super) struct Purse {
    pub(super) known: Date,
    /// None with too few bookings, for an account left at nothing and for one whose statements ended long ago.
    pub(super) everyday: Option<Everyday>,
}

/// A run that pays from a purse, expected from the day after the last known day of its account.
pub(super) struct PurseRun {
    pub(super) run: Recurring,
    pub(super) moved: bool,
    pub(super) from: Date,
}

pub(super) struct Purses {
    pub(super) balance: i64,
    /// The last known day of the current accounts and the cash.
    pub(super) known: Date,
    pub(super) purses: Vec<Purse>,
    pub(super) runs: Vec<PurseRun>,
}

struct Opened {
    id: i64,
    held: bool,
    balance: i64,
    known: Date,
}

impl Opened {
    /// Whether nothing more is spent from it: it holds nothing, or its last statement is long ago.
    fn is_over(&self, today: Date) -> bool {
        (self.held && self.balance == 0)
            || i64::from((today - self.known).get_days()) > MAX_DAYS_KNOWN
    }
}

impl Purses {
    /// `None` without a balance of a current account or of cash.
    pub(super) fn read(conn: &Connection, today: Date) -> rusqlite::Result<Option<Self>> {
        let opened = opened(conn, today)?;
        let Some(known) = opened
            .iter()
            .filter(|one| one.held)
            .map(|one| one.known)
            .max()
        else {
            return Ok(None);
        };
        let found = recurring::found(conn, today)?;
        let ids: Vec<i64> = opened.iter().map(|one| one.id).collect();
        let moves = regular_moves(conn, &ids, recurring::known_until(conn, today)?)?;
        let recurring_bookings: HashSet<i64> = found
            .iter()
            .flat_map(|run| run.bookings.iter().copied())
            .collect();
        let mut purses = Vec::new();
        for one in &opened {
            purses.push(Purse {
                known: one.known,
                everyday: if one.is_over(today) {
                    None
                } else {
                    everyday(conn, one.id, one.known, &recurring_bookings)?
                },
            });
        }
        let runs = runs_of(conn, &opened, found, moves)?;
        Ok(Some(Self {
            balance: opened
                .iter()
                .filter(|one| one.held)
                .map(|one| one.balance)
                .sum(),
            known,
            purses,
            runs,
        }))
    }
}

/// The runs and the regular moves of the accounts, each from the day after its account is known to. A run paid from
/// another account, such as the interest of a savings account, is none of these purses.
fn runs_of(
    conn: &Connection,
    opened: &[Opened],
    found: Vec<Recurring>,
    moves: Vec<RegularMove>,
) -> rusqlite::Result<Vec<PurseRun>> {
    let from_of = |account: i64| {
        opened
            .iter()
            .find(|one| one.id == account)
            .map(|one| plus_days(one.known, 1))
    };
    let mut runs = Vec::new();
    for run in found {
        let Some(last) = run.bookings.last() else {
            continue;
        };
        let account: i64 = conn.query_row(
            "SELECT account_id FROM bookings WHERE id = ?1",
            params![last],
            |row| row.get(0),
        )?;
        if let Some(from) = from_of(account) {
            runs.push(PurseRun {
                run,
                moved: false,
                from,
            });
        }
    }
    runs.extend(moves.into_iter().filter_map(|one| {
        from_of(one.from).map(|from| PurseRun {
            run: one.run,
            moved: true,
            from,
        })
    }));
    Ok(runs)
}

/// The accounts money is spent from that have an opening, with their balance at the end of their last day up to today.
fn opened(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Opened>> {
    let accounts: Vec<(i64, String)> = conn
        .prepare("SELECT id, kind FROM accounts ORDER BY id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (id, kind) in accounts {
        let held = match Kind::parse(&kind) {
            Some(Kind::Giro | Kind::Cash) => true,
            Some(Kind::Card) => false,
            _ => continue,
        };
        if let Some(last) = balances::on(&balances::of_account(conn, id)?, today) {
            out.push(Opened {
                id,
                held,
                balance: last.shown().value(),
                known: last.day,
            });
        }
    }
    Ok(out)
}
