//! The fixed lookups the model reaches the archive through. Each reuses a read of the core, and code writes every
//! amount of its lines (knowledge/decision-chat.md, "The lookups").

use std::collections::{BTreeSet, HashMap};

use jiff::civil::Date;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::amounts::{without_sign, written_in};
use super::{Asked, Source};
use crate::bookings::page::Listed;
use crate::evaluations::Side;
use crate::money::Cents;
use crate::search::quick::fold;

mod booked;
mod choosing;
pub(super) mod chosen;
mod held;
mod money;
pub(super) mod names;
mod papers;
mod periods;
mod reckon;
pub(super) mod span;
mod tool;

pub use booked::{BookingHit, BookingsWanted, bookings_found};
pub(super) use choosing::spread;
pub(super) use money::the_other_kind;
pub(super) use span::{Periods, Span};
pub(super) use tool::{Narrow, Param, Tool, When};

const MIN_LETTERS_OF_A_WORD: usize = 2;
const MAX_WORDS_OF_A_QUERY: usize = 3;
/// The words that only join others: a model asks for "Strom oder Heizung" where the category is "Strom und Heizung".
const JOINING: [&str; 3] = ["und", "oder", "sowie"];
/// The first and the last day the archive could hold, for a search in every year.
const EVERY_DAY: (&str, &str) = ("0001-01-01", "9999-12-31");

/// A lookup the model asked for, as its call was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub tool: Option<String>,
    pub year: Option<i32>,
    pub month: Option<i8>,
    /// A day of the month, for the balance at its end.
    pub day: Option<i8>,
    pub query: Option<String>,
    /// A quarter from 1 to 4.
    pub quarter: Option<u8>,
    /// The first and the last month of a period, `YYYY-MM`, or `MM` and `YYYY` as the model named them.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Every year of the archive.
    pub all: bool,
    /// The second period of a comparison.
    pub other_year: Option<i32>,
    pub other_month: Option<i8>,
    pub other_quarter: Option<u8>,
    /// The second period as `Step::pin` writes it, `YYYY-MM`. The model never names it.
    pub other_from: Option<String>,
    pub other_to: Option<String>,
    /// What a lookup of the largest ranks, or the reckoning asked for.
    pub what: Option<String>,
    /// How many of the largest are wanted.
    pub count: Option<u8>,
    /// The amounts a reckoning is given, as the lookups wrote them.
    pub amounts: Vec<String>,
    /// Bounds of the amount of a booking without its sign, both included.
    pub min_cents: Option<i64>,
    pub max_cents: Option<i64>,
    /// The words of an account and of categories, as the model named them.
    pub account: Option<String>,
    pub category: Option<String>,
    /// Only money in or only money out, as "Auswertungen" counts the sides.
    pub direction: Option<Side>,
}

/// A month the model named that the calendar holds.
fn month_of_a_year(month: Option<i8>) -> Option<i8> {
    month.filter(|month| (1..=12).contains(month))
}

/// The rows a step keeps of what it found, as many as the largest step of the window shows
/// (knowledge/decision-views.md, "The way to an answer").
pub const ROWS_KEPT: usize = 10;

/// The rows a course keeps: every month of three years, so a course is never cut where `ROWS_KEPT` would cut it. Its
/// lines name every month whatever its length.
const MONTHS_KEPT: usize = 36;

/// A thing a lookup found, as the way to an answer shows it under its step: a booking, a month, a document, an
/// account, a category or a party. What a row does not have stays empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundRow {
    /// The day as the owner reads it, "28.10.2026".
    pub day: String,
    /// The party of a booking, the month, the name of a document, an account, a category or a party.
    pub label: String,
    pub category: String,
    pub account: String,
    /// The amount as code writes it, "64,12 €".
    pub amount: String,
    /// The amount against the largest of the rows in percent, for a bar: only the months of a course have one.
    pub share: Option<u8>,
    pub booking: Option<i64>,
    pub document: Option<i64>,
}

