//! The "Aufstellung" of an answer of the chat (#90): what a lookup over bookings worked out, made by the core from the
//! bookings themselves whenever it is opened, never by the model. Its title, period, count and sum, the mean per month,
//! the highest and the lowest month, each month with its count, share and amount, and the bookings by month, with the
//! filter of "Umsätze" that gives exactly these bookings (#64).

use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use super::CommandError;
use super::money::{BookingFilter, months::booking_months};
use crate::chat::{Asked, contains_all, words};
use crate::money::Cents;

/// A month of an "Aufstellung".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownMonth {
    /// `YYYY-MM`.
    pub month: String,
    pub count: u32,
    pub cents: i32,
    pub text: String,
    /// Its share of the sum in tenths of a percent.
    pub share: u32,
    pub bookings: Vec<u32>,
}

/// The filter of "Umsätze" that opens the bookings of an "Aufstellung".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownJump {
    pub from: String,
    pub to: String,
    pub category: Option<u32>,
    pub party: Option<u32>,
    pub text: Option<String>,
    pub direction: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    pub title: String,
    pub period: String,
    /// "out" for money out, "in" for money in.
    pub direction: String,
    pub count: u32,
    pub sum: i32,
    pub sum_text: String,
    pub mean_text: String,
    pub highest: Option<String>,
    pub lowest: Option<String>,
    pub months: Vec<BreakdownMonth>,
    pub jump: BreakdownJump,
    /// When the archive changed since it was first made: "Seit dem 03.11.2026 hat sich das Archiv geändert".
    pub changed: Option<String>,
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

const MONTHS: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

fn month_name(month: &str) -> String {
    let at: usize = month.get(5..7).and_then(|at| at.parse().ok()).unwrap_or(1);
    format!(
        "{} {}",
        MONTHS.get(at.saturating_sub(1)).copied().unwrap_or(""),
        month.get(0..4).unwrap_or("")
    )
}

/// How many bookings of the range a category or a party has, so of several that match the words the one with
/// bookings is taken. `column` is one of two fixed expressions of this file.
fn booked(conn: &Connection, column: &str, id: i64, from: &str, to: &str) -> i64 {
    conn.query_row(
        &format!("SELECT count(*) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE {column} = ?1 AND b.day >= ?2 AND b.day <= ?3 AND b.replaced_by IS NULL"),
        rusqlite::params![id, from, to],
        |row| row.get(0),
    )
    .unwrap_or(0)
}

