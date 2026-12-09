//! The "Aufstellung" of an answer of the chat: what a lookup over bookings worked out, made by the core from the
//! bookings themselves whenever it is opened, never by the model. Its title, period, count and sum, the mean per month,
//! the highest and the lowest month, each month with its count, share and amount, and the bookings by month, with the
//! filter of "Umsätze" that gives exactly these bookings.

use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use super::CommandError;
use super::money::months::{MonthColumn, booking_months, month_word};
use super::money::page::MAX_PAGE_ROWS;
use super::money::{BookingFilter, BookingParty};
use crate::chat::Asked;
use crate::chat::breakdown::{self, MonthAmount, MonthMoney, Named, Range};
use crate::commands::OrInternal;
use crate::directions::Direction;
use crate::money::Cents;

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
    pub direction: Direction,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    pub title: String,
    pub period: String,
    pub direction: Direction,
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

const MONTHS_OF_A_CALL: u32 = 12;

/// A search over every year asks for the months before those of a call this often at most.
const MAX_CALLS_BACK: u32 = 20;

const TENTHS_OF_A_PERCENT_OF_THE_WHOLE: i64 = 1000;

const ISO_DAY_LETTERS: usize = 10;

/// The "Aufstellung" of what a lookup asked, or none when the lookup names nothing the archive holds. Its numbers are
/// the course `chat::breakdown::reckon` gives, the one the lookup "verlauf" gives too.
pub fn of(conn: &Connection, asked: &Asked) -> Result<Option<Breakdown>, CommandError> {
    let range = Range::of(asked);
    let Some(named) = breakdown::named(conn, asked, &range).or_internal()? else {
        return Ok(None);
    };
    let filter = filter_of(&named, &range);
    let found = months_found(conn, &filter, &range, asked.year.is_none())?;
    if found.is_empty() {
        return Ok(None);
    }
    let course = breakdown::reckon(&money_of(&found), named.direction());
    let months: Vec<BreakdownMonth> = course
        .months
        .iter()
        .map(|month| breakdown_month(month, &found, course.sum))
        .collect::<Result<_, CommandError>>()?;
    let (first, last) = (month_at(months.first()), month_at(months.last()));
    let title = named.title(asked);
    Ok(Some(Breakdown {
        title: match asked.year {
            Some(year) => format!("{title} {year}"),
            None => title,
        },
        period: period_text(&first, &last),
        direction: course.direction,
        count: months.iter().map(|month| month.count).sum(),
        sum: i32::try_from(course.sum).map_err(|_| CommandError::internal())?,
        sum_text: Cents::new(course.sum).to_string(),
        mean_text: Cents::new(course.mean).to_string(),
        highest: course
            .highest
            .and_then(|at| months.get(at))
            .map(month_with_amount),
        lowest: course
            .lowest
            .and_then(|at| months.get(at))
            .map(month_with_amount),
        months,
        jump: BreakdownJump {
            from: range.from,
            to: range.to,
            category: filter.category,
            party: filter.party.and_then(BookingParty::id),
            text: filter.text,
            direction: course.direction,
        },
        changed: changed_since(asked, course.sum),
    }))
}

/// The filter of "Umsätze" that finds what a lookup named.
fn filter_of(named: &Named, range: &Range) -> BookingFilter {
    let core = named.filter(range);
    BookingFilter {
        account: None,
        from: core.from,
        to: core.to,
        // An id of the archive fits the type.
        category: core.category.and_then(|id| u32::try_from(id).ok()),
        text: None,
        offset: 0,
        limit: MAX_PAGE_ROWS,
        around: None,
        direction: core.direction,
        without_category: None,
        party: match named {
            Named::Party(party) => u32::try_from(party.id).ok().map(BookingParty::Of),
            _ => None,
        },
        bookings: core.bookings.map(|ids| {
            ids.iter()
                .filter_map(|id| u32::try_from(*id).ok())
                .collect()
        }),
        document: None,
        except_categories: None,
    }
}

/// The money of each month as the course reckons it.
fn money_of(found: &[MonthColumn]) -> Vec<MonthMoney> {
    found
        .iter()
        .map(|month| MonthMoney {
            month: month.month.clone(),
            count: month.count,
            income: i64::from(month.income),
            spending: i64::from(month.spending),
        })
        .collect()
}

/// The months with bookings, the newest first. A search over every year holds more than the months a call gives: the
/// older ones are fetched too, so the "Aufstellung" sums what the answer summed.
fn months_found(
    conn: &Connection,
    filter: &BookingFilter,
    range: &Range,
    of_every_year: bool,
) -> Result<Vec<MonthColumn>, CommandError> {
    let last_month = range.to.get(0..7).map(str::to_owned);
    let newest = booking_months(conn, filter, last_month, MONTHS_OF_A_CALL)?;
    let mut months = newest.months;
    if of_every_year {
        let mut older = newest.older;
        for _ in 0..MAX_CALLS_BACK {
            let Some(anchor) = older.take() else { break };
            let more = booking_months(conn, filter, Some(anchor), MONTHS_OF_A_CALL)?;
            older = more.older;
            months.extend(more.months);
        }
    }
    Ok(months)
}

fn breakdown_month(
    month: &MonthAmount,
    found: &[MonthColumn],
    sum: i64,
) -> Result<BreakdownMonth, CommandError> {
    let cents = month.cents;
    Ok(BreakdownMonth {
        month: month.month.clone(),
        count: month.count,
        cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
        text: Cents::new(cents).to_string(),
        share: if sum == 0 {
            0
        } else {
            // A month against the sum of its side is below zero: its share shows as 0.
            u32::try_from((cents * TENTHS_OF_A_PERCENT_OF_THE_WHOLE + sum / 2) / sum).unwrap_or(0)
        },
        bookings: found
            .iter()
            .filter(|column| column.month == month.month)
            .flat_map(|column| column.rows.iter().map(|row| row.id))
            .collect(),
    })
}

fn month_at(end: Option<&BreakdownMonth>) -> String {
    end.map(|month| month.month.clone()).unwrap_or_default()
}

fn month_with_amount(month: &BreakdownMonth) -> String {
    format!("{} mit {}", month_title(&month.month), month.text)
}

fn period_text(first: &str, last: &str) -> String {
    if first == last {
        month_title(first)
    } else {
        format!("{} bis {}", month_title(first), month_title(last))
    }
}

/// "Januar 2026" of `YYYY-MM`.
fn month_title(month: &str) -> String {
    format!("{} {}", month_word(month), month.get(0..4).unwrap_or(""))
}

/// Told when the sum is another than on the day the "Aufstellung" was first made.
fn changed_since(asked: &Asked, sum: i64) -> Option<String> {
    asked.sum_then.filter(|then| *then != sum).map(|_| {
        format!(
            "Seit dem {} hat sich das Archiv geändert",
            asked
                .made_at
                .get(0..ISO_DAY_LETTERS)
                .map(|day| day.split('-').rev().collect::<Vec<_>>().join("."))
                .unwrap_or_default()
        )
    })
}

#[cfg(test)]
mod tests;