/// What one lookup returned: its lines for the model, the amounts as code wrote them, its sources, and what it found
/// for the window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookedUp {
    pub lines: Vec<String>,
    pub amounts: BTreeSet<String>,
    pub sources: Vec<Source>,
    /// The first `ROWS_KEPT` of what it found, in the order its lines name them.
    pub rows: Vec<FoundRow>,
    /// How many it found of the kind of its rows, more than `rows` where the list was cut.
    pub count: usize,
    /// Every booking it found, so "Alle in „Umsätze“" opens exactly these.
    pub bookings: Vec<i64>,
    pub empty: bool,
    /// The archive answers "none": what was asked by no words holds no booking or no paper. A fact, not a search
    /// that found nothing.
    pub none: bool,
    /// Every count its lines wrote, of bookings, months, invoices, payments or moves, the only ones an answer may name.
    pub counts: BTreeSet<u64>,
    /// The amounts its lines wrote without a minus for a figure below nought, said in words: a balance spent beyond
    /// what came in, a side its refunds outweigh, a fall. An answer may write them with a minus.
    pub signed: BTreeSet<String>,
    /// The lookup touched taxes: the answer gets the notice.
    pub taxes: bool,
    /// What it looked up over bookings beyond its own step, each an "Aufstellung" of its own.
    pub over_bookings: Vec<Asked>,
    /// The question back where its words name several things whose answers lie clearly apart.
    pub(super) asking_back: Option<super::calls::AskedBack>,
}

impl LookedUp {
    fn nothing() -> Self {
        Self {
            empty: true,
            ..Self::default()
        }
    }

    /// A lookup whose answer is that the archive holds none of what was asked, said in its one line.
    fn none(line: String) -> Self {
        Self {
            lines: vec![line],
            none: true,
            ..Self::nothing()
        }
    }

    /// The amount as a line writes it, noted as one the answer may name.
    fn noted(&mut self, cents: i64) -> String {
        let text = Cents::new(cents).to_string();
        self.amounts.insert(without_sign(&text));
        text
    }

    /// The amount of a figure below nought as a line writes it, without its minus, noted as one the answer may name
    /// with its minus or without.
    fn noted_below_nought(&mut self, cents: i64) -> String {
        let text = self.noted(cents.abs());
        self.signed.insert(without_sign(&text));
        text
    }

    /// The count as a line writes it, noted as one the answer may name.
    fn counted<N: TryInto<u64> + Copy>(&mut self, count: N) -> N {
        if let Ok(noted) = count.try_into() {
            self.counts.insert(noted);
        }
        count
    }

    fn line(&mut self, line: String) {
        self.lines.push(line);
    }

    /// A count with its noun as a line writes it, "1 Buchung", "3 Buchungen", noted as one the answer may name.
    fn counted_as<N: TryInto<u64> + Copy + std::fmt::Display>(
        &mut self,
        count: N,
        one: &str,
        many: &str,
    ) -> String {
        let noun = if count.try_into().ok() == Some(1) {
            one
        } else {
            many
        };
        format!("{} {noun}", self.counted(count))
    }

    /// Notes how many a list found and how many it shows, counts an answer may name as plainly as it may count the
    /// lines, and ends a list cut to `shown` of `all` with how many more, so the model never takes the part for the
    /// whole.
    fn count_list(&mut self, all: usize, shown: usize) {
        self.counted(all);
        self.counted(shown.min(all));
        if all > shown {
            let more = self.counted(all - shown);
            self.line(format!("… und {more} weitere"));
        }
    }

    /// Keeps for the window the first `ROWS_KEPT` of the rows, `count` being how many were found in all.
    fn keep_rows(&mut self, rows: impl IntoIterator<Item = FoundRow>, count: usize) {
        self.rows = rows.into_iter().take(ROWS_KEPT).collect();
        self.count = count;
    }

