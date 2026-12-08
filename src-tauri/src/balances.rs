//! Balances over time: the balance of each account at the end of every day the
//! archive covers, in one pass over its bookings and the same as `accounts::balance_on`, and the
//! sum of all accounts. Where the bank printed a balance it is the one shown, and a difference to
//! the bookings is kept (knowledge/decision-balances.md).

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::{Span, ToSpan};
use rusqlite::{Connection, params};

use crate::accounts;
use crate::money::Cents;

/// The end of one day of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    pub day: Date,
    /// The opening plus the bookings up to this day.
    pub counted: Cents,
    /// What the bank printed at the end of a statement closing on this day.
    pub bank: Option<Cents>,
}

impl Day {
    /// The bank's balance where it printed one, else the one counted.
    pub fn shown(&self) -> Cents {
        self.bank.unwrap_or(self.counted)
    }

    /// The bank's balance minus the one counted, `None` when they agree or the bank printed none.
    pub fn difference(&self) -> Option<Cents> {
        let bank = self.bank?;
        (bank != self.counted).then(|| Cents::new(bank.value() - self.counted.value()))
    }
}

/// The sum of all accounts at the end of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayTotal {
    pub day: Date,
    pub sum: Cents,
}

/// The sum of all accounts at the end of each day, oldest first.
pub type Total = Vec<DayTotal>;

/// Every account with an opening and its days, and the sum of all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balances {
    pub accounts: Vec<Account>,
    pub total: Total,
}

/// The sum of all accounts at the end of a day: the last one known up to it. `None` before the first opening.
pub fn total_on(total: &[DayTotal], day: Date) -> Option<Cents> {
    let at = total.partition_point(|known| known.day <= day);
    at.checked_sub(1).map(|at| total[at].sum)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub days: Vec<Day>,
}

/// Every account with an opening and its days, and the sum of all for every day from the first
/// opening to the last day any account knows. An account counts in the sum from its opening, with
/// its last balance after its last day.
pub fn all(conn: &Connection) -> rusqlite::Result<Balances> {
    let named: Vec<(i64, String)> = conn
        .prepare("SELECT id, name FROM accounts ORDER BY name, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut opened = Vec::new();
    for (id, name) in named {
        let days = of_account(conn, id)?;
        if !days.is_empty() {
            opened.push(Account { id, name, days });
        }
    }
    let first = opened
        .iter()
        .filter_map(|account| account.days.first())
        .map(|known| known.day)
        .min();
    let last = opened
        .iter()
        .filter_map(|account| account.days.last())
        .map(|known| known.day)
        .max();
    let mut total = Vec::new();
    if let (Some(first), Some(last)) = (first, last) {
        for day in days_through(first, last) {
            let sum: i64 = opened
                .iter()
                .filter_map(|account| on(&account.days, day))
                .map(|known| known.shown().value())
                .sum();
            total.push(DayTotal {
                day,
                sum: Cents::new(sum),
            });
        }
    }
    Ok(Balances {
        accounts: opened,
        total,
    })
}

/// Every day of an account from its opening to the last day it knows (its last booking or the end
/// of its last statement). Empty without an opening.
pub fn of_account(conn: &Connection, account: i64) -> rusqlite::Result<Vec<Day>> {
    let Some(opening) = accounts::opening(conn, account)? else {
        return Ok(Vec::new());
    };
    let bookings = counted_bookings(conn, account, opening.day)?;
    let bank = printed_balances(conn, account)?;
    // What the owner says a depot is worth at the end of a day takes the place of what was counted up to
    // it, and the bookings after it count on, as in `accounts::balance_on`.
    let values: BTreeMap<Date, Cents> = crate::depot::values(conn, account)?
        .into_iter()
        .filter(|valued| valued.day >= opening.day)
        .map(|valued| (valued.day, valued.worth))
        .collect();
    let last = bookings
        .last()
        .map(|booking| booking.day)
        .into_iter()
        .chain(bank.keys().next_back().copied())
        .chain(values.keys().next_back().copied())
        .fold(opening.day, Date::max);
    let mut days = Vec::new();
    let mut running = opening.balance.value();
    let mut at = 0;
    for day in days_through(opening.day, last) {
        while let Some(booking) = bookings.get(at)
            && booking.day <= day
        {
            running += booking.cents;
            at += 1;
        }
        if let Some(value) = values.get(&day) {
            running = value.value();
        }
        days.push(Day {
            day,
            counted: Cents::new(running),
            bank: bank.get(&day).copied(),
        });
    }
    Ok(days)
}

/// The balance of an account at the end of a day, from its series: the last known one after its
/// last day, `None` before its opening.
pub fn on(days: &[Day], day: Date) -> Option<Day> {
    let at = days.partition_point(|known| known.day <= day);
    at.checked_sub(1).map(|at| days[at])
}

/// The last day of each month a series covers, and the last day it knows.
pub fn month_ends(first: Date, last: Date) -> Vec<Date> {
    let mut ends = Vec::new();
    let mut month = first.first_of_month();
    while month <= last {
        let end = month.last_of_month().min(last);
        ends.push(end);
        let Ok(following) = month.checked_add(Span::new().months(1)) else {
            break;
        };
        month = following;
    }
    ends
}

struct Counted {
    day: Date,
    cents: i64,
}

/// The bookings `accounts::counted_on` counts, by day. One whose stored day is none is left out.
fn counted_bookings(
    conn: &Connection,
    account: i64,
    opening_day: Date,
) -> rusqlite::Result<Vec<Counted>> {
    conn.prepare(&format!(
        "SELECT day, amount_cents FROM bookings WHERE account_id = ?1 AND replaced_by IS NULL AND {}
             ORDER BY day, id",
        accounts::AFTER_OPENING
    ))?
    .query_map(params![account, opening_day.to_string()], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?
    .filter_map(|row| match row {
        Ok((day, cents)) => day.parse().ok().map(|day| Ok(Counted { day, cents })),
        Err(error) => Some(Err(error)),
    })
    .collect()
}

/// What the bank printed at the end of each statement, by its closing day. Of two statements that
/// close on one day the one read later is taken. A stored day that is none is left out.
fn printed_balances(conn: &Connection, account: i64) -> rusqlite::Result<BTreeMap<Date, Cents>> {
    let closings = conn
        .prepare("SELECT closing_day, closing_cents FROM statements WHERE account_id = ?1 ORDER BY closing_day, id")?
        .query_map([account], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut bank = BTreeMap::new();
    for (day, cents) in closings {
        if let Ok(day) = day.parse::<Date>() {
            bank.insert(day, Cents::new(cents));
        }
    }
    Ok(bank)
}

/// Every day from the first to the last, and the first alone when the last lies before it.
fn days_through(first: Date, last: Date) -> impl Iterator<Item = Date> {
    std::iter::successors(Some(first), move |day| {
        (*day < last)
            .then(|| day.checked_add(1.day()).ok())
            .flatten()
    })
}

#[cfg(test)]
mod tests;
