//! Konten month by month: for each account a row of months, each in one of five states, with the balance the bank
//! printed at the end of the statement that closes in it; the reckoning of a statement from its own opening and its
//! own bookings; and the moves between the owner's own accounts by pair. It adds no rule of its own: a statement
//! agrees when its opening and its bookings give the closing the bank printed, a move is an active row of
//! `booking_pairs`.

use std::collections::BTreeMap;

use jiff::civil::{Date, date};
use rusqlite::{Connection, OptionalExtension, params};

use crate::accounts::kinds::{self, Expects};

const MONTH: u8 = 1;
const QUARTER: u8 = 3;
const YEAR: u8 = 12;

/// Where a move alone came from when it came into an own account.
const UNKNOWN_SOURCE: &str = "ein Konto ohne Auszüge";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase", rename = "AccountMonthState")]
pub enum MonthState {
    /// A statement covers it and its bookings give the balance the bank printed.
    Agrees,
    /// A statement covers it and its bookings do not give the balance the bank printed.
    Differs,
    /// The account's rhythm expects a statement and none covers it. Never with the rhythm "keine".
    Missing,
    /// The account is kept without statements, its opening typed by the owner.
    #[serde(rename = "without")]
    WithoutStatements,
    /// Before the account began in the archive, or the month that is still running without a statement.
    None,
}

