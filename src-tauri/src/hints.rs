//! Savings hints: what the archive observed that may save money, by code, each with its numbers
//! and the bookings behind it. A hint says what it saw, never what to buy, sell or invest, and
//! none is about investments, loans or insurance cover. The owner can dismiss a hint, and it stays
//! dismissed until its numbers change (knowledge/decision-hints.md).

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use crate::fixed;
use crate::money::Cents;
use crate::recurring::{self, Recurring, month_name};

/// Categories no hint speaks of: investments, loans and insurance cover are no matter of a hint,
/// cash says nothing of what it bought.
const NEVER: &[&str] = &[
    "Versicherungen",
    "Kredit und Tilgung",
    "Sparen und Anlegen",
    "Bargeld",
];

/// Categories where two running payments at once are worth a look (two streaming services).
const TWICE: &[&str] = &[
    "Abos und Medien",
    "Internet und Telefon",
    "Freizeit und Hobby",
];

const FEES: &str = "Bankgebühren";

/// A category is clearly above the year before: a quarter more and at least 100 €.
const MIN_MORE_ONE_IN: i64 = 4;
const MIN_MORE_CENTS: i64 = 10_000;

/// The first letters of a moment, which are its day.
const LETTERS_OF_A_DAY: usize = 10;

/// A word of a letter that cancels: "Kündigung" as a word of its own, its confirmation, or
/// "gekündigt". A word that only begins so is none, "Kündigungsfrist" stands on every invoice.
static CANCELLED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    fixed::pattern(r"(?i)\b(?:kündigung|kündigungsbestätigung|gekündigt)\b")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A recurring payment whose amount rose.
    Rose,
    /// Two or more running payments of one category.
    Twice,
    /// The fees of banks in a year.
    Fees,
    /// A category clearly above the same months of the year before.
    Above,
    /// A recurring payment that still runs after a letter of its party that cancels.
    StillRuns,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::Rose => "rose",
            Kind::Twice => "twice",
            Kind::Fees => "fees",
            Kind::Above => "above",
            Kind::StillRuns => "still-runs",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub kind: Kind,
    /// Names what the hint is about, so a dismissal finds it again.
    pub key: String,
    /// The numbers it rests on: when they change, a dismissed hint comes back.
    pub numbers: String,
    /// A party or a category.
    pub subject: String,
    /// What was seen, short: "seit April 2026 7,00 € mehr".
    pub line: String,
    /// The figure of the hint, as money out is booked (negative).
    pub cents: i64,
    pub bookings: Vec<i64>,
    pub documents: Vec<i64>,
}