/// The "Aufstellung" of what a lookup asked, or none when the lookup names nothing the archive holds.
pub fn of(conn: &Connection, asked: &Asked) -> Result<Option<Breakdown>, CommandError> {
    let wanted = words(Some(&asked.query));
    // A search in every year reaches from the first day the archive could hold to the last.
    let (from, to) = match (
        asked.year,
        asked.month.filter(|month| (1..=12).contains(month)),
    ) {
        (Some(year), Some(month)) => (
            format!("{year}-{month:02}-01"),
            format!("{year}-{month:02}-31"),
        ),
        (Some(year), None) => (format!("{year}-01-01"), format!("{year}-12-31")),
        (None, _) => ("0001-01-01".to_owned(), "9999-12-31".to_owned()),
    };
    let base = BookingFilter {
        account: None,
        from: Some(from.clone()),
        to: Some(to.clone()),
        category: None,
        text: None,
        offset: 0,
        limit: 500,
        around: None,
        direction: None,
        without_category: None,
        party: None,
        bookings: None,
        document: None,
        except_categories: None,
    };
    let (filter, title) = match asked.tool.as_str() {
        "kategorie" => {
            let found: Option<(i64, String, String)> = conn
                .prepare("SELECT id, name, direction FROM categories ORDER BY position, id")
                .map_err(database)?
                .query_map([], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(database)?
                .filter_map(Result::ok)
                .filter(|(_, name, _)| !wanted.is_empty() && contains_all(name, &wanted))
                .max_by_key(|(id, _, _)| {
                    booked(
                        conn,
                        "iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))",
                        *id,
                        &from,
                        &to,
                    )
                });
            let Some((id, name, direction)) = found else {
                return Ok(None);
            };
            (
                BookingFilter {
                    category: u32::try_from(id).ok(),
                    direction: Some(if direction == "in" { "in" } else { "out" }.to_owned()),
                    ..base
                },
                name,
            )
        }
        "partei" => {
            let found: Option<(i64, String)> = conn
                .prepare("SELECT id, name FROM parties ORDER BY id")
                .map_err(database)?
                .query_map([], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(database)?
                .filter_map(Result::ok)
                .filter(|(_, name)| !wanted.is_empty() && contains_all(name, &wanted))
                .max_by_key(|(id, _)| booked(conn, "b.party_id", *id, &from, &to));
            let Some((id, name)) = found else {
                return Ok(None);
            };
            (
                BookingFilter {
                    party: u32::try_from(id).ok(),
                    ..base
                },
                name,
            )
        }
        // Exactly the bookings the answer found (#134): the whole query as one text found others.
        "buchungen" if !asked.query.trim().is_empty() => {
            let hits = crate::chat::booking_hits(conn, Some(&asked.query), asked.year, asked.month)
                .map_err(database)?;
            if hits.is_empty() {
                return Ok(None);
            }
            (
                BookingFilter {
                    bookings: Some(
                        hits.iter()
                            .filter_map(|hit| u32::try_from(hit.id).ok())
                            .collect(),
                    ),
                    ..base
                },
                format!("„{}“", asked.query.trim()),
            )
        }
        _ => return Ok(None),
    };
    let last_month = to.get(0..7).map(str::to_owned);
    let mut shown = booking_months(conn, &filter, last_month, 12)?;
    // A search over every year holds more than the 12 months a call gives (#151): the older ones are fetched too, so the
    // "Aufstellung" sums what the answer summed.
    if asked.year.is_none() {
        let mut older = shown.older.clone();
        for _ in 0..20 {
            let Some(anchor) = older.take() else { break };
            let more = booking_months(conn, &filter, Some(anchor), 12)?;
            older = more.older.clone();
            shown.months.extend(more.months);
        }
    }
    if shown.months.is_empty() {
        return Ok(None);
    }
    // A party or a search counts on the side that holds more money, a category on its own; money the other way lowers
    // it, as "Auswertungen" counts a refund (knowledge/decision-evaluations.md).
    let income: i64 = shown
        .months
        .iter()
        .map(|month| i64::from(month.income))
        .sum();
    let spending: i64 = shown
        .months
        .iter()
        .map(|month| i64::from(month.spending))
        .sum();
    let direction = filter
        .direction
        .clone()
        .unwrap_or_else(|| if income > spending { "in" } else { "out" }.to_owned());
    let cents_of = |income: i32, spending: i32| {
        if direction == "in" {
            i64::from(income) - i64::from(spending)
        } else {
            i64::from(spending) - i64::from(income)
        }
    };
    let sum: i64 = shown
        .months
        .iter()
        .map(|month| cents_of(month.income, month.spending))
        .sum();
    let mut months: Vec<BreakdownMonth> = shown
        .months
        .iter()
        .map(|month| {
            let cents = cents_of(month.income, month.spending);
            Ok(BreakdownMonth {
                month: month.month.clone(),
                count: month.count,
                cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
                text: Cents::new(cents).to_string(),
                share: if sum == 0 {
                    0
                } else {
                    u32::try_from((cents * 1000 + sum / 2) / sum).unwrap_or(0)
                },
                bookings: month.rows.iter().map(|row| row.id).collect(),
            })
        })
        .collect::<Result<_, CommandError>>()?;
    months.sort_by(|a, b| a.month.cmp(&b.month));
    let first = months
        .first()
        .map(|month| month.month.clone())
        .unwrap_or_default();
    let last = months
        .last()
        .map(|month| month.month.clone())
        .unwrap_or_default();
    let span = |from: &str, to: &str| -> i64 {
        let number = |month: &str| {
            month
                .get(0..4)
                .and_then(|year| year.parse::<i64>().ok())
                .unwrap_or(0)
                * 12
                + month
                    .get(5..7)
                    .and_then(|at| at.parse::<i64>().ok())
                    .unwrap_or(1)
        };
        number(to) - number(from) + 1
    };
    let mean = sum / span(&first, &last).max(1);
    let highest = months
        .iter()
        .max_by_key(|month| month.cents)
        .map(|month| format!("{} mit {}", month_name(&month.month), month.text));
    let lowest = months
        .iter()
        .min_by_key(|month| month.cents)
        .map(|month| format!("{} mit {}", month_name(&month.month), month.text));
    let count = months.iter().map(|month| month.count).sum();
    let sum32 = i32::try_from(sum).map_err(|_| CommandError::internal())?;
    let changed = asked.sum_then.filter(|then| *then != sum).map(|_| {
        format!(
            "Seit dem {} hat sich das Archiv geändert",
            asked
                .made_at
                .get(0..10)
                .map(|day| day.split('-').rev().collect::<Vec<_>>().join("."))
                .unwrap_or_default()
        )
    });
    Ok(Some(Breakdown {
        title: match asked.year {
            Some(year) => format!("{title} {year}"),
            None => title,
        },
        period: if first == last {
            month_name(&first)
        } else {
            format!("{} bis {}", month_name(&first), month_name(&last))
        },
        direction: direction.clone(),
        count,
        sum: sum32,
        sum_text: Cents::new(sum).to_string(),
        mean_text: Cents::new(mean).to_string(),
        highest,
        lowest,
        months,
        jump: BreakdownJump {
            from,
            to,
            category: filter.category,
            party: filter.party,
            text: filter.text.clone(),
            direction,
        },
        changed,
    }))
}

#[cfg(test)]
mod tests;