    /// Keeps for the window the months of a course as rows, oldest first: the newest `MONTHS_KEPT` of a longer one.
    fn keep_months(&mut self, rows: Vec<FoundRow>) {
        self.count = rows.len();
        let older = rows.len().saturating_sub(MONTHS_KEPT);
        self.rows = rows.into_iter().skip(older).collect();
    }

    /// Keeps for the window the bookings found: the first `ROWS_KEPT` of `listed` as rows, and `all` for
    /// "Alle in „Umsätze“".
    fn keep_bookings(
        &mut self,
        conn: &Connection,
        listed: &[Listed],
        all: Vec<i64>,
    ) -> rusqlite::Result<()> {
        let categories = category_names(conn)?;
        let rows: Vec<FoundRow> = listed
            .iter()
            .take(ROWS_KEPT)
            .map(|booking| booking_row(booking, &categories))
            .collect();
        self.keep_rows(rows, all.len());
        self.bookings = all;
        Ok(())
    }
}

/// The first and the last day of a span as ISO days, of every day the archive could hold where there is none.
pub(super) fn days_of(span: Option<Span>) -> (String, String) {
    span.map_or_else(
        || (EVERY_DAY.0.to_owned(), EVERY_DAY.1.to_owned()),
        Span::days,
    )
}

/// What the archive answers where it holds none of what was asked in `span`, `line` saying so: a fact where the span
/// reaches into the days the archive holds bookings of, else nothing found, since of a time before its first or after
/// its last booking it knows nothing. A span reaching beyond those days is told up to where the archive knows. No span
/// is every year.
fn none_within(conn: &Connection, span: Option<Span>, line: String) -> rusqlite::Result<LookedUp> {
    let Some((first, last)) = crate::evaluations::days_held(conn)? else {
        return Ok(LookedUp {
            lines: vec!["Das Archiv hält noch keine Buchung.".to_owned()],
            ..LookedUp::nothing()
        });
    };
    let held = format!(
        "Das Archiv hält Buchungen vom {} bis {}.",
        crate::days::german_or_stored(&first),
        crate::days::german_or_stored(&last)
    );
    let (asked_first, asked_last) = days_of(span);
    if asked_last < first || last < asked_first {
        return Ok(LookedUp {
            lines: vec![held],
            ..LookedUp::nothing()
        });
    }
    let mut found = LookedUp::none(line);
    let month = |day: &str| day.get(..7).unwrap_or(day).to_owned();
    if month(&asked_first) < month(&first) || month(&last) < month(&asked_last) {
        found.line(held);
    }
    Ok(found)
}

/// A row of a name and an amount, as code writes the amount.
fn amount_row(label: String, cents: i64) -> FoundRow {
    FoundRow {
        label,
        amount: Cents::new(cents).to_string(),
        ..FoundRow::default()
    }
}

/// A booking as a row, with its category named as "Umsätze" names it: its own, else its party's.
fn booking_row(booking: &Listed, categories: &HashMap<i64, String>) -> FoundRow {
    let category = booking.own_category.or(booking.party_category);
    FoundRow {
        day: crate::days::german_or_stored(&booking.day),
        label: booking
            .party
            .clone()
            .or_else(|| booking.other_side.clone())
            .unwrap_or_default(),
        category: category
            .and_then(|id| categories.get(&id).cloned())
            .unwrap_or_default(),
        account: booking.account.clone(),
        amount: Cents::new(booking.cents).to_string(),
        booking: Some(booking.id),
        ..FoundRow::default()
    }
}

