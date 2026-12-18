//! The whole months a lookup reads, from a first to a last, both included. A year, a quarter, a month, "seit" a month
//! and all time are each such months; `reckoned` makes them of what a step names (knowledge/decision-chat.md, "The
//! lookups").

use rusqlite::Connection;

use crate::chat::Asked;
use crate::evaluations::{self, Period, Totals};

mod reckoned;

pub(in crate::chat) use reckoned::{Periods, not_a_month, not_a_quarter, periods_of};

const MONTHS_OF_A_YEAR: i32 = 12;
const MONTHS_OF_A_QUARTER: i8 = 3;
/// The quarters of a year.
pub(in crate::chat) const QUARTERS: std::ops::RangeInclusive<u8> = 1..=4;

/// A month of a year that the calendar holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::chat) struct Month {
    year: i32,
    month: i8,
}

impl Month {
    pub(in crate::chat) fn new(year: i32, month: i8) -> Option<Self> {
        (1..=12).contains(&month).then_some(Self { year, month })
    }

    fn of_day(day: jiff::civil::Date) -> Self {
        Self {
            year: i32::from(day.year()),
            month: day.month(),
        }
    }

    /// `YYYY-MM`, none for a text that is no month.
    pub(in crate::chat) fn of_text(text: &str) -> Option<Self> {
        let (year, month) = text.split_once('-')?;
        if year.len() != 4 || month.len() != 2 {
            return None;
        }
        Self::new(year.parse().ok()?, month.parse().ok()?)
    }

    fn january(year: i32) -> Self {
        Self { year, month: 1 }
    }

    fn december(year: i32) -> Self {
        Self { year, month: 12 }
    }

    /// Counted from January of the year 0, so two months are apart by the difference of their numbers.
    fn number(self) -> i32 {
        self.year * MONTHS_OF_A_YEAR + i32::from(self.month) - 1
    }

    fn of_number(number: i32) -> Self {
        // The rest of a division by twelve is a month from 0 to 11.
        let month = i8::try_from(number.rem_euclid(MONTHS_OF_A_YEAR) + 1).unwrap_or(1);
        Self {
            year: number.div_euclid(MONTHS_OF_A_YEAR),
            month,
        }
    }

    fn plus(self, months: i32) -> Self {
        Self::of_number(self.number() + months)
    }

    /// `YYYY-MM`.
    pub(in crate::chat) fn text(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    fn name(self) -> &'static str {
        let at = usize::from(self.month.unsigned_abs()).saturating_sub(1);
        crate::recurring::MONTHS.get(at).copied().unwrap_or("")
    }
}

/// The whole months a lookup reads, from a first to a last, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::chat) struct Span {
    first: Month,
    last: Month,
}

impl Span {
    pub(in crate::chat) fn year(year: i32) -> Self {
        Self {
            first: Month::january(year),
            last: Month::december(year),
        }
    }

    /// None for a month the calendar does not hold.
    pub(in crate::chat) fn month(year: i32, month: i8) -> Option<Self> {
        let month = Month::new(year, month)?;
        Some(Self {
            first: month,
            last: month,
        })
    }

    /// None where the first comes after the last.
    pub(in crate::chat) fn months(first: Month, last: Month) -> Option<Self> {
        (first <= last).then_some(Self { first, last })
    }

    /// None for a quarter outside one to four.
    pub(in crate::chat) fn quarter(year: i32, quarter: u8) -> Option<Self> {
        if !QUARTERS.contains(&quarter) {
            return None;
        }
        let first = Month::new(
            year,
            i8::try_from(quarter - 1).ok()? * MONTHS_OF_A_QUARTER + 1,
        )?;
        Some(Self {
            first,
            last: first.plus(i32::from(MONTHS_OF_A_QUARTER) - 1),
        })
    }

    /// The period of "Auswertungen" over the same months, none for a year the calendar does not hold.
    pub(in crate::chat) fn period(self) -> Option<Period> {
        Period::of_months(&self.first.text(), &self.last.text())
    }

    /// The totals of the span, nothing for a span the calendar does not hold.
    pub(in crate::chat) fn totals(self, conn: &Connection) -> rusqlite::Result<Totals> {
        match self.period() {
            Some(period) => evaluations::period(conn, period),
            None => evaluations::year(conn, i32::MIN),
        }
    }

    /// Its first and last day, as ISO days compared as text.
    pub(in crate::chat) fn days(self) -> (String, String) {
        // No month has a later day than the 31st.
        (
            format!("{}-01", self.first.text()),
            format!("{}-31", self.last.text()),
        )
    }