impl MonthState {
    /// What Konten names as lacking: a statement that is missing or one whose bookings differ from the bank.
    pub fn lacks(self) -> bool {
        matches!(self, MonthState::Missing | MonthState::Differs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// Its first day.
    pub month: Date,
    pub state: MonthState,
    /// The balance the bank printed at the end of a statement that closes in this month.
    pub closing: Option<i64>,
    /// The statement that covers it.
    pub statement: Option<i64>,
    /// The document of that statement.
    pub document: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountMonths {
    pub id: i64,
    pub name: String,
    /// How many months lie between two statements of the account: 1, 3 or 12, as the owner set it or as most of its
    /// statements show. None without statements and for an account that expects none.
    pub rhythm: Option<u8>,
    pub months: Vec<Month>,
}

/// A statement with its own reckoning, in cents.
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

/// The moves between two own accounts in a year: from which to which, how many, how much, and how many lack their
/// other half.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub from: String,
    pub to: Option<String>,
    pub count: u32,
    pub cents: i64,
    pub unsure: u32,
    /// Both halves of every move of the pair, so the pair can open exactly its bookings in "Umsätze".
    pub bookings: Vec<i64>,
}

/// The months of every account from `first` on, `count` of them, as of `today`.
pub fn months(
    conn: &Connection,
    today: Date,
    first: Date,
    count: u32,
) -> rusqlite::Result<Vec<AccountMonths>> {
    let accounts: Vec<(i64, String)> = conn
        .prepare("SELECT id, name FROM accounts ORDER BY name, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (id, name) in accounts {
        let covering = Covering::of(conn, id, month_of(today))?;
        let mut shown = Vec::new();
        let mut month = month_of(first);
        for _ in 0..count {
            shown.push(covering.month(month));
            month = next_month(month);
        }
        out.push(AccountMonths {
            id,
            name,
            rhythm: covering.rhythm,
            months: shown,
        });
    }
    Ok(out)
}

/// The statements of an account, oldest first, each with its reckoning. A statement whose stored
/// day is none is left out.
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
        // counts in its place: the twin counts once in the account, the statement stays whole.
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

pub fn pairs(conn: &Connection, year: i16) -> rusqlite::Result<Vec<Pair>> {
    let moves: Vec<Moved> = conn
        .prepare(
            // A move alone that came in stands in its own direction: into its account, from one
            // the archive has no statement of.
            "SELECT CASE WHEN m.in_booking IS NULL AND o.amount_cents > 0 THEN ?3 ELSE ao.name END,
                    CASE WHEN m.in_booking IS NULL AND o.amount_cents > 0 THEN ao.name ELSE ai.name END,
                    abs(o.amount_cents), m.in_booking IS NULL, m.out_booking, m.in_booking
             FROM booking_pairs m
             JOIN bookings o ON o.id = m.out_booking JOIN accounts ao ON ao.id = o.account_id
             LEFT JOIN bookings i ON i.id = m.in_booking LEFT JOIN accounts ai ON ai.id = i.account_id
             WHERE m.undone_at IS NULL AND o.replaced_by IS NULL AND o.day >= ?1 AND o.day <= ?2",
        )?
        .query_map(
            params![date(year, 1, 1).to_string(), date(year, 12, 31).to_string(), UNKNOWN_SOURCE],
            |row| {
                Ok(Moved {
                    from: row.get(0)?,
                    to: row.get(1)?,
                    cents: row.get(2)?,
                    lacks_its_other_half: row.get(3)?,
                    out_booking: row.get(4)?,
                    in_booking: row.get(5)?,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    let mut by_pair: BTreeMap<(String, Option<String>), Pair> = BTreeMap::new();
    for moved in moves {
        let pair = by_pair
            .entry((moved.from.clone(), moved.to.clone()))
            .or_insert(Pair {
                from: moved.from,
                to: moved.to,
                count: 0,
                cents: 0,
                unsure: 0,
                bookings: Vec::new(),
            });
        pair.count += 1;
        pair.cents += moved.cents;
        pair.unsure += u32::from(moved.lacks_its_other_half);
        pair.bookings.push(moved.out_booking);
        pair.bookings.extend(moved.in_booking);
    }
    let mut out: Vec<Pair> = by_pair.into_values().collect();
    out.sort_by_key(|pair| std::cmp::Reverse(pair.cents));
    Ok(out)
}

struct Moved {
    from: String,
    to: Option<String>,
    cents: i64,
    lacks_its_other_half: bool,
    out_booking: i64,
    in_booking: Option<i64>,
}

/// A month a statement covers, with the place of that statement among the account's.
struct Span {
    month: Date,
    statement: usize,
}

/// What is known of one account to tell the state of any of its months.
struct Covering {
    statements: Vec<Reckoning>,
    /// By month.
    spans: Vec<Span>,
    rhythm: Option<u8>,
    /// The month the account began in the archive: the first a statement covers, or the month of
    /// the opening the owner typed for an account kept without statements.
    began: Option<Date>,
    kept_without_statements: bool,
    /// The month of today.
    running: Date,
}

impl Covering {
    fn of(conn: &Connection, account: i64, running: Date) -> rusqlite::Result<Self> {
        let statements = statements(conn, account)?;
        let spans = covered(&statements);
        let expects = kinds::of(conn, account)?.expects;
        let (opening_day, opening_source): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT opening_day, opening_source FROM accounts WHERE id = ?1",
                [account],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .unwrap_or_default();
        let kept_without_statements = statements.is_empty()
            && opening_source.as_deref() == Some(crate::accounts::OPENING_BY_OWNER);
        // An opening whose stored day is none begins nothing.
        let opening_month = opening_day
            .and_then(|day| day.parse::<Date>().ok())
            .map(month_of);
        let began = spans
            .first()
            .map(|span| span.month)
            .or(opening_month.filter(|_| kept_without_statements));
        Ok(Self {
            rhythm: rhythm_of(&statements, &spans, expects),
            statements,
            spans,
            began,
            kept_without_statements,
            running,
        })
    }

    fn month(&self, month: Date) -> Month {
        let span = self.spans.iter().find(|span| span.month == month);
        let statement = span.map(|span| &self.statements[span.statement]);
        let state = match statement {
            Some(statement) if statement.difference == 0 => MonthState::Agrees,
            Some(_) => MonthState::Differs,
            None if self.is_kept_without_a_statement(month) => MonthState::WithoutStatements,
            None if self.is_expected(month) => MonthState::Missing,
            None => MonthState::None,
        };
        // The balance stands at the last month its statement covers, as the bank printed it there.
        let closes_here = span.is_some_and(|span| {
            self.spans
                .iter()
                .rev()
                .find(|other| other.statement == span.statement)
                .map(|last| last.month)
                == Some(month)
        });
        Month {
            month,
            state,
            closing: statement
                .filter(|_| closes_here)
                .map(|statement| statement.bank),
            statement: statement.map(|statement| statement.statement),
            document: statement.map(|statement| statement.document),
        }
    }

    fn is_kept_without_a_statement(&self, month: Date) -> bool {
        self.kept_without_statements
            && self.began.is_some_and(|began| month >= began)
            && month <= self.running
    }

    /// Whether a month no statement covers should have one. Between two statements every
    /// uncovered month is missing. After the last one a month is missing once a whole rhythm has
    /// passed since it, the running month never. A yearly statement leaves the months of its year
    /// open, also between two.
    fn is_expected(&self, month: Date) -> bool {
        let (Some(began), Some(last), Some(rhythm)) = (
            self.began,
            self.spans.last().map(|span| span.month),
            self.rhythm,
        ) else {
            return false;
        };
        if month <= began || month >= self.running {
            return false;
        }
        let covered_before = self
            .spans
            .iter()
            .rev()
            .map(|span| span.month)
            .find(|known| *known < month)
            .unwrap_or(last);
        (rhythm < YEAR && month < last)
            || months_between(covered_before, month) >= i64::from(rhythm)
    }
}

/// How many months lie between two statements of an account: as the owner fixed it, else as most
/// of its statements cover, a month or a quarter.
fn rhythm_of(statements: &[Reckoning], spans: &[Span], expects: Expects) -> Option<u8> {
    if statements.is_empty() || expects == Expects::None {
        return None;
    }
    if let Some(fixed) = expects.months() {
        return Some(fixed);
    }
    let mut lengths: Vec<usize> = (0..statements.len())
        .map(|at| {
            spans
                .iter()
                .filter(|span| span.statement == at)
                .count()
                .max(1)
        })
        .collect();
    lengths.sort_unstable();
    let median = lengths.get(lengths.len() / 2).copied().unwrap_or(1);
    Some(if median >= usize::from(QUARTER) {
        QUARTER
    } else {
        MONTH
    })
}

/// The months a statement covers: each month whose last day lies within its period, so a statement from the 15th
/// covers the month it opens in and a quarter its three months. A month two statements cover is the first one's.
fn covered(statements: &[Reckoning]) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for (at, statement) in statements.iter().enumerate() {
        let mut month = month_of(statement.from);
        while month <= statement.to {
            let end = month.last_of_month();
            // `from` is the day of the old balance, the statement speaks for the days after it: a
            // March statement from 28.02. covers no February, the month before the first is not covered.
            if end > statement.from
                && end <= statement.to
                && !out.iter().any(|known| known.month == month)
            {
                out.push(Span {
                    month,
                    statement: at,
                });
            }
            month = next_month(month);
        }
    }
    out.sort_by_key(|span| span.month);
    out
}

fn month_of(day: Date) -> Date {
    day.first_of_month()
}

fn next_month(month: Date) -> Date {
    // Past the end of the calendar the month stays, which no statement reaches.
    month
        .checked_add(jiff::Span::new().months(1))
        .unwrap_or(month)
}

fn months_between(first: Date, last: Date) -> i64 {
    (i64::from(last.year()) - i64::from(first.year())) * 12 + i64::from(last.month())
        - i64::from(first.month())
}

#[cfg(test)]
mod tests;
