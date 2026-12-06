//! The payslips that are due and not here yet.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, params};

use super::{Awaited, plus_days};
use crate::{recurring, salary};

/// A payslip comes within these days around the days the last ones were paid on.
const PAYSLIP_AROUND_DAYS: i64 = 3;
/// A payslip that never came is still awaited this many months back.
const AWAITED_BACK_MONTHS: i32 = 2;
const AWAITED_AHEAD_MONTHS: i32 = 2;
/// The payslips the usual day of pay is read from.
const LAST_PAYSLIPS: usize = 6;
/// Without a known day of pay a payslip is awaited from the 25th of its month to the 10th after it.
const FROM_DAYS_INTO_ITS_MONTH: i64 = 24;
const TO_DAYS_PAST_ITS_MONTH: i64 = 10;

/// The payslips that are due: of every month after the last filed one, no further back than
/// `AWAITED_BACK_MONTHS`, in the window of the days the last payslips were paid on, read from the
/// bookings linked to them, else around the end of its month. Only an archive whose payslips are
/// current awaits the next, and one without a filed payslip awaits none: it does not know the
/// owner files them.
pub(super) fn awaited_payslips(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Awaited>> {
    let months = salary::months(conn)?;
    let now = month_index(today);
    let Some(last) = months
        .last()
        .map(index_of)
        .filter(|last| *last >= now - AWAITED_BACK_MONTHS)
    else {
        return Ok(Vec::new());
    };
    let paydays = usual_paydays(conn, &months)?;
    let mut awaited = Vec::new();
    for period in (last + 1).max(now - AWAITED_BACK_MONTHS)..=now + AWAITED_AHEAD_MONTHS {
        let Some(month) = month_at(period) else {
            continue;
        };
        if let Some((earliest, latest)) = window(month, period, paydays.as_ref()) {
            awaited.push(Awaited {
                name: format!(
                    "Gehaltsabrechnung {}",
                    recurring::MONTHS[usize::from(month.month().unsigned_abs()) - 1]
                ),
                earliest,
                latest,
            });
        }
    }
    Ok(awaited)
}

/// When the last payslips were paid: how many months after their own, and between which days of
/// the month.
struct Paydays {
    months_after: i32,
    earliest: i8,
    latest: i8,
}

/// `None` when no payslip has a booking that paid it.
fn usual_paydays(conn: &Connection, months: &[salary::Month]) -> rusqlite::Result<Option<Paydays>> {
    struct Paid {
        months_after: i32,
        day_of_month: i8,
    }
    let mut paid: Vec<Paid> = Vec::new();
    for month in months
        .iter()
        .rev()
        .filter(|month| !month.bookings.is_empty())
        .take(LAST_PAYSLIPS)
    {
        let Some(booking) = month.bookings.first() else {
            continue;
        };
        let day: String = conn.query_row(
            "SELECT day FROM bookings WHERE id = ?1",
            params![booking],
            |row| row.get(0),
        )?;
        // A stored day that is none tells no day of pay.
        if let Ok(day) = day.parse::<Date>() {
            paid.push(Paid {
                months_after: month_index(day) - index_of(month),
                day_of_month: day.day(),
            });
        }
    }
    let mut counts: BTreeMap<i32, usize> = BTreeMap::new();
    for one in &paid {
        *counts.entry(one.months_after).or_default() += 1;
    }
    let Some((months_after, _)) = counts.into_iter().max_by_key(|(_, count)| *count) else {
        return Ok(None);
    };
    let days = || {
        paid.iter()
            .filter(|one| one.months_after == months_after)
            .map(|one| one.day_of_month)
    };
    Ok(days()
        .min()
        .zip(days().max())
        .map(|(earliest, latest)| Paydays {
            months_after,
            earliest,
            latest,
        }))
}

/// The days the payslip of a month is awaited in. `None` when the usual day is no day of the
/// month it would be paid in.
fn window(month: Date, period: i32, paydays: Option<&Paydays>) -> Option<(Date, Date)> {
    let known = paydays
        .and_then(|usual| month_at(period + usual.months_after).map(|paid_in| (usual, paid_in)));
    let Some((usual, paid_in)) = known else {
        return Some((
            plus_days(month, FROM_DAYS_INTO_ITS_MONTH),
            plus_days(month.last_of_month(), TO_DAYS_PAST_ITS_MONTH),
        ));
    };
    let on = |day: i8| {
        Date::new(
            paid_in.year(),
            paid_in.month(),
            day.min(paid_in.days_in_month()),
        )
        .ok()
    };
    on(usual.earliest)
        .zip(on(usual.latest))
        .map(|(early, late)| {
            (
                plus_days(early, -PAYSLIP_AROUND_DAYS),
                plus_days(late, PAYSLIP_AROUND_DAYS),
            )
        })
}

/// The month a count of months names: years times twelve plus the month from zero.
fn month_at(index: i32) -> Option<Date> {
    Date::new(
        i16::try_from(index.div_euclid(12)).ok()?,
        i8::try_from(index.rem_euclid(12) + 1).ok()?,
        1,
    )
    .ok()
}

fn month_index(day: Date) -> i32 {
    i32::from(day.year()) * 12 + i32::from(day.month()) - 1
}

fn index_of(month: &salary::Month) -> i32 {
    month.year * 12 + i32::from(month.month) - 1
}