/// Every hint of the archive as of `today` that the owner did not dismiss, by kind.
pub fn found(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Hint>> {
    let until = recurring::known_until(conn, today)?;
    let all = recurring::found(conn, today)?;
    let running: Vec<&Recurring> = all.iter().filter(|payment| !payment.ended).collect();
    let categories = party_categories(conn, &running)?;
    let mut hints = rose(&running, &categories);
    hints.extend(twice(conn, &running, &categories)?);
    hints.extend(fees(conn, until)?);
    hints.extend(above(conn, until)?);
    hints.extend(still_runs(conn, &running)?);
    let mut kept = Vec::new();
    for hint in hints {
        if !dismissed(conn, &hint)? {
            kept.push(hint);
        }
    }
    Ok(kept)
}

/// The bookings of the hints that name two running payments of one kind, which "Wiederkehrend" marks "doppelt?".
pub fn doubled_bookings(hints: &[Hint]) -> BTreeSet<i64> {
    hints
        .iter()
        .filter(|hint| hint.kind == Kind::Twice)
        .flat_map(|hint| hint.bookings.iter().copied())
        .collect()
}

/// The owner dismisses a hint with the numbers it showed.
pub fn dismiss(
    conn: &Connection,
    key: &str,
    numbers: &str,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO hints_dismissed (key, numbers, dismissed_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET numbers = excluded.numbers, dismissed_at = excluded.dismissed_at",
        params![key, numbers, now.to_string()],
    )?;
    Ok(())
}

pub fn undismiss(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM hints_dismissed WHERE key = ?1", params![key])?;
    Ok(())
}

/// Whether the owner dismissed a hint with the numbers it has now.
fn dismissed(conn: &Connection, hint: &Hint) -> rusqlite::Result<bool> {
    let numbers: Option<String> = conn
        .query_row(
            "SELECT numbers FROM hints_dismissed WHERE key = ?1",
            [&hint.key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(numbers.as_deref() == Some(hint.numbers.as_str()))
}

/// The category of each running payment's party, by the name the rules know it by: the one of its
/// last booking, its own where the owner set one, else its party's.
fn party_categories(
    conn: &Connection,
    running: &[&Recurring],
) -> rusqlite::Result<BTreeMap<i64, String>> {
    let mut categories = BTreeMap::new();
    for payment in running {
        // The bookings of a run stand by day, so the last is the last paid, whatever order they were read in.
        let Some(last) = payment.bookings.last() else {
            continue;
        };
        let name: Option<String> = conn
            .query_row(
                "SELECT coalesce(c.rule_key, c.name) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
                 JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
                 WHERE b.id = ?1",
                [last],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(name) = name {
            categories.insert(payment.party, name);
        }
    }
    Ok(categories)
}

fn rose(running: &[&Recurring], categories: &BTreeMap<i64, String>) -> Vec<Hint> {
    running
        .iter()
        .filter(|payment| !payment.incoming)
        .filter(|payment| {
            !categories
                .get(&payment.party)
                .is_some_and(|name| NEVER.contains(&name.as_str()))
        })
        .filter_map(|payment| {
            let change = payment.change?;
            (change.more_cents > 0).then(|| Hint {
                kind: Kind::Rose,
                key: format!("rose:{}:{}", payment.party, payment.since),
                numbers: format!("{}:{}", change.day, change.more_cents),
                subject: payment.name.clone(),
                line: format!(
                    "seit {} {} {} mehr, {} im Jahr",
                    month_name(change.day),
                    change.day.year(),
                    Cents::new(change.more_cents),
                    Cents::new(payment.per_year.abs())
                ),
                cents: -change.more_cents * payment.rhythm.payments_of_a_year(),
                bookings: payment.bookings.clone(),
                documents: Vec::new(),
            })
        })
        .collect()
}

fn twice(
    conn: &Connection,
    running: &[&Recurring],
    categories: &BTreeMap<i64, String>,
) -> rusqlite::Result<Vec<Hint>> {
    let mut by_category: BTreeMap<&str, Vec<&Recurring>> = BTreeMap::new();
    for payment in running.iter().filter(|payment| !payment.incoming) {
        if let Some(name) = categories.get(&payment.party)
            && TWICE.contains(&name.as_str())
        {
            by_category.entry(name.as_str()).or_default().push(payment);
        }
    }
    let mut hints = Vec::new();
    for (category, payments) in by_category {
        if let Some(hint) = twice_in(conn, category, &payments)? {
            hints.push(hint);
        }
    }
    Ok(hints)
}

fn twice_in(
    conn: &Connection,
    category: &str,
    payments: &[&Recurring],
) -> rusqlite::Result<Option<Hint>> {
    let parties: BTreeSet<i64> = payments.iter().map(|payment| payment.party).collect();
    if parties.len() < 2 {
        return Ok(None);
    }
    let per_year: i64 = payments.iter().map(|payment| payment.per_year).sum();
    let names: Vec<&str> = payments
        .iter()
        .map(|payment| payment.name.as_str())
        .collect();
    Ok(Some(Hint {
        kind: Kind::Twice,
        key: format!("twice:{category}"),
        numbers: parties
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(","),
        subject: shown_name(conn, category)?,
        line: format!(
            "{} laufend: {}, zusammen {} im Jahr",
            payments.len(),
            names.join(", "),
            Cents::new(per_year.abs())
        ),
        cents: per_year,
        bookings: payments
            .iter()
            .flat_map(|payment| payment.bookings.iter().copied())
            .collect(),
        documents: Vec::new(),
    }))
}

/// The name the owner sees of a category the rules know by `key`.
fn shown_name(conn: &Connection, key: &str) -> rusqlite::Result<String> {
    // Without its row the key stands for the name.
    Ok(conn
        .query_row(
            "SELECT name FROM categories WHERE coalesce(rule_key, name) = ?1 ORDER BY id LIMIT 1",
            [key],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_else(|| key.to_owned()))
}

/// A booking that counts, with the key the rules know its category by, so a renamed category
/// stays what it was to the hints.
struct Spent {
    booking: i64,
    cents: i64,
    category: Option<String>,
}

fn spending(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<Vec<Spent>> {
    conn.prepare(
        "SELECT b.id, b.amount_cents, coalesce(c.rule_key, c.name) FROM bookings b
         LEFT JOIN parties p ON p.id = b.party_id
         LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
         WHERE b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2
           AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
           AND (c.direction IS NULL OR c.direction = 'out')",
    )?
    .query_map(params![from.to_string(), to.to_string()], |row| {
        Ok(Spent {
            booking: row.get(0)?,
            cents: row.get(1)?,
            category: row.get(2)?,
        })
    })?
    .collect()
}

fn fees(conn: &Connection, until: Date) -> rusqlite::Result<Vec<Hint>> {
    let from = jiff::civil::date(until.year(), 1, 1);
    let paid: Vec<Spent> = spending(conn, from, until)?
        .into_iter()
        .filter(|spent| spent.category.as_deref() == Some(FEES))
        .collect();
    let sum: i64 = paid.iter().map(|spent| spent.cents).sum();
    if sum >= 0 {
        return Ok(Vec::new());
    }
    Ok(vec![Hint {
        kind: Kind::Fees,
        key: format!("fees:{}", until.year()),
        numbers: format!("{sum}:{}", paid.len()),
        subject: shown_name(conn, FEES)?,
        line: format!(
            "{}: {} in {} Buchungen",
            until.year(),
            Cents::new(-sum),
            paid.len()
        ),
        cents: sum,
        bookings: paid.into_iter().map(|spent| spent.booking).collect(),
        documents: Vec::new(),
    }])
}

/// What a category spent, as a positive amount, and the bookings it is summed from.
#[derive(Default)]
struct Summed {
    cents: i64,
    bookings: Vec<i64>,
}

fn sums_by_category(spending: Vec<Spent>) -> BTreeMap<String, Summed> {
    let mut by_category: BTreeMap<String, Summed> = BTreeMap::new();
    for spent in spending {
        if let Some(category) = spent.category
            && !NEVER.contains(&category.as_str())
        {
            let summed = by_category.entry(category).or_default();
            summed.cents -= spent.cents;
            summed.bookings.push(spent.booking);
        }
    }
    by_category
}

fn above(conn: &Connection, until: Date) -> rusqlite::Result<Vec<Hint>> {
    let from = jiff::civil::date(until.year(), 1, 1);
    let (Ok(before_from), Ok(before_until)) = (
        from.checked_sub(jiff::Span::new().years(1)),
        until.checked_sub(jiff::Span::new().years(1)),
    ) else {
        return Ok(Vec::new());
    };
    let this_year = sums_by_category(spending(conn, from, until)?);
    let year_before = sums_by_category(spending(conn, before_from, before_until)?);
    let mut hints = Vec::new();
    for (category, now) in this_year {
        let Some(was) = year_before.get(&category).map(|before| before.cents) else {
            continue;
        };
        let more = now.cents - was;
        if was <= 0 || more < MIN_MORE_CENTS || more * MIN_MORE_ONE_IN < was {
            continue;
        }
        hints.push(Hint {
            kind: Kind::Above,
            key: format!("above:{}:{category}", until.year()),
            numbers: format!("{}:{was}", now.cents),
            subject: shown_name(conn, &category)?,
            line: format!(
                "{} bis {}: {} statt {}",
                until.year(),
                month_name(until),
                Cents::new(now.cents),
                Cents::new(was)
            ),
            cents: -more,
            bookings: now.bookings,
            documents: Vec::new(),
        });
    }
    Ok(hints)
}

fn still_runs(conn: &Connection, running: &[&Recurring]) -> rusqlite::Result<Vec<Hint>> {
    let mut hints = Vec::new();
    for payment in running.iter().filter(|payment| !payment.incoming) {
        let earliest = cancellations(conn, payment.party)?
            .into_iter()
            // A letter before the run began cancelled an earlier contract, not this one.
            .filter(|cancellation| cancellation.day >= payment.since)
            .min_by_key(|cancellation| cancellation.day);
        let Some(Cancellation { document, day }) = earliest else {
            continue;
        };
        // A cancellation ends with the period: one more payment is no hint.
        let after = paid_after(conn, &payment.bookings, payment.rhythm.months(), day)?;
        if after.is_empty() {
            continue;
        }
        hints.push(Hint {
            kind: Kind::StillRuns,
            key: format!("still-runs:{}:{document}", payment.party),
            numbers: after.len().to_string(),
            subject: payment.name.clone(),
            line: format!(
                "nach der Kündigung vom {} noch {}× gezahlt",
                day.strftime("%d.%m.%Y"),
                after.len()
            ),
            // A count too large for its type cannot be, and would count as none.
            cents: payment.cents * i64::try_from(after.len()).unwrap_or(0),
            bookings: after,
            documents: vec![document],
        });
    }
    Ok(hints)
}

/// A letter that cancels, with its day: the date read, the owner's above the readers', else the
/// day it came.
struct Cancellation {
    document: i64,
    day: Date,
}

fn cancellations(conn: &Connection, party: i64) -> rusqlite::Result<Vec<Cancellation>> {
    let letters: Vec<(i64, String)> = conn
        // An invoice or a receipt bills, it does not cancel. A letter that waits in "Prüfen" is not read yet.
        .prepare("SELECT id, imported_at FROM documents WHERE party_id = ?1 AND state = 'filed' AND kind NOT IN ('statement', 'payslip', 'invoice', 'receipt')")?
        .query_map([party], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = Vec::new();
    for (document, imported_at) in letters {
        if !cancels(conn, document)? {
            continue;
        }
        let chosen = crate::checks::chosen_of(conn, document)?;
        let dated: Option<String> = chosen
            .get("invoice_date")
            .or_else(|| chosen.get("date"))
            .map(|seen| seen.value.clone());
        let day = dated.and_then(|day| day.parse::<Date>().ok()).or_else(|| {
            imported_at
                .get(..LETTERS_OF_A_DAY)
                .and_then(|day| day.parse().ok())
        });
        if let Some(day) = day {
            found.push(Cancellation { document, day });
        }
    }
    Ok(found)
}

fn cancels(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let lines: Vec<String> = conn
        .prepare("SELECT text FROM page_lines WHERE document_id = ?1")?
        .query_map([document], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lines.iter().any(|text| CANCELLED.is_match(text)))
}

/// The bookings later than a rhythm after a day.
fn paid_after(
    conn: &Connection,
    bookings: &[i64],
    months: i64,
    day: Date,
) -> rusqlite::Result<Vec<i64>> {
    // A day past the end of the calendar stays the day.
    let limit = day
        .checked_add(jiff::Span::new().months(months))
        .unwrap_or(day);
    let mut later = Vec::new();
    for id in bookings {
        let booked: String =
            conn.query_row("SELECT day FROM bookings WHERE id = ?1", [id], |row| {
                row.get(0)
            })?;
        if booked.parse::<Date>().is_ok_and(|booked| booked > limit) {
            later.push(*id);
        }
    }
    Ok(later)
}

#[cfg(test)]
mod tests;
