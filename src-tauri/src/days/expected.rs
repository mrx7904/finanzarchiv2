//! The days ahead: the payments the recurring runs make expected, what a week costs beside them,
//! and the balance that follows as a span from low to high.

use std::collections::{BTreeMap, HashSet};

use jiff::civil::Date;
use rusqlite::Connection;

use super::booked::bookings_between;
use super::{Everyday, ExpectedDay, ExpectedPayment, UntilSalary, plus_days};
use crate::evaluations::{Side, side_of};
use crate::recurring::{Recurring, Rhythm};

/// The weeks the everyday spending is taken from, a quarter of a year.
const EVERYDAY_WEEKS: i64 = 13;
/// Fewer weeks of bookings say nothing of a usual week.
const MIN_EVERYDAY_WEEKS: i64 = 4;
/// No run is followed further, whatever its rhythm and the days asked for.
const MAX_PAYMENTS_OF_A_RUN: i64 = 400;
const SALARY_WITHIN_DAYS: i64 = 400;

/// The payments of the running recurring runs between two days, both included, each on the days its rhythm gives.
pub(super) fn expected_payments(
    runs: &[Recurring],
    from: Date,
    to: Date,
) -> BTreeMap<Date, Vec<ExpectedPayment>> {
    let mut out: BTreeMap<Date, Vec<ExpectedPayment>> = BTreeMap::new();
    for run in runs.iter().filter(|run| !run.ended) {
        let Some(first) = run.next else {
            continue;
        };
        let mut next = first;
        let mut times = 0;
        while next <= to && times < MAX_PAYMENTS_OF_A_RUN {
            if next >= from {
                out.entry(next)
                    .or_default()
                    .push(payment_on(run, next, from));
            }
            times += 1;
            // Counted from the first, so a short month does not move the day for good. Past the
            // end of the calendar the day stays, and the count of payments ends the run.
            next = first
                .checked_add(jiff::Span::new().months(run.rhythm.months() * times))
                .unwrap_or(next);
        }
    }
    out
}

/// A payment that has its day is expected on it: the day or two a weekend moves it would let a
/// whole salary swing through the span. Any other in the window of days its run kept, and never
/// before `from`, where it would be booked already.
fn payment_on(run: &Recurring, day: Date, from: Date) -> ExpectedPayment {
    let exact = run.exact();
    let (earliest, latest) = if exact {
        (day, day)
    } else {
        (
            plus_days(day, -run.early).max(from),
            plus_days(day, run.late),
        )
    };
    ExpectedPayment {
        party: run.party,
        name: run.name.clone(),
        cents: run.cents,
        incoming: run.incoming,
        earliest,
        latest,
        exact,
        least: run.least,
        most: run.most,
    }
}

/// The day the next salary is expected. The salary is the largest income that comes every month,
/// a refund of every summer is none.
pub(super) fn next_salary(runs: &[Recurring], today: Date) -> Option<Date> {
    let salary = runs
        .iter()
        .filter(|run| run.incoming && !run.ended)
        .max_by_key(|run| (run.rhythm == Rhythm::Monthly, run.cents.abs()))?;
    expected_payments(
        std::slice::from_ref(salary),
        plus_days(today, 1),
        plus_days(today, SALARY_WITHIN_DAYS),
    )
    .into_keys()
    .next()
}

