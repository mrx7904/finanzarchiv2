//! A document's date is plausible or asked (#169). The date of an invoice or a receipt can be its
//! own only when it lies around the day the document arrived: the day its mail came, else the day
//! it was taken in. A date outside is never filed by itself, a date the text layer split is mended
//! only when one reading is left, and a document without a date is asked for it
//! (knowledge/decision-reading.md, "Plausible dates").

use std::sync::LazyLock;

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};

use crate::checks;
use crate::kinds::Kind;
use crate::readers::Line;
use crate::readers::model::Form;
use crate::readers::parse::{first_date, has_label};
use crate::review::{AnswerError, Refused};

/// How far before the day it arrived the date of a document may lie, in years.
pub const YEARS_BEFORE: i64 = 3;
/// How far after the day it arrived the date of a document may lie, in days.
pub const DAYS_AFTER: i64 = 3;

/// The most dates a question offers.
const OFFERED: usize = 6;

/// Whether a date can be the date of a document that arrived on the day.
pub fn plausible(date: Date, arrived: Date) -> bool {
    match (
        arrived.checked_sub(YEARS_BEFORE.years()),
        arrived.checked_add(DAYS_AFTER.days()),
    ) {
        (Ok(earliest), Ok(latest)) => earliest <= date && date <= latest,
        _ => false,
    }
}

/// The owner's day of a stored moment (#140), not the day of UTC.
fn local_day(moment: &str) -> Option<Date> {
    moment
        .parse::<Timestamp>()
        .ok()
        .map(|at| at.to_zoned_datetime(jiff::tz::TimeZone::system()).date())
}

/// The day the mail of a document came, for a document a mailbox took: the mail whose hash names
/// the folder its file waited in (`Mail-Eingang/<hash>/`).
pub fn mail_day(conn: &Connection, document: i64) -> rusqlite::Result<Option<Date>> {
    let paths: Vec<String> = conn
        .prepare(
            "SELECT path FROM intake_jobs WHERE document_id = ?1 AND source = 'mail' ORDER BY id",
        )?
        .query_map([document], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for path in paths {
        let mut parts = path.rsplit(['/', '\\']);
        let Some(folder) = parts.nth(1).filter(|folder| folder.len() == 16) else {
            continue;
        };
        let received: Option<Option<String>> = conn
            .query_row(
                "SELECT received_at FROM mail_messages WHERE substr(message_hash, 1, 16) = ?1",
                [folder],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(day) = received.flatten().and_then(|at| local_day(&at)) {
            return Ok(Some(day));
        }
    }
    Ok(None)
}

/// The day a document arrived: the day its mail came, else the day it was taken in.
pub fn arrived(conn: &Connection, document: i64) -> rusqlite::Result<Option<Date>> {
    if let Some(day) = mail_day(conn, document)? {
        return Ok(Some(day));
    }
    let imported: Option<String> = conn
        .query_row(
            "SELECT imported_at FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    Ok(imported.and_then(|at| local_day(&at)))
}

/// The field that carries the date of a document that is asked for it: invoices and receipts,
/// contracts and delivery notes.
pub fn field_of(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Invoice | Kind::Receipt => Some("invoice_date"),
        Kind::Contract | Kind::Delivery => Some("date"),
        _ => None,
    }
}

/// A date with a figure too many, as a text layer splits it: "17.7.06.2026".
static SPLIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{1,2})\.(\d{1,2})\.(\d{1,2})\.(\d{4})")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The days a split date can be: one of its first three parts is a stray figure and is left out,
/// the two others are day and month. Only the days that are plausible for the arrival.
fn split_readings(found: &regex::Captures<'_>, arrived: Date) -> Vec<Date> {
    let part = |at: usize| found.get(at).map_or("", |part| part.as_str());
    let Ok(year) = part(4).parse::<i16>() else {
        return Vec::new();
    };
    let mut days = Vec::new();
    for (stray, day, month) in [(2, 1, 3), (1, 2, 3), (3, 1, 2)] {
        if part(stray).len() != 1 {
            continue;
        }
        let (Ok(day), Ok(month)) = (part(day).parse::<i8>(), part(month).parse::<i8>()) else {
            continue;
        };
        if let Ok(date) = Date::new(year, month, day)
            && plausible(date, arrived)
            && !days.contains(&date)
        {
            days.push(date);
        }
    }
    days
}

/// Whether a match stands alone: no figure or point goes on before it, no figure after it.
fn alone(text: &str, found: &regex::Match<'_>) -> bool {
    !text[..found.start()]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_digit() || c == '.')
        && !text[found.end()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
}

/// Whether a line holds a date with a figure too many.
pub fn has_split(text: &str) -> bool {
    SPLIT.is_match(text)
}

/// A line with its split date mended: "17.7.06.2026" reads "17.06.2026" when that is the only
/// reading plausible for the day the document arrived. With none or more than one the line stays.
pub fn mend_split(text: &str, arrived: Date) -> String {
    SPLIT
        .replace_all(text, |found: &regex::Captures<'_>| {
            let stands_alone = found.get(0).is_some_and(|whole| alone(text, &whole));
            match split_readings(found, arrived).as_slice() {
                [only] if stands_alone => only.strftime("%d.%m.%Y").to_string(),
                _ => found[0].to_owned(),
            }
        })
        .into_owned()
}

