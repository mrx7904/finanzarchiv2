//! The fixed lookups the model reaches the archive through. Each reuses a read of the core, and code writes every
//! amount of its lines (knowledge/decision-chat.md, "The lookups").

use std::collections::BTreeSet;

use jiff::civil::Date;
use rusqlite::Connection;

use super::amounts::{without_sign, written_in};
use super::{Asked, Source};
use crate::money::Cents;
use crate::search::quick::fold;

mod held;
mod money;
pub(super) mod names;
mod papers;
mod periods;
mod reckon;
mod tool;

pub(super) use tool::{Param, Tool};

const MIN_LETTERS_OF_A_WORD: usize = 2;
const MAX_WORDS_OF_A_QUERY: usize = 3;

/// A lookup the model asked for, as its call was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub tool: Option<String>,
    pub year: Option<i32>,
    pub month: Option<i8>,
    pub query: Option<String>,
    /// The second period of a comparison.
    pub other_year: Option<i32>,
    pub other_month: Option<i8>,
    /// What a lookup of the largest ranks, or the reckoning asked for.
    pub what: Option<String>,
    /// How many of the largest are wanted.
    pub count: Option<u8>,
    /// The amounts a reckoning is given, as the lookups wrote them.
    pub amounts: Vec<String>,
}

/// A month the model named that the calendar holds.
fn month_of_a_year(month: Option<i8>) -> Option<i8> {
    month.filter(|month| (1..=12).contains(month))
}

/// What one lookup returned: its lines for the model, the amounts as code wrote them, its sources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookedUp {
    pub lines: Vec<String>,
    pub amounts: BTreeSet<String>,
    pub sources: Vec<Source>,
    pub empty: bool,
    /// The lookup touched taxes: the answer gets the notice.
    pub taxes: bool,
    /// What it looked up over bookings beyond its own step, each an "Aufstellung" of its own.
    pub over_bookings: Vec<Asked>,
}

impl LookedUp {
    fn nothing() -> Self {
        Self {
            empty: true,
            ..Self::default()
        }
    }

    /// The amount as a line writes it, noted as one the answer may name.
    fn noted(&mut self, cents: i64) -> String {
        let text = Cents::new(cents).to_string();
        self.amounts.insert(without_sign(&text));
        text
    }

    fn line(&mut self, line: String) {
        self.lines.push(line);
    }

    /// The last line of a list cut to `shown` of `all`, so the model never takes the part for the whole.
    fn cut(&mut self, all: usize, shown: usize) {
        if all > shown {
            self.line(format!("… und {} weitere", all - shown));
        }
    }
}

/// A share in tenths of a percent as a line writes it, "24,4 %": one decimal, so the check of amounts never reads it
/// as an amount.
fn percent(part: i64, whole: i64) -> Option<String> {
    let tenths = (part * 1000 + whole / 2).checked_div(whole)?;
    let sign = if tenths < 0 { "-" } else { "" };
    let tenths = tenths.abs();
    Some(format!("{sign}{},{} %", tenths / 10, tenths % 10))
}

/// "Mai 2026" of a month of a year.
fn month_name(year: i32, month: i8) -> String {
    let at = usize::from(month.unsigned_abs()).saturating_sub(1);
    format!(
        "{} {year}",
        crate::recurring::MONTHS.get(at).copied().unwrap_or("")
    )
}

pub struct BookingHit {
    pub id: i64,
    pub day: String,
    pub cents: i64,
    pub party: String,
    /// A half of a move between own accounts.
    pub moved: bool,
}

/// The words a query is searched by: folded as the quick search folds a typed text, without the signs around them,
/// the first three of two letters or more.
pub fn words(query: Option<&str>) -> Vec<String> {
    query
        .unwrap_or("")
        .split_whitespace()
        .map(|word| fold(word.trim_matches(|c: char| !c.is_alphanumeric())))
        .filter(|word| word.chars().count() >= MIN_LETTERS_OF_A_WORD)
        .take(MAX_WORDS_OF_A_QUERY)
        .collect()
}

