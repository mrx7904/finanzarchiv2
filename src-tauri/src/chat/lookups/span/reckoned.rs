//! The months a step names, reckoned by code in one fixed order, so the model never reckons a date: all time, then
//! a first and a last month, then a quarter, then a month, then a year, then the year the chat is held to or the
//! running one.

use jiff::civil::Date;
use rusqlite::Connection;

use super::{Month, Span};
use crate::chat::lookups::{Param, Step, Tool};

/// The periods a step reads: none for a lookup without one and for bookings searched in every year, the second only
/// for a comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::chat) struct Periods {
    pub(in crate::chat) span: Option<Span>,
    pub(in crate::chat) other: Option<Span>,
}

/// What a step is reckoned against: the month it is asked in, the year the chat is held to, and the years of the
/// archive, newest first, where the step reaches to an end of the archive.
struct On<'a> {
    today: Month,
    held: Option<i32>,
    years: &'a [i32],
}

/// The periods of a step on `today`, in a chat held to `held`, or why they cannot be reckoned, in German for the
/// model. A step of no lookup the app has reads none.
pub(in crate::chat) fn periods_of(
    conn: &Connection,
    step: &Step,
    today: Date,
    held: Option<i32>,
) -> rusqlite::Result<Result<Periods, String>> {
    let Some(tool) = step.tool.as_deref().and_then(Tool::of) else {
        return Ok(Ok(Periods::default()));
    };
    let running = i32::from(today.year());
    if !tool.takes_period() {
        let year = step.year.or(held).unwrap_or(running);
        let last_known = step.year.or(held).is_none() && step.month.is_none() && step.day.is_none();
        let span =
            (tool.takes_param(Param::Year) && !(tool == Tool::Balances && last_known)).then(|| {
                step.month
                    .and_then(|month| Span::month(year, month))
                    .unwrap_or_else(|| Span::year(year))
            });
        return Ok(Ok(Periods { span, other: None }));
    }
    if tool == Tool::Bookings && held.is_none() && !names_a_period(step) {
        return Ok(Ok(Periods::default()));
    }
    let years = if reaches_an_end_of_the_archive(step) {
        crate::evaluations::years(conn)?
    } else {
        Vec::new()
    };
    let on = On {
        today: Month::of_day(today),
        held,
        years: &years,
    };
    Ok(asked(step, &on).and_then(|span| {
        let other = match tool {
            Tool::Comparison => Some(other(step, span)?),
            _ => None,
        };
        Ok(Periods {
            span: Some(span),
            other,
        })
    }))
}

fn names_a_period(step: &Step) -> bool {
    step.all
        || step.year.is_some()
        || step.month.is_some()
        || step.quarter.is_some()
        || step.from.is_some()
        || step.to.is_some()
}

/// All time, and a last month without a first, reach to the years of the archive.
fn reaches_an_end_of_the_archive(step: &Step) -> bool {
    step.all || (step.to.is_some() && step.from.is_none())
}

fn asked(step: &Step, on: &On<'_>) -> Result<Span, String> {
    if step.all {
        return Ok(on.held.map_or_else(|| every_year(on), Span::year));
    }
    if step.from.is_some() || step.to.is_some() {
        let names_a_part = step.year.is_some() || step.quarter.is_some() || step.month.is_some();
        let start = names_a_part
            .then(|| named_alone(step, on))
            .transpose()?
            .map(|span| span.first);
        return range(step, on, start);
    }
    named_alone(step, on)
}

/// The months a quarter, a month or a year names, without a first or a last month.
fn named_alone(step: &Step, on: &On<'_>) -> Result<Span, String> {
    let year = step.year.or(on.held).unwrap_or(on.today.year);
    let span = match step.quarter {
        Some(quarter) => {
            Span::quarter(year, quarter).ok_or_else(|| not_a_quarter(quarter, "quarter"))?
        }
        None => step
            .month
            .and_then(|month| Span::month(year, month))
            .unwrap_or_else(|| Span::year(year)),
    };
    // A quarter or a month named without a year that has not begun yet is the last one that has.
    let yearless = step.year.is_none() && on.held.is_none();
    Ok(if yearless && span.first > on.today {
        span.a_year_before()
    } else {
        span
    })
}

/// From the first to the last year of the archive, the running year for an archive without any.
fn every_year(on: &On<'_>) -> Span {
    match (on.years.last(), on.years.first()) {
        (Some(first), Some(last)) => Span {
            first: Month::january(*first),
            last: Month::december(*last),
        },
        _ => Span::year(on.today.year),
    }
}

/// Why a number is no quarter, `name` being the parameter it was given as.
pub(in crate::chat) fn not_a_quarter(quarter: impl std::fmt::Display, name: &str) -> String {
    format!("{quarter} ist kein Quartal. Gib {name} als Zahl von 1 bis 4 an.")
}

/// Why a text is no month, `name` being the parameter it was given as.
pub(in crate::chat) fn not_a_month(written: &str, name: &str) -> String {
    format!("„{written}“ ist kein Monat. Gib {name} als Jahr und Monat an, etwa 2026-03.")
}

