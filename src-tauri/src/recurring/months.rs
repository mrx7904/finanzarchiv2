//! The months of a recurring payment as Auswertungen marks them in its block "Wiederkehrend": paid, paid with another
//! amount than the payment before, open or nothing.

use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

/// A payment of the run: its day, its amount as booked and its booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paid {
    pub day: Date,
    pub cents: i64,
    pub booking: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MonthState {
    Paid,
    /// Paid, with another amount than the payment before.
    Changed,
    /// Not begun by the end of the period, or the month the next payment is due.
    Open,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month {
    pub first: Date,
    pub state: MonthState,
    /// The first payment of the month, as a positive amount, and its booking.
    pub paid: Option<Paid>,
}

/// Each month by its first day, from the payments the run shows (oldest first), the day the next one is due and the
/// last day of the period.
pub fn states(history: &[Paid], next: Option<Date>, months: &[Date], to: Date) -> Vec<Month> {
    months
        .iter()
        .map(|&first| {
            let in_month = |day: Date| day.year() == first.year() && day.month() == first.month();
            let previous = history.iter().rev().find(|paid| paid.day < first);
            match history.iter().find(|paid| in_month(paid.day)) {
                Some(paid) => Month {
                    first,
                    state: if previous.is_some_and(|before| before.cents != paid.cents) {
                        MonthState::Changed
                    } else {
                        MonthState::Paid
                    },
                    paid: Some(Paid {
                        cents: paid.cents.abs(),
                        ..*paid
                    }),
                },
                None => Month {
                    first,
                    state: if first > to || next.is_some_and(in_month) {
                        MonthState::Open
                    } else {
                        MonthState::None
                    },
                    paid: None,
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn paid(day: Date, cents: i64, booking: i64) -> Paid {
        Paid {
            day,
            cents,
            booking,
        }
    }

    #[test]
    fn a_month_is_paid_changed_open_or_nothing() {
        let history = [
            paid(date(2026, 1, 5), -999, 1),
            paid(date(2026, 2, 5), -999, 2),
            paid(date(2026, 3, 5), -1_199, 3),
        ];
        let months = [
            date(2025, 12, 1),
            date(2026, 1, 1),
            date(2026, 2, 1),
            date(2026, 3, 1),
            date(2026, 4, 1),
            date(2026, 5, 1),
            date(2026, 6, 1),
        ];
        let shown = states(&history, Some(date(2026, 4, 5)), &months, date(2026, 5, 20));
        let said: Vec<_> = shown
            .iter()
            .map(|month| (month.state, month.paid.map(|one| (one.cents, one.booking))))
            .collect();
        assert_eq!(
            said,
            vec![
                (MonthState::None, None),
                (MonthState::Paid, Some((999, 1))),
                (MonthState::Paid, Some((999, 2))),
                (MonthState::Changed, Some((1_199, 3))),
                (MonthState::Open, None),
                (MonthState::None, None),
                (MonthState::Open, None),
            ]
        );
    }
}