/// A date a question offers: where it comes from, and its line when it stands in the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// "Text" or "Mail", as the window names it.
    pub source: &'static str,
    pub day: Date,
    pub line: Option<Line>,
}

impl Candidate {
    pub fn printed(&self) -> String {
        self.day.strftime("%d.%m.%Y").to_string()
    }
}

/// Whether a line names a date of the document: a date word, and neither a birth nor a due date.
fn names_a_date(text: &str) -> bool {
    let lower = text.to_lowercase();
    let named = lower.contains("datum")
        || ["date", "vom", "ausgestellt", "erstellt am"]
            .iter()
            .any(|word| has_label(&lower, word));
    let other = ["geb.", "geboren", "geburt", "fällig", "zahlbar"]
        .iter()
        .any(|word| lower.contains(word))
        || has_label(&lower, "due");
    named && !other
}

/// Every date of a line, left to right.
fn dates_in(text: &str) -> Vec<Date> {
    let mut rest = text;
    let mut found = Vec::new();
    while let Some((printed, date)) = first_date(rest) {
        found.push(date);
        let Some(at) = rest.find(&printed) else {
            break;
        };
        rest = &rest[at + printed.len()..];
        if found.len() >= OFFERED {
            break;
        }
    }
    found
}

/// The dates a question about the date of a document offers, the likeliest first: the plausible
/// dates that stand near a date word in its text, then the day its mail came, then the dates near
/// a date word that are not plausible, so the owner can still say that one of them is right.
pub fn candidates(conn: &Connection, document: i64) -> rusqlite::Result<Vec<Candidate>> {
    let arrived = arrived(conn, document)?;
    let lines = crate::readers::lines_of(conn, document)?;
    let mut near: Vec<Candidate> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        // A label alone on its line names the date of the line below it.
        let below_a_word = at > 0
            && lines[at - 1].page == line.page
            && names_a_date(&lines[at - 1].text)
            && first_date(&lines[at - 1].text).is_none();
        if !names_a_date(&line.text) && !below_a_word {
            continue;
        }
        let mut days: Vec<Date> = Vec::new();
        if let Some(arrived) = arrived {
            for found in SPLIT.captures_iter(&line.text) {
                days.extend(split_readings(&found, arrived));
            }
        }
        days.extend(dates_in(&line.text));
        for day in days {
            if !near.iter().any(|have| have.day == day) {
                near.push(Candidate {
                    source: "Text",
                    day,
                    line: Some(line.clone()),
                });
            }
        }
    }
    let fits =
        |candidate: &Candidate| arrived.is_none_or(|arrived| plausible(candidate.day, arrived));
    let (mut offered, unlikely): (Vec<Candidate>, Vec<Candidate>) =
        near.into_iter().partition(fits);
    if let Some(day) = mail_day(conn, document)?
        && !offered.iter().any(|have| have.day == day)
    {
        offered.push(Candidate {
            source: "Mail",
            day,
            line: None,
        });
    }
    offered.extend(unlikely);
    offered.truncate(OFFERED);
    Ok(offered)
}