/// Whether the text holds every word, both folded: "muller" is found in "Müller".
pub fn contains_all(text: &str, words: &[String]) -> bool {
    let text = fold(text);
    words.iter().all(|word| text.contains(word.as_str()))
}

/// The bookings a search "buchungen" finds: every word of the query in party or purpose, in a year,
/// a month of it, or every year. One function for the answer and its "Aufstellung".
pub fn booking_hits(
    conn: &Connection,
    query: Option<&str>,
    year: Option<i32>,
    month: Option<i8>,
) -> rusqlite::Result<Vec<BookingHit>> {
    let wanted = words(query);
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    // A month without a year is of the running year, as the lookups of the chat take it.
    let year = year.or_else(|| month.map(|_| i32::from(crate::days::local_today().year())));
    let days = match (year, month_of_a_year(month)) {
        (Some(year), Some(month)) => format!("{year:04}-{month:02}"),
        (Some(year), None) => format!("{year:04}"),
        (None, _) => String::new(),
    };
    let mut statement = conn.prepare(
        "SELECT b.id, b.day, b.amount_cents, coalesce(p.name, b.other_side, ''), b.purpose,
                EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
             FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
             WHERE b.replaced_by IS NULL AND b.day LIKE ?1 || '%' ORDER BY b.day DESC, b.id DESC",
    )?;
    let mut rows = statement.query([days])?;
    let mut hits = Vec::new();
    while let Some(row) = rows.next()? {
        let hit = BookingHit {
            id: row.get(0)?,
            day: row.get(1)?,
            cents: row.get(2)?,
            party: row.get(3)?,
            moved: row.get(5)?,
        };
        let purpose: String = row.get(4)?;
        if contains_all(&format!("{} {purpose}", hit.party), &wanted) {
            hits.push(hit);
        }
    }
    Ok(hits)
}

/// Runs one lookup on the read-only connection, knowing no amount before it. A year the step does not name is the
/// running one.
pub fn lookup(conn: &Connection, step: &Step, today: Date) -> rusqlite::Result<LookedUp> {
    lookup_knowing(conn, step, today, &BTreeSet::new())
}

/// `lookup`, where `known` are the amounts the lookups before it in the same question returned, the only ones a
/// reckoning takes.
pub fn lookup_knowing(
    conn: &Connection,
    step: &Step,
    today: Date,
    known: &BTreeSet<String>,
) -> rusqlite::Result<LookedUp> {
    let year = step.year.unwrap_or_else(|| i32::from(today.year()));
    let asked = step.tool.as_deref().unwrap_or("");
    let Some(tool) = Tool::of(asked) else {
        return Ok(LookedUp {
            lines: vec![format!("Die Abfrage {asked} gibt es nicht.")],
            ..LookedUp::nothing()
        });
    };
    let month = month_of_a_year(step.month);
    match tool {
        Tool::IncomeAndSpending => money::income_and_spending(conn, year, month),
        Tool::Category => money::category(conn, step, year),
        Tool::Party => money::party(conn, step, year),
        Tool::Bookings => money::bookings(conn, step),
        Tool::Largest => money::largest(conn, step, year),
        Tool::Comparison => periods::comparison(conn, step, year),
        Tool::Course => periods::course(conn, step, year),
        Tool::Reckoning => Ok(reckon::reckoning(step, known)),
        Tool::Documents => papers::documents(conn, step, today),
        Tool::Salary => papers::salary(conn, year, month),
        Tool::Taxes => papers::taxes(conn, year),
        Tool::OpenInvoices => papers::open_invoices(conn, today),
        Tool::Recurring => held::recurring(conn, today),
        Tool::Balances => held::balances(conn, today),
        Tool::Hints => held::hints(conn, today),
        Tool::Moves => held::moves(conn, year, month),
    }
}

#[cfg(test)]
mod tests;
