//! Konten month by month (#91): for each account a row of months, each in one of five states, with the balance the bank
//! printed at the end of the statement that closes in it; the reckoning of a statement from its own opening and its
//! own bookings; and the moves between the owner's own accounts by pair. It adds no rule to #22 and #23: a statement
//! agrees when its opening and its bookings give the closing the bank printed, a move is an active row of
//! `booking_pairs`.

use std::collections::BTreeMap;

use jiff::civil::{Date, date};
use rusqlite::{Connection, OptionalExtension, params};

/// The state of a month of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonthState {
    /// A statement covers it and its bookings give the balance the bank printed.
    Agrees,
    /// A statement covers it and its bookings do not give the balance the bank printed.
    Differs,
    /// The account's rhythm expects a statement and none covers it; never with the rhythm "keine" (#159).
    Missing,
    /// The account is kept without statements, its opening typed by the owner (#68).
    WithoutStatements,
    /// Before the account began in the archive, or the month that is still running without a statement.
    None,
}

/// A month of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// The first day of the month.
    pub month: Date,
    pub state: MonthState,
    /// The balance the bank printed at the end of a statement that closes in this month.
    pub closing: Option<i64>,
    /// The statement that covers it, its document.
    pub statement: Option<i64>,
    pub document: Option<i64>,
}

/// An account with its months.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountMonths {
    pub id: i64,
    pub name: String,
    /// How many months lie between two statements of the account: 1, 3 or 12, as the owner set it or as most of its
    /// statements show (#159). None without statements and for an account that expects none.
    pub rhythm: Option<u8>,
    pub months: Vec<Month>,
}

/// A statement as the view reads it, with its own reckoning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reckoning {
    pub statement: i64,
    pub document: i64,
    pub from: Date,
    pub to: Date,
    pub count: u32,
    pub opening: i64,
    pub came: i64,
    pub went: i64,
    /// The opening and the bookings.
    pub computed: i64,
    /// What the bank printed at its end.
    pub bank: i64,
    pub difference: i64,
}

fn month_of(day: Date) -> Date {
    day.first_of_month()
}

fn next_month(month: Date) -> Date {
    month
        .checked_add(jiff::Span::new().months(1))
        .unwrap_or(month)
}

fn months_between(first: Date, last: Date) -> i64 {
    (i64::from(last.year()) - i64::from(first.year())) * 12 + i64::from(last.month())
        - i64::from(first.month())
}

