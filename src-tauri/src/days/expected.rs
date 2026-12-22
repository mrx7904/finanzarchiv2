//! The days ahead: the payments the runs make expected, what a week costs beside them, and the balance that follows as
//! a span from low to high.

use std::collections::{BTreeMap, HashSet};

use jiff::civil::Date;
use rusqlite::{Connection, params};

use super::purses::{PurseRun, Purses};
use super::{Everyday, ExpectedDay, ExpectedPayment, plus_days};
use crate::evaluations::{Side, side_of};
use crate::recurring::Rhythm;

/// The weeks the everyday spending is taken from, a quarter of a year.
const EVERYDAY_WEEKS: i64 = 13;
/// Fewer weeks of bookings say nothing of a usual week.
const MIN_EVERYDAY_WEEKS: i64 = 4;
/// No run is followed further, whatever its rhythm and the days asked for.
const MAX_PAYMENTS_OF_A_RUN: i64 = 400;
const SALARY_WITHIN_DAYS: i64 = 400;

pub(super) type Payments = BTreeMap<Date, Vec<ExpectedPayment>>;

/// The payments of the running runs up to `to`, included, each on the days its rhythm gives and none before the day
/// its account is known to.
pub(super) fn expected_payments(runs: &[PurseRun], to: Date) -> Payments {
    let mut out = Payments::new();
    for one in runs.iter().filter(|one| !one.run.ended) {
        let Some(first) = one.run.next else {
            continue;
        };
        let mut next = first;
        let mut times = 0;
        while next <= to && times < MAX_PAYMENTS_OF_A_RUN {
            if next >= one.from {
                out.entry(next).or_default().push(payment_on(one, next));
            }
            times += 1;
            // Counted from the first, so a short month does not move the day for good. Past the
            // end of the calendar the day stays, and the count of payments ends the run.
            next = first
                .checked_add(jiff::Span::new().months(one.run.rhythm.months() * times))
                .unwrap_or(next);
        }
    }
    out
}

/// A payment that has its day is expected on it: the day or two a weekend moves it would let a
/// whole salary swing through the span. Any other in the window of days its run kept, and never
/// before its account is known to, where it would be booked already.
fn payment_on(one: &PurseRun, day: Date) -> ExpectedPayment {
    let run = &one.run;
    let exact = run.exact();
    let (earliest, latest) = if exact {
        (day, day)
    } else {
        (
            plus_days(day, -run.early).max(one.from),
            plus_days(day, run.late),
        )
    };
    ExpectedPayment {
        party: (!one.moved).then_some(run.party),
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

/// The days the next salaries are expected, the nearest first. The salary is the largest income that comes every month,
/// a refund of every summer is none.
pub(super) fn next_salaries(runs: &[PurseRun], today: Date) -> Vec<Date> {
    let Some(salary) = runs
        .iter()
        .filter(|one| one.run.incoming && !one.run.ended)
        .max_by_key(|one| (one.run.rhythm == Rhythm::Monthly, one.run.cents.abs()))
    else {
        return Vec::new();
    };
    expected_payments(
        std::slice::from_ref(salary),
        plus_days(today, SALARY_WITHIN_DAYS),
    )
    .into_keys()
    .filter(|day| *day > today)
    .collect()
}

/// The everyday spending of a week of an account: what was spent in each of the last weeks up to `known` beside the
/// recurring payments and the moves between own accounts. The quarters of the weeks, so one large purchase moves
/// nothing. `None` with too few weeks of bookings.
pub(super) fn everyday(
    conn: &Connection,
    account: i64,
    known: Date,
    recurring_bookings: &HashSet<i64>,
) -> rusqlite::Result<Option<Everyday>> {
    let first: Option<String> = conn.query_row(
        "SELECT min(day) FROM bookings WHERE replaced_by IS NULL AND account_id = ?1",
        [account],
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
    let mut statement = conn.prepare(
        "SELECT b.id, b.day, b.amount_cents, c.direction
         FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
         WHERE b.replaced_by IS NULL AND b.account_id = ?1 AND b.day >= ?2 AND b.day <= ?3
           AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)",
    )?;
    let mut rows = statement.query(params![
        account,
        plus_days(known, 1 - weeks * 7).to_string(),
        known.to_string()
    ])?;
    while let Some(row) = rows.next()? {
        let direction: Option<String> = row.get(3)?;
        let (side, amount) = side_of(row.get(2)?, direction.as_deref());
        if side != Side::Spending || recurring_bookings.contains(&row.get(0)?) {
            continue;
        }
        // A booking whose day is none, or lies outside the weeks, is of no week.
        let Ok(day) = row.get::<_, String>(1)?.parse::<Date>() else {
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

/// The everyday spending up to the end of `day`, each account from its own last known day. The share of the week by the
/// days passed, so no cent drifts over the weeks.
fn spent_until(purses: &Purses, day: Date, of_week: fn(Everyday) -> i64) -> i64 {
    purses
        .purses
        .iter()
        .filter_map(|purse| {
            let passed = i64::from((day - purse.known).get_days()).max(0);
            purse.everyday.map(|week| of_week(week) * passed / 7)
        })
        .sum()
}

/// What goes out up to `end`: the payments and the moves out, and the everyday spending.
pub(super) fn out_until(purses: &Purses, end: Date, payments: &Payments) -> i64 {
    let paid: i64 = payments
        .range(..=end)
        .flat_map(|(_, of_day)| of_day)
        .filter(|payment| !payment.incoming)
        .map(|payment| payment.cents)
        .sum();
    spent_until(purses, end, |week| week.usual) - paid
}

/// The balance expected at the end of each day up to `last`, with its span: from the first day a payment is expected on
/// or today, whichever is earlier, so a payment due after the last statement is not lost.
pub(super) fn forecast(
    purses: &Purses,
    (today, last): (Date, Date),
    payments: &Payments,
) -> Vec<ExpectedDay> {
    let mut low_on: BTreeMap<Date, i64> = BTreeMap::new();
    let mut high_on: BTreeMap<Date, i64> = BTreeMap::new();
    for (day, payment) in payments
        .iter()
        .flat_map(|(day, of_day)| of_day.iter().map(move |one| (*day, one)))
    {
        // Money that may come early is not available early: at best it comes on its day.
        let (worst, best) = if payment.incoming {
            (payment.latest, day)
        } else {
            (payment.earliest, payment.latest)
        };
        *low_on.entry(worst).or_default() += payment.least;
        *high_on.entry(best).or_default() += payment.most;
    }
    // A window may open before the day its payment is most likely on.
    let first = low_on
        .keys()
        .chain(high_on.keys())
        .chain(payments.keys())
        .copied()
        .fold(today, Date::min);
    let (mut paid, mut low, mut high) = (0, 0, 0);
    let mut out = Vec::new();
    let mut day = first;
    while day <= last {
        let on_day = payments.get(&day).cloned().unwrap_or_default();
        paid += on_day.iter().map(|payment| payment.cents).sum::<i64>();
        low += low_on.get(&day).copied().unwrap_or(0);
        high += high_on.get(&day).copied().unwrap_or(0);
        out.push(ExpectedDay {
            day,
            payments: on_day,
            balance: purses.balance + paid - spent_until(purses, day, |week| week.usual),
            low: purses.balance + low - spent_until(purses, day, |week| week.dear),
            high: purses.balance + high - spent_until(purses, day, |week| week.thrifty),
        });
        // The last day of the calendar has none after it.
        let next = plus_days(day, 1);
        if next == day {
            break;
        }
        day = next;
    }
    out
}
