//! The period of "Auswertungen" (knowledge/decision-evaluations.md): whole months from a first to a last, a year
//! being its twelve months. Every figure of the view is of a period, and compares with the period before it: as
//! many months, just before, which for a year is the year before.

use jiff::ToSpan;
use jiff::civil::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    /// The first day of its first month.
    pub first: Date,
    /// The last day of its last month.
    pub last: Date,
}

impl Period {
    /// The twelve months of a year, None for a year the calendar does not hold.
    pub fn year(year: i32) -> Option<Self> {
        let year = i16::try_from(year).ok()?;
        Some(Self {
            first: Date::new(year, 1, 1).ok()?,
            last: Date::new(year, 12, 31).ok()?,
        })
    }

    /// The months from `from` to `to`, both `YYYY-MM` and both included; None when one is no month or `from` comes
    /// after `to`.
    pub fn of_months(from: &str, to: &str) -> Option<Self> {
        let month = |text: &str| -> Option<Date> {
            if text.len() != 7 {
                return None;
            }
            format!("{text}-01").parse().ok()
        };
        let first = month(from)?;
        let last = month(to)?.last_of_month();
        (first <= last).then_some(Self { first, last })
    }

    pub fn months(&self) -> usize {
        let count = (i32::from(self.last.year()) - i32::from(self.first.year())) * 12
            + i32::from(self.last.month())
            - i32::from(self.first.month())
            + 1;
        // The first day never lies after the last, so the count is never below zero.
        usize::try_from(count).unwrap_or(0)
    }

    /// The place of the month of a day in the period, None for a day outside it.
    pub fn month_of(&self, day: Date) -> Option<usize> {
        if day < self.first || day > self.last {
            return None;
        }
        let at = (i32::from(day.year()) - i32::from(self.first.year())) * 12
            + i32::from(day.month())
            - i32::from(self.first.month());
        usize::try_from(at).ok()
    }

    /// The year the period is, when it is the twelve months of one.
    pub fn whole_year(&self) -> Option<i16> {
        let year = self.first.year();
        (self.first.month() == 1 && Date::new(year, 12, 31).ok() == Some(self.last)).then_some(year)
    }

    /// The last day the figures reach: the period's last, or today while the period runs.
    pub fn end(&self, today: Date) -> Date {
        if today < self.first {
            self.last
        } else {
            self.last.min(today)
        }
    }

    /// As many months as the period holds, just before it. For a year the year before.
    pub fn before(&self) -> Self {
        let months = self.months_as_span();
        // A day before the start of the calendar stays the first day.
        Self {
            first: self
                .first
                .checked_sub(months.months())
                .unwrap_or(self.first),
            last: self.first.checked_sub(1.day()).unwrap_or(self.first),
        }
    }

    /// Where the period before ends when this one ends at `end`: its last day for the last day of this one, else the
    /// same day as many months before, a day the month lacks as its last (the 29 February as the 28th).
    pub fn before_end(&self, end: Date) -> Date {
        let before = self.before();
        if end >= self.last {
            return before.last;
        }
        let months = self.months_as_span();
        end.checked_sub(months.months())
            .unwrap_or(before.last)
            .clamp(before.first, before.last)
    }

    fn months_as_span(&self) -> i64 {
        // The months of a period the calendar holds fit their type.
        i64::try_from(self.months()).unwrap_or(0)
    }
}