fn category_names(conn: &Connection) -> rusqlite::Result<HashMap<i64, String>> {
    conn.prepare("SELECT id, name FROM categories")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

fn ids_of(listed: &[Listed]) -> Vec<i64> {
    listed.iter().map(|booking| booking.id).collect()
}

/// A share in tenths of a percent as a line writes it, "24,4 %": one decimal, so the check of amounts never reads it
/// as an amount.
fn percent(part: i64, whole: i64) -> Option<String> {
    // Rounded half away from nought on both sides, so a fall is as exact as a rise.
    let tenths = (part.abs() * 1000 + whole.abs() / 2).checked_div(whole.abs())?;
    let sign = if tenths > 0 && part.signum() * whole.signum() < 0 {
        "-"
    } else {
        ""
    };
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

/// A folded text with an umlaut written out as its letter: a bank writes "Gebuehren", the owner asks for "Gebühren".
pub(super) fn without_written_umlauts(folded: &str) -> String {
    folded
        .replace("ae", "a")
        .replace("oe", "o")
        .replace("ue", "u")
}

/// The words a query is searched by: folded as the quick search folds, without the signs around them,
/// the first three of two letters or more.
pub fn words(query: Option<&str>) -> Vec<String> {
    query
        .unwrap_or("")
        .split_whitespace()
        .map(|word| fold(word.trim_matches(|c: char| !c.is_alphanumeric())))
        .filter(|word| word.chars().count() >= MIN_LETTERS_OF_A_WORD)
        .filter(|word| !JOINING.contains(&word.as_str()))
        .take(MAX_WORDS_OF_A_QUERY)
        .collect()
}

/// Whether the text holds every word, both folded: "muller" is found in "Müller".
pub fn contains_all(text: &str, words: &[String]) -> bool {
    let text = fold(text);
    let written = without_written_umlauts(&text);
    // Both ways, since "Autoersatzteile" holds an "oe" that is no umlaut.
    words.iter().all(|word| {
        text.contains(word.as_str()) || written.contains(&without_written_umlauts(word))
    })
}

/// Runs one lookup on the read-only connection, knowing no amount before it. A period the step does not name is the
/// running year, and a month without a year is of it, or of the year before where it has not begun yet.
pub fn lookup(conn: &Connection, step: &Step, today: Date) -> rusqlite::Result<LookedUp> {
    lookup_knowing(conn, step, today, &BTreeSet::new())
}

/// `lookup`, where `known` are the amounts the lookups before it in the same question returned, the only ones a
/// reckoning takes. A lookup run directly holds no year: a step of a chat held to one comes pinned.
pub fn lookup_knowing(
    conn: &Connection,
    step: &Step,
    today: Date,
    known: &BTreeSet<String>,
) -> rusqlite::Result<LookedUp> {
    let asked = step.tool.as_deref().unwrap_or("");
    let Some(tool) = Tool::of(asked) else {
        return Ok(LookedUp {
            lines: vec![format!("Die Abfrage {asked} gibt es nicht.")],
            ..LookedUp::nothing()
        });
    };
    let reckoned = match span::periods_of(conn, step, today, None)? {
        Ok(reckoned) => reckoned,
        Err(reason) => {
            return Ok(LookedUp {
                lines: vec![reason],
                ..LookedUp::nothing()
            });
        }
    };
    let span = reckoned
        .span
        .unwrap_or_else(|| Span::year(i32::from(today.year())));
    let year = step.year.unwrap_or_else(|| i32::from(today.year()));
    let month = month_of_a_year(step.month);
    match tool {
        Tool::IncomeAndSpending => money::income_and_spending(conn, span),
        Tool::Category => money::category(conn, step, span),
        Tool::Party => money::party(conn, step, span),
        Tool::Bookings => booked::bookings(conn, step, reckoned.span),
        Tool::Largest => money::largest(conn, step, span),
        Tool::Comparison => periods::comparison(conn, step, span, reckoned.other.unwrap_or(span)),
        Tool::Course => periods::course(conn, step, span),
        Tool::Reckoning => Ok(reckon::reckoning(step, known)),
        Tool::Documents => papers::documents(conn, step, today),
        Tool::Salary => papers::salary(conn, year, month),
        Tool::Taxes => papers::taxes(conn, year),
        Tool::OpenInvoices => papers::open_invoices(conn, today),
        Tool::Recurring => held::recurring(conn, today),
        Tool::Balances => held::balances(conn, step, today),
        Tool::Hints => held::hints(conn, today),
        Tool::Moves => held::moves(conn, span),
    }
}

#[cfg(test)]
pub(super) mod tests;
