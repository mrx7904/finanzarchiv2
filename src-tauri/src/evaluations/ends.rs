//! The balance at the end of each month, each week and of each account up to the end of a period, as Auswertungen
//! draws them beside its key figures and in "Kontostand". Read from the days of `steps::days`.

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

use super::Period;
use super::steps::{DayBalance, Days};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ends {
    /// One per month of the period that began by `to`: the last balance of all accounts on or before its last day,
    /// none before the first.
    pub months: Vec<Option<i64>>,
    /// The balance of all accounts on each Sunday up to `to`, and on the last day the days hold when it is not later.
    pub weeks: Vec<DayBalance>,
    pub accounts: Vec<AccountEnd>,
}

/// An account with its last balance on or before the end of the period, none before its first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountEnd {
    pub id: i64,
    pub name: String,
    pub balance: Option<i64>,
}

pub fn of(days: &Days, period: Period, to: Date) -> Ends {
    let Days { accounts, total } = days;
    let last_on = |series: &[DayBalance], day: Date| {
        series
            .iter()
            .take_while(|known| known.day <= day)
            .last()
            .map(|known| known.cents)
    };
    let weeks = week_ends(total)
        .into_iter()
        .filter(|end| end.day <= to)
        .collect();
    Ends {
        months: month_ends(period, to)
            .into_iter()
            .map(|end| last_on(total, end))
            .collect(),
        weeks,
        accounts: accounts
            .iter()
            .map(|account| AccountEnd {
                id: account.id,
                name: account.name.clone(),
                balance: last_on(&account.days, to),
            })
            .collect(),
    }
}

/// The balance on each Sunday and on the last day of `days`, which ends its week.
pub fn week_ends(days: &[DayBalance]) -> Vec<DayBalance> {
    days.iter()
        .enumerate()
        .filter(|(at, known)| known.day.weekday() == Weekday::Sunday || at + 1 == days.len())
        .map(|(_, point)| *point)
        .collect()
}

/// The last day of every month of the period whose first day is not after `to`.
fn month_ends(period: Period, to: Date) -> Vec<Date> {
    let mut ends = Vec::new();
    let mut first = period.first.first_of_month();
    while first <= to && first <= period.last {
        ends.push(first.last_of_month());
        let Ok(next) = first.checked_add(1.month()) else {
            break;
        };
        first = next;
    }
    ends
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn balance(day: Date, cents: i64) -> DayBalance {
        DayBalance { day, cents }
    }

    fn account(id: i64, name: &str, days: Vec<DayBalance>) -> super::super::steps::AccountDays {
        super::super::steps::AccountDays {
            id,
            name: name.into(),
            days,
        }
    }

    #[test]
    fn the_ends_are_the_last_balances_by_month_week_and_account_up_to_the_end_of_the_period() {
        let total = vec![
            balance(date(2026, 1, 30), 100),
            balance(date(2026, 2, 1), 200),
            balance(date(2026, 2, 8), 300),
            balance(date(2026, 2, 10), 400),
            balance(date(2026, 3, 15), 500),
            balance(date(2026, 3, 20), 600),
        ];
        let accounts = vec![
            account(
                1,
                "Girokonto",
                vec![
                    balance(date(2026, 2, 1), 150),
                    balance(date(2026, 3, 1), 250),
                ],
            ),
            account(2, "Tagesgeld", vec![balance(date(2026, 3, 16), 900)]),
        ];
        let period = Period {
            first: date(2026, 1, 1),
            last: date(2026, 4, 30),
        };
        let ends = of(&Days { accounts, total }, period, date(2026, 3, 15));
        assert_eq!(ends.months, vec![Some(100), Some(400), Some(600)]);
        assert_eq!(
            ends.weeks,
            vec![
                balance(date(2026, 2, 1), 200),
                balance(date(2026, 2, 8), 300),
                balance(date(2026, 3, 15), 500)
            ]
        );
        assert_eq!(
            ends.accounts,
            vec![
                AccountEnd {
                    id: 1,
                    name: "Girokonto".into(),
                    balance: Some(250)
                },
                AccountEnd {
                    id: 2,
                    name: "Tagesgeld".into(),
                    balance: None
                },
            ]
        );
    }

    #[test]
    fn the_last_day_of_the_days_ends_a_week_when_it_is_not_after_the_end() {
        let total = vec![
            balance(date(2026, 2, 9), 100),
            balance(date(2026, 2, 11), 200),
        ];
        let period = Period {
            first: date(2026, 2, 1),
            last: date(2026, 2, 28),
        };
        assert_eq!(
            week_ends(&total),
            vec![balance(date(2026, 2, 11), 200)],
            "a Monday is no end of a week, the last day is"
        );
        let ends = of(
            &Days {
                accounts: Vec::new(),
                total,
            },
            period,
            date(2026, 2, 20),
        );
        assert_eq!(ends.weeks, vec![balance(date(2026, 2, 11), 200)]);
        assert_eq!(ends.months, vec![Some(200)]);
    }
}