/// A first month runs up to today's, a last starts where the quarter, the month or the year the step names starts, if
/// not after it, else at the first month of the archive. In a chat held to a year both stay in it. A month without a
/// year is of the year the step names, else of the held or the running one; a first month after today's is then of the
/// year before, and a last month before the first of the year after it. A first month without a year before a last
/// with one is the last such month up to it.
fn range(step: &Step, on: &On<'_>, start: Option<Month>) -> Result<Span, String> {
    let yearless = Yearless {
        year: step.year.or(on.held).unwrap_or(on.today.year),
        may_go_back: step.year.is_none(),
        today: on.today,
    };
    let from = step
        .from
        .as_deref()
        .map(|text| written(text, "from"))
        .transpose()?;
    let to = step
        .to
        .as_deref()
        .map(|text| written(text, "to"))
        .transpose()?;
    let (first, last) = match (from, to) {
        (Some(Written::Alone(month)), Some(to)) if !matches!(to, Written::Alone(_)) => {
            let last = yearless.last(to, None);
            (Some(up_to(last, month)), Some(last))
        }
        (from, to) => {
            let first = from.map(|from| yearless.first(from));
            (first, to.map(|to| yearless.last(to, first)))
        }
    };
    let last = last.unwrap_or_else(|| open_end(on));
    let first = first
        .or(start.filter(|start| *start <= last))
        .unwrap_or_else(|| open_start(on, last));
    Span::months(first, last).ok_or_else(|| "from liegt nach to.".to_owned())
}

fn open_end(on: &On<'_>) -> Month {
    match on.held {
        Some(year) if year != on.today.year => Month::december(year),
        _ => on.today,
    }
}

fn open_start(on: &On<'_>, last: Month) -> Month {
    let first = match (on.held, on.years.last()) {
        (Some(year), _) => Month::january(year),
        (None, Some(year)) => Month::january(*year),
        (None, None) => Month::january(last.year),
    };
    first.min(last)
}

/// A first or a last month as `calls` writes it: `YYYY-MM`, `MM` or `YYYY`.
enum Written {
    Month(Month),
    Alone(i8),
    Year(i32),
}

fn written(text: &str, name: &str) -> Result<Written, String> {
    if let Some(month) = Month::of_text(text) {
        return Ok(Written::Month(month));
    }
    let number: Option<i32> = text.parse().ok();
    match (text.len(), number) {
        (4, Some(year)) => Ok(Written::Year(year)),
        (1 | 2, Some(month)) if (1..=12).contains(&month) => {
            Ok(Written::Alone(i8::try_from(month).unwrap_or(1)))
        }
        _ => Err(not_a_month(text, name)),
    }
}

/// How a month written without its year is given one.
struct Yearless {
    year: i32,
    may_go_back: bool,
    today: Month,
}

impl Yearless {
    fn first(&self, written: Written) -> Month {
        match written {
            Written::Month(month) => month,
            Written::Year(year) => Month::january(year),
            Written::Alone(month) => self.alone(month),
        }
    }

    fn last(&self, written: Written, first: Option<Month>) -> Month {
        match (written, first) {
            (Written::Month(month), _) => month,
            (Written::Year(year), _) => Month::december(year),
            (Written::Alone(month), Some(first)) => {
                let last = Month {
                    year: first.year,
                    month,
                };
                if last < first { last.plus(12) } else { last }
            }
            (Written::Alone(month), None) => self.alone(month),
        }
    }

    fn alone(&self, month: i8) -> Month {
        let month = Month {
            year: self.year,
            month,
        };
        if self.may_go_back && month > self.today {
            month.plus(-12)
        } else {
            month
        }
    }
}

/// The month of the year of `last`, or of the year before where it would come after `last`.
fn up_to(last: Month, month: i8) -> Month {
    let first = Month {
        year: last.year,
        month,
    };
    if first > last { first.plus(-12) } else { first }
}

/// The second period of a comparison: a quarter, a month or a year of its own, else the same months a year before.
/// A second quarter or month without its year is of the year the first begins in.
fn other(step: &Step, first: Span) -> Result<Span, String> {
    if step.all {
        return Err("vergleich braucht zwei begrenzte Zeiträume.".to_owned());
    }
    let pinned = step
        .other_from
        .as_deref()
        .and_then(Month::of_text)
        .zip(step.other_to.as_deref().and_then(Month::of_text));
    if let Some((from, to)) = pinned {
        return Span::months(from, to).ok_or_else(|| "from liegt nach to.".to_owned());
    }
    let year = step.other_year.unwrap_or(first.first.year);
    if let Some(quarter) = step.other_quarter {
        return Span::quarter(year, quarter).ok_or_else(|| not_a_quarter(quarter, "other_quarter"));
    }
    if let Some(month) = step.other_month.and_then(|month| Span::month(year, month)) {
        return Ok(month);
    }
    Ok(match step.other_year {
        Some(year) => first.begun_in(year),
        None => first.a_year_before(),
    })
}

impl Step {
    /// The step with its periods written as months, so it reads them again unchanged wherever it runs: in a lookup
    /// run directly, which holds no year, and in its "Aufstellung".
    pub(in crate::chat) fn pin(&mut self, periods: Periods) {
        if let Some(span) = periods.span {
            let (from, to) = span.to_asked();
            (self.from, self.to) = (Some(from), Some(to));
            (self.year, self.month, self.quarter, self.all) = (None, None, None, false);
        }
        if let Some(other) = periods.other {
            let (from, to) = other.to_asked();
            (self.other_from, self.other_to) = (Some(from), Some(to));
            (self.other_year, self.other_month, self.other_quarter) = (None, None, None);
        }
    }
}