/// The everyday spending of a week: what was spent in each of the last weeks up to `known` beside the recurring
/// payments and the moves between own accounts. The quarters of the weeks, so one large purchase moves nothing.
/// `None` with too few weeks of bookings.
pub(super) fn everyday(
    conn: &Connection,
    known: Date,
    recurring_bookings: &HashSet<i64>,
) -> rusqlite::Result<Option<Everyday>> {
    let first: Option<String> = conn.query_row(
        "SELECT min(day) FROM bookings WHERE replaced_by IS NULL",
        [],
        |row| row.get(0),
    )?;
    // A first day that is none is no first day.
    let Some(first) = first.and_then(|day| day.parse::<Date>().ok()) else {
        return Ok(None);
    };
    let weeks = (i64::from((known - first).get_days()) / 7).min(EVERYDAY_WEEKS);
    if weeks < MIN_EVERYDAY_WEEKS {
        return Ok(None);
    }
    // The count of weeks is at least the fewest and at most a quarter of a year, so it fits.
    let mut spent = vec![0_i64; usize::try_from(weeks).unwrap_or(0)];
    for booking in bookings_between(conn, plus_days(known, 1 - weeks * 7), known)? {
        let (side, amount) = side_of(booking.cents, booking.direction.as_deref());
        if booking.moved || side != Side::Spending || recurring_bookings.contains(&booking.id) {
            continue;
        }
        // A booking whose day is none, or lies outside the weeks, is of no week.
        let Ok(day) = booking.day.parse::<Date>() else {
            continue;
        };
        let week = usize::try_from(i64::from((known - day).get_days()) / 7).unwrap_or(usize::MAX);
        if let Some(sum) = spent.get_mut(week) {
            *sum += amount;
        }
    }
    // A week of refunds costs nothing, it does not earn.
    let mut spent: Vec<i64> = spent.into_iter().map(|sum| sum.max(0)).collect();
    spent.sort_unstable();
    let quarter = |share: usize| spent.get(spent.len() * share / 4).copied().unwrap_or(0);
    Ok(Some(Everyday {
        thrifty: quarter(1),
        usual: quarter(2),
        dear: quarter(3),
    }))
}

/// What a forecast starts from: the balance at the end of the last day the statements reach, and
/// what a week costs beside the recurring payments.
pub(super) struct Outlook {
    pub(super) balance: i64,
    pub(super) known: Date,
    pub(super) everyday: Option<Everyday>,
}

impl Outlook {
    /// The balance expected at the end of each day after `known` up to `to`, with its span.
    pub(super) fn forecast(
        &self,
        to: Date,
        payments: &BTreeMap<Date, Vec<ExpectedPayment>>,
    ) -> Vec<ExpectedDay> {
        let mut low_on: BTreeMap<Date, i64> = BTreeMap::new();
        let mut high_on: BTreeMap<Date, i64> = BTreeMap::new();
        for payment in payments.values().flatten() {
            let (worst, best) = if payment.incoming {
                (payment.latest, payment.earliest)
            } else {
                (payment.earliest, payment.latest)
            };
            *low_on.entry(worst).or_default() += payment.least;
            *high_on.entry(best).or_default() += payment.most;
        }
        let week = self.everyday.unwrap_or(Everyday {
            thrifty: 0,
            usual: 0,
            dear: 0,
        });
        let (mut paid, mut low, mut high) = (0, 0, 0);
        let mut out = Vec::new();
        let mut day = plus_days(self.known, 1);
        let mut passed = 1;
        while day <= to {
            let on_day = payments.get(&day).cloned().unwrap_or_default();
            paid += on_day.iter().map(|payment| payment.cents).sum::<i64>();
            low += low_on.get(&day).copied().unwrap_or(0);
            high += high_on.get(&day).copied().unwrap_or(0);
            // The share of the week by the days passed, so no cent drifts over the weeks.
            out.push(ExpectedDay {
                day,
                payments: on_day,
                balance: self.balance + paid - week.usual * passed / 7,
                low: self.balance + low - week.dear * passed / 7,
                high: self.balance + high - week.thrifty * passed / 7,
            });
            day = plus_days(day, 1);
            passed += 1;
        }
        out
    }

    /// What goes out up to `end`, the day before the next salary, and the lowest balance on the
    /// way with its day.
    pub(super) fn until_salary(&self, forecast: &[ExpectedDay], end: Date) -> UntilSalary {
        let until = || forecast.iter().filter(|day| day.day <= end);
        let recurring_out: i64 = until()
            .flat_map(|day| &day.payments)
            .filter(|payment| !payment.incoming)
            .map(|payment| payment.cents)
            .sum();
        let days_until = i64::from((end - self.known).get_days()).max(0);
        let mut lowest = UntilSalary {
            out: self.everyday.map_or(0, |week| week.usual * days_until / 7) - recurring_out,
            lowest: self.balance,
            lowest_day: self.known,
        };
        for day in until() {
            if day.balance < lowest.lowest {
                lowest.lowest = day.balance;
                lowest.lowest_day = day.day;
            }
        }
        lowest
    }
}