    pub(in crate::chat) fn count_months(self) -> usize {
        usize::try_from(self.last.number() - self.first.number() + 1).unwrap_or(0)
    }

    /// `YYYY-MM` of the month at `at` of the span, 0 being its first.
    pub(in crate::chat) fn month_at(self, at: usize) -> String {
        self.first
            .plus(i32::try_from(at).unwrap_or(i32::MAX))
            .text()
    }

    /// The same months a year before.
    pub(in crate::chat) fn a_year_before(self) -> Self {
        self.shifted(-MONTHS_OF_A_YEAR)
    }

    /// The same months a month later.
    pub(in crate::chat) fn a_month_later(self) -> Self {
        self.shifted(1)
    }

    /// The year of its last month.
    pub(in crate::chat) fn last_year(self) -> i32 {
        self.last.year
    }

    /// How many months it shares with `other`.
    pub(in crate::chat) fn months_shared(self, other: Self) -> usize {
        let first = self.first.max(other.first).number();
        let last = self.last.min(other.last).number();
        usize::try_from(last - first + 1).unwrap_or(0)
    }

    /// Whether it begins after the month of `today`.
    pub(in crate::chat) fn begins_after(self, today: jiff::civil::Date) -> bool {
        self.first > Month::of_day(today)
    }

    /// The same months, beginning in another year.
    pub(in crate::chat) fn begun_in(self, year: i32) -> Self {
        self.shifted((year - self.first.year) * MONTHS_OF_A_YEAR)
    }

    fn shifted(self, months: i32) -> Self {
        Self {
            first: self.first.plus(months),
            last: self.last.plus(months),
        }
    }

    /// Whether every month of the span lies in the year.
    pub(in crate::chat) fn within(self, year: i32) -> bool {
        self.first.year == year && self.last.year == year
    }

    pub(in crate::chat) fn is_one_month(self) -> bool {
        self.first == self.last
    }

    /// The span in words: "2026", "Mai 2026", "1. Quartal 2026", "März bis August 2026", "November 2025 bis Februar
    /// 2026", "2024 bis 2026".
    pub(in crate::chat) fn label(self) -> String {
        let (first, last) = (self.first, self.last);
        let whole_years = first.month == 1 && last.month == 12;
        if whole_years && first.year == last.year {
            return first.year.to_string();
        }
        if whole_years {
            return format!("{} bis {}", first.year, last.year);
        }
        if first == last {
            return format!("{} {}", first.name(), first.year);
        }
        if first.year != last.year {
            return format!(
                "{} {} bis {} {}",
                first.name(),
                first.year,
                last.name(),
                last.year
            );
        }
        let quarter = (first.month - 1) % MONTHS_OF_A_QUARTER == 0
            && last.month - first.month == MONTHS_OF_A_QUARTER - 1;
        if quarter {
            return format!(
                "{}. Quartal {}",
                (first.month - 1) / MONTHS_OF_A_QUARTER + 1,
                first.year
            );
        }
        format!("{} bis {} {}", first.name(), last.name(), first.year)
    }

    /// Its first and last month as `Asked` keeps them, `YYYY-MM`.
    pub(in crate::chat) fn to_asked(self) -> (String, String) {
        (self.first.text(), self.last.text())
    }

    /// The span an "Aufstellung" was asked for: its months, else its year or its month. None for bookings searched in
    /// every year.
    pub(in crate::chat) fn of_asked(asked: &Asked) -> Option<Self> {
        let months = asked
            .first_month
            .as_deref()
            .and_then(Month::of_text)
            .zip(asked.last_month.as_deref().and_then(Month::of_text))
            .and_then(|(first, last)| Self::months(first, last));
        months.or_else(|| {
            let year = asked.year?;
            Some(
                asked
                    .month
                    .and_then(|month| Self::month(year, month))
                    .unwrap_or_else(|| Self::year(year)),
            )
        })
    }

    /// What a lookup over bookings was asked, for its "Aufstellung": its months, and the year or the month where the
    /// span is one, so a reader of before still finds it. No span is every year.
    pub(in crate::chat) fn asked_over_bookings(
        span: Option<Self>,
        tool: &str,
        query: &str,
    ) -> Asked {
        let mut asked = Asked {
            tool: tool.to_owned(),
            query: query.to_owned(),
            ..Asked::default()
        };
        let Some(span) = span else {
            return asked;
        };
        let (first, last) = span.to_asked();
        (asked.first_month, asked.last_month) = (Some(first), Some(last));
        if span.within(span.first.year) && (span.is_one_month() || span.count_months() == 12) {
            asked.year = Some(span.first.year);
            asked.month = span.is_one_month().then_some(span.first.month);
        }
        asked
    }
}