/// The filed documents without a date, oldest first: every invoice and receipt (#163), every
/// contract and delivery note (#169). One the owner left without a date is not asked.
pub fn undated(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT d.id FROM documents d WHERE d.state = 'filed'
         AND ((d.kind IN ('invoice', 'receipt')
               AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = 'invoice_date'))
           OR (d.kind IN ('contract', 'delivery')
               AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = 'date')))
         AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = ?1)
         ORDER BY d.imported_at, d.id",
    )?
    .query_map([crate::links::NO_DATE], |row| row.get(0))?
    .collect()
}

/// The owner's date of a document, typed or chosen: a correction that stays. An invoice or a
/// receipt takes it as a correction at the document does, a paper as a value of the owner, and
/// the checks run again. Returns the state after them.
pub fn set(
    conn: &Connection,
    document: i64,
    text: &str,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let kind: String = conn.query_row(
        "SELECT kind FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    let field = field_of(Kind::from_code(&kind)).ok_or(Refused::Mismatch)?;
    if field == "invoice_date" {
        return crate::corrections::correct(conn, document, field, text, now);
    }
    let (printed, value) = crate::review::typed(Form::Date, text)?;
    let tx = conn.unchecked_transaction()?;
    crate::review::store_owner(&tx, document, field, &printed, &value, None, now)?;
    let verdict = checks::decide(&tx, document, now)?;
    tx.commit()?;
    Ok(if verdict.filed() {
        "filed".into()
    } else {
        "waiting".into()
    })
}

/// Once: the invoices and receipts already filed or waiting are checked for a plausible date. Only
/// a document whose date is not plausible is touched: it is read again by code where its text
/// holds a split date, so a date that can be mended is, and then the checks decide. The owner's
/// date and a document the owner holds stay. Returns how many were decided again.
pub fn recheck_once(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    const DONE: &str = "checks.dates_plausible";
    let done: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [DONE], |row| {
            row.get(0)
        })
        .optional()?;
    if done.is_some() {
        return Ok(0);
    }
    let documents: Vec<(i64, String)> = conn
        .prepare(
            "SELECT d.id, d.kind FROM documents d WHERE d.kind IN ('invoice', 'receipt') AND d.state IN ('filed', 'waiting')
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')
             AND NOT EXISTS (SELECT 1 FROM intake_jobs j WHERE j.document_id = d.id AND j.stage NOT IN ('filed', 'waiting', 'failed'))
             ORDER BY d.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.unchecked_transaction()?;
    let mut decided = 0;
    for (document, kind) in documents {
        let chosen = checks::chosen(&checks::values(&tx, document)?);
        let Some(seen) = chosen.get("invoice_date") else {
            continue;
        };
        if seen.family == "owner" {
            continue;
        }
        let (Ok(date), Some(arrived)) = (seen.value.parse::<Date>(), arrived(&tx, document)?)
        else {
            continue;
        };
        if plausible(date, arrived) {
            continue;
        }
        let split = crate::documents::lines_of(&tx, document)?
            .iter()
            .any(|text| has_split(text));
        if split {
            crate::readers::read_document(&tx, document, Kind::from_code(&kind), now)?;
        }
        checks::decide(&tx, document, now)?;
        decided += 1;
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![DONE],
    )?;
    tx.commit()?;
    Ok(decided)
}

#[cfg(test)]
mod tests;