/// The statements of an account, oldest first, each with its reckoning.
pub fn statements(conn: &Connection, account: i64) -> rusqlite::Result<Vec<Reckoning>> {
    let rows: Vec<(i64, i64, String, String, i64, i64)> = conn
        .prepare("SELECT id, document_id, opening_day, closing_day, opening_cents, closing_cents FROM statements WHERE account_id = ?1 ORDER BY closing_day, id")?
        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (id, document, from, to, opening, bank) in rows {
        let (Ok(from), Ok(to)) = (from.parse::<Date>(), to.parse::<Date>()) else {
            continue;
        };
        // A statement reckons with every booking printed on it, also one another export or a CSV
        // counts in its place (#115): the twin counts once in the account, the statement stays whole.
        let (count, came, went): (u32, i64, i64) = conn.query_row(
            "SELECT count(*), coalesce(sum(CASE WHEN amount_cents > 0 THEN amount_cents END), 0), coalesce(sum(CASE WHEN amount_cents < 0 THEN amount_cents END), 0)
             FROM bookings WHERE statement_id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let computed = opening + came + went;
        out.push(Reckoning {
            statement: id,
            document,
            from,
            to,
            count,
            opening,
            came,
            went,
            computed,
            bank,
            difference: bank - computed,
        });
    }
    Ok(out)
}

/// The months a statement covers: each month whose last day lies within its period, so a statement from the 15th
/// covers the month it opens in and a quarter its three months. Each covered month with the index of its statement.
fn covered(statements: &[Reckoning]) -> Vec<(Date, usize)> {
    let mut out = Vec::new();
    for (at, statement) in statements.iter().enumerate() {
        let mut month = month_of(statement.from);
        while month <= statement.to {
            let end = month.last_of_month();
            // `from` is the day of the old balance, the statement speaks for the days after it (#132): a
            // March statement from 28.02. covers no February, the month before the first is not covered.
            if end > statement.from
                && end <= statement.to
                && !out.iter().any(|(known, _)| *known == month)
            {
                out.push((month, at));
            }
            month = next_month(month);
        }
    }
    out.sort_by_key(|(month, _)| *month);
    out
}

/// The months of every account from `first` on, `count` of them, as of `today`.
pub fn months(
    conn: &Connection,
    today: Date,
    first: Date,
    count: u32,
) -> rusqlite::Result<Vec<AccountMonths>> {
    let accounts: Vec<(i64, String, Option<String>)> = conn
        .prepare("SELECT id, name, opening_source FROM accounts ORDER BY name, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let running = month_of(today);
    let first = month_of(first);
    let mut out = Vec::new();
    for (id, name, source) in accounts {
        let list = statements(conn, id)?;
        let spans = covered(&list);
        let (_, expects) = crate::accounts::kinds::of(conn, id)?;
        let rhythm = if list.is_empty() || expects == crate::accounts::kinds::Expects::None {
            None
        } else if let Some(fixed) = expects.months() {
            Some(i32::from(fixed))
        } else {
            // How many months a statement covers, as most of the account's statements do.
            let mut lengths: Vec<usize> = (0..list.len())
                .map(|at| spans.iter().filter(|(_, own)| *own == at).count().max(1))
                .collect();
            lengths.sort_unstable();
            Some(
                if lengths.get(lengths.len() / 2).copied().unwrap_or(1) >= 3 {
                    3
                } else {
                    1
                },
            )
        };
        let opening_month: Option<Date> = conn
            .query_row(
                "SELECT opening_day FROM accounts WHERE id = ?1",
                [id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten()
            .and_then(|day| day.parse::<Date>().ok())
            .map(month_of);
        let without = list.is_empty() && source.as_deref() == Some("owner");
        let began =
            spans
                .first()
                .map(|(month, _)| *month)
                .or(if without { opening_month } else { None });
        let last_covered = spans.last().map(|(month, _)| *month);
        let mut months = Vec::new();
        let mut month = first;
        for _ in 0..count {
            let span = spans.iter().find(|(known, _)| *known == month);
            let (state, statement) = match span {
                Some((_, at)) => {
                    let statement = &list[*at];
                    (
                        if statement.difference == 0 {
                            MonthState::Agrees
                        } else {
                            MonthState::Differs
                        },
                        Some(statement),
                    )
                }
                None if without
                    && began.is_some_and(|began| month >= began)
                    && month <= running =>
                {
                    (MonthState::WithoutStatements, None)
                }
                None => {
                    let expected = match (began, last_covered, rhythm) {
                        (Some(began), Some(last), Some(rhythm))
                            if month > began && month < running =>
                        {
                            // Between two statements every uncovered month is missing; after the last one a month is
                            // missing once a whole rhythm has passed since it, the running month never. A yearly
                            // statement leaves the months of its year open, also between two (#159).
                            let since = spans
                                .iter()
                                .rev()
                                .map(|(known, _)| *known)
                                .find(|known| *known < month)
                                .unwrap_or(last);
                            (rhythm < 12 && month < last)
                                || months_between(since, month) >= i64::from(rhythm)
                        }
                        _ => false,
                    };
                    (
                        if expected {
                            MonthState::Missing
                        } else {
                            MonthState::None
                        },
                        None,
                    )
                }
            };
            months.push(Month {
                month,
                state,
                // The balance stands at the last month its statement covers, as the bank printed it there.
                closing: statement
                    .filter(|statement| {
                        spans
                            .iter()
                            .rev()
                            .find(|(_, at)| {
                                list.get(*at).map(|own| own.statement) == Some(statement.statement)
                            })
                            .map(|(last, _)| *last)
                            == Some(month)
                    })
                    .map(|statement| statement.bank),
                statement: statement.map(|statement| statement.statement),
                document: statement.map(|statement| statement.document),
            });
            month = next_month(month);
        }
        out.push(AccountMonths {
            id,
            name,
            rhythm: rhythm.map(|months| u8::try_from(months).unwrap_or(1)),
            months,
        });
    }
    Ok(out)
}

/// The moves between two own accounts in a year: from which to which, how many, how much, and how many lack their
/// other half.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub from: String,
    pub to: Option<String>,
    pub count: u32,
    pub cents: i64,
    pub unsure: u32,
    /// Both halves of every move of the pair, so the pair can open exactly its bookings in "Umsätze" (#91).
    pub bookings: Vec<i64>,
}

/// A move as `pairs` reads it: from, to, the amount, whether its other half is missing, its two bookings.
type MoveRow = (String, Option<String>, i64, bool, i64, Option<i64>);

/// Where a move alone came from when it came into an own account (#132).
const UNKNOWN_SOURCE: &str = "ein Konto ohne Auszüge";

pub fn pairs(conn: &Connection, year: i16) -> rusqlite::Result<Vec<Pair>> {
    let rows: Vec<MoveRow> = conn
        .prepare(
            // A move alone that came in stands in its own direction (#132): into its account, from one
            // the archive has no statement of. Before, it was a move out with a negative amount.
            "SELECT CASE WHEN m.in_booking IS NULL AND o.amount_cents > 0 THEN ?3 ELSE ao.name END,
                    CASE WHEN m.in_booking IS NULL AND o.amount_cents > 0 THEN ao.name ELSE ai.name END,
                    abs(o.amount_cents), m.in_booking IS NULL, m.out_booking, m.in_booking
             FROM booking_pairs m
             JOIN bookings o ON o.id = m.out_booking JOIN accounts ao ON ao.id = o.account_id
             LEFT JOIN bookings i ON i.id = m.in_booking LEFT JOIN accounts ai ON ai.id = i.account_id
             WHERE m.undone_at IS NULL AND o.replaced_by IS NULL AND o.day >= ?1 AND o.day <= ?2",
        )?
        .query_map(params![date(year, 1, 1).to_string(), date(year, 12, 31).to_string(), UNKNOWN_SOURCE], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut by_pair: BTreeMap<(String, Option<String>), Pair> = BTreeMap::new();
    for (from, to, cents, unsure, out_booking, in_booking) in rows {
        let pair = by_pair.entry((from.clone(), to.clone())).or_insert(Pair {
            from,
            to,
            count: 0,
            cents: 0,
            unsure: 0,
            bookings: Vec::new(),
        });
        pair.count += 1;
        pair.cents += cents;
        pair.unsure += u32::from(unsure);
        pair.bookings.push(out_booking);
        pair.bookings.extend(in_booking);
    }
    let mut out: Vec<Pair> = by_pair.into_values().collect();
    out.sort_by_key(|pair| std::cmp::Reverse(pair.cents));
    Ok(out)
}

#[cfg(test)]
mod tests;
