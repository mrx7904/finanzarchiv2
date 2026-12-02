//! The days around today on one line of time for Start (#89, FA-43): for the days back, what was booked (the balance of
//! all accounts at the end of each day, the bookings that are income or a recurring payment, the documents on the day
//! they came with one line of what the archive did, the spending by category), and from the day after the last known
//! day on what is expected, in types of their own (#172): the recurring payments of #34, each in the window of days
//! its run kept, the everyday spending of a usual week, and the balance that follows as a span from low to high. A
//! payslip that is due is awaited in its window. Nothing expected is stored or enters an evaluation, a sum of
//! "Umsätze" or the chat.

use std::collections::{BTreeMap, HashSet};

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, params};

use crate::balances;
use crate::evaluations::{Side, side_of};
use crate::recurring::{self, Recurring, Rhythm};
use crate::salary;

/// A chart has six grays (#84): the five categories spent on most in the days shown and the rest.
const GROUPS: usize = 6;
/// The weeks the everyday spending is taken from, a quarter of a year, and the fewest that say anything.
const EVERYDAY_WEEKS: i64 = 13;
const EVERYDAY_LEAST: i64 = 4;
/// A document whose own day lies further before the day it came is of the past, not of these days: a payslip of last
/// year read today stood on today (#172).
const OF_THESE_DAYS: i64 = 62;
/// A payslip comes within these days around the days the last ones were paid on.
const PAYSLIP_AROUND: i64 = 3;
/// How many months back a payslip that never came is still awaited.
const AWAITED_BACK: i32 = 2;

/// A booking of a day that Start names: money in, or a payment of a recurring run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub booking: i64,
    pub name: String,
    pub cents: i64,
    pub recurring: bool,
}

/// A document on the day it came, its state and what the archive did with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameIn {
    pub document: i64,
    pub name: String,
    /// "filed", "waiting", "open" or another state of the intake.
    pub state: String,
    pub line: String,
}

/// A day that is past or today: what was booked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookedDay {
    pub day: Date,
    /// The balance of all accounts at the end of the day, none before the first opening.
    pub balance: Option<i64>,
    pub booked: Vec<Booked>,
    pub documents: Vec<CameIn>,
    /// Spending per group, in the order of `StartDays::groups`.
    pub spending: Vec<i64>,
}

/// A payment a recurring run makes expected. Never a booking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedPayment {
    /// The party of the run, which the window opens with its recurring payment.
    pub party: i64,
    pub name: String,
    pub cents: i64,
    pub incoming: bool,
    /// The window of days the run kept so far; one day says little for a bill that wanders (#172).
    pub earliest: Date,
    pub latest: Date,
    /// A subscription has its day: the window is no wider than a weekend moves a debit.
    pub exact: bool,
    /// The smallest and the largest of the run's last amounts, as booked.
    pub least: i64,
    pub most: i64,
}

/// A day after the last known one: the payments most likely on it, and the balance expected at its end with the span
/// it lies in. Low takes what goes out at its earliest and largest, what comes in at its latest and smallest, and a
/// dear week; high the other way round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedDay {
    pub day: Date,
    pub payments: Vec<ExpectedPayment>,
    pub balance: i64,
    pub low: i64,
    pub high: i64,
}

/// What a week costs beside the recurring payments, from the weeks before the last known day: a thrifty week (the
/// lower quarter), a usual one (the median) and a dear one (the upper quarter), in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Everyday {
    pub thrifty: i64,
    pub usual: i64,
    pub dear: i64,
}

/// A document that is due and not here yet: a payslip in the window around its salary. Never a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Awaited {
    pub name: String,
    pub earliest: Date,
    pub latest: Date,
}

/// A group of the lane of spending: one category, or the rest (`id` None and `rest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: Option<i64>,
    pub name: String,
    pub rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartDays {
    pub today: Date,
    /// The balance at the end of today as booked, none without an opening.
    pub balance: Option<i64>,
    pub groups: Vec<Group>,
    /// From `back` days before today to today.
    pub booked: Vec<BookedDay>,
    /// The last day the statements reach (`recurring::known_until`): up to it the balance is booked.
    pub known: Date,
    /// From the day after the last known day, or the first day shown, to `ahead` days after today.
    pub expected: Vec<ExpectedDay>,
    /// None with less than four weeks of bookings.
    pub everyday: Option<Everyday>,
    /// The payslips that are due, those whose window touches the days shown.
    pub awaited: Vec<Awaited>,
    /// The day the next salary is expected: the first payment ahead of the largest recurring income.
    pub next_salary: Option<Date>,
    /// Until the next salary, whatever the width of the line (#133): what the recurring payments and
    /// the everyday spending take out, and the lowest balance expected with its day. Reckoned from the day after the last known
    /// day, so a payment due since the last statement is not lost; none without a balance.
    pub until_salary: Option<UntilSalary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntilSalary {
    pub out: i64,
    pub lowest: i64,
    pub lowest_day: Date,
}

fn day_after(day: Date, days: i64) -> Date {
    day.checked_add(days.days()).unwrap_or(day)
}

/// The payments of the running recurring runs between two days, both included, each on the days its rhythm gives.
pub fn expected_payments(
    runs: &[Recurring],
    from: Date,
    to: Date,
) -> BTreeMap<Date, Vec<ExpectedPayment>> {
    let mut out: BTreeMap<Date, Vec<ExpectedPayment>> = BTreeMap::new();
    for run in runs.iter().filter(|run| !run.ended) {
        let Some(mut next) = run.next else {
            continue;
        };
        let exact = run.exact();
        let mut times = 0;
        while next <= to && times < 400 {
            if next >= from {
                out.entry(next).or_default().push(ExpectedPayment {
                    party: run.party,
                    name: run.name.clone(),
                    cents: run.cents,
                    incoming: run.incoming,
                    // A payment that has its day is expected on it: the day or two a weekend moves it would
                    // let a whole salary swing through the span. Before `from` it would be booked already.
                    earliest: if exact {
                        next
                    } else {
                        day_after(next, -run.early).max(from)
                    },
                    latest: if exact {
                        next
                    } else {
                        day_after(next, run.late)
                    },
                    exact,
                    least: run.least,
                    most: run.most,
                });
            }
            times += 1;
            next = run.next.map_or(next, |first| {
                first
                    .checked_add(jiff::Span::new().months(run.rhythm.months() * times))
                    .unwrap_or(next)
            });
        }
    }
    out
}

/// One line of what the archive did with a document, from its state and whether a booking paid it.
fn what_was_done(state: &str, paid: Option<&str>) -> String {
    match (state, paid) {
        ("filed", Some(day)) => format!(
            "abgelegt, bezahlt am {}",
            day.split('-').rev().collect::<Vec<_>>().join(".")
        ),
        ("filed", None) => "abgelegt".to_owned(),
        ("waiting", _) => "wartet auf Prüfung".to_owned(),
        ("failed", _) => "konnte nicht gelesen werden".to_owned(),
        _ => "wird gelesen".to_owned(),
    }
}

/// A booking as the days read it: id, day, cents, party, other side, category, its direction and name, and whether it is a move.
type BookingOfDay = (
    i64,
    String,
    i64,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
    bool,
);

fn bookings_between(
    conn: &Connection,
    from: Date,
    to: Date,
) -> rusqlite::Result<Vec<BookingOfDay>> {
    conn.prepare(
        "SELECT b.id, b.day, b.amount_cents, p.name, b.other_side, iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)), c.direction, c.name,
            EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
         FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
         WHERE b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2 ORDER BY b.day, b.id",
    )?
    .query_map(params![from.to_string(), to.to_string()], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?))
    })?
    .collect()
}

/// The everyday spending of a week: what was spent in each of the last weeks up to `known` beside the recurring
/// payments and the moves between own accounts. The quarters of the weeks, so one large purchase moves nothing.
fn everyday(
    conn: &Connection,
    known: Date,
    recurring_bookings: &HashSet<i64>,
) -> rusqlite::Result<Option<Everyday>> {
    let first: Option<String> = conn.query_row(
        "SELECT min(day) FROM bookings WHERE replaced_by IS NULL",
        [],
        |row| row.get(0),
    )?;
    let Some(first) = first.and_then(|day| day.parse::<Date>().ok()) else {
        return Ok(None);
    };
    let weeks = (i64::from((known - first).get_days()) / 7).min(EVERYDAY_WEEKS);
    if weeks < EVERYDAY_LEAST {
        return Ok(None);
    }
    let mut spent = vec![0_i64; usize::try_from(weeks).unwrap_or(0)];
    for (id, day, cents, _, _, _, direction, _, moved) in
        bookings_between(conn, day_after(known, 1 - weeks * 7), known)?
    {
        let (side, amount) = side_of(cents, direction.as_deref());
        if moved || side != Side::Spending || recurring_bookings.contains(&id) {
            continue;
        }
        let Ok(day) = day.parse::<Date>() else {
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
    let at = |share: usize| spent.get(spent.len() * share / 4).copied().unwrap_or(0);
    Ok(Some(Everyday {
        thrifty: at(1),
        usual: at(2),
        dear: at(3),
    }))
}

/// The balance expected at the end of each day after `known` up to `to`, with its span.
fn forecast(
    balance: i64,
    known: Date,
    to: Date,
    payments: &BTreeMap<Date, Vec<ExpectedPayment>>,
    everyday: Option<Everyday>,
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
    let week = everyday.unwrap_or(Everyday {
        thrifty: 0,
        usual: 0,
        dear: 0,
    });
    let (mut paid, mut low, mut high) = (0, 0, 0);
    let mut out = Vec::new();
    let mut day = day_after(known, 1);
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
            balance: balance + paid - week.usual * passed / 7,
            low: balance + low - week.dear * passed / 7,
            high: balance + high - week.thrifty * passed / 7,
        });
        day = day_after(day, 1);
        passed += 1;
    }
    out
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

/// The payslips that are due (#172): of every month after the last filed one, no further back than `AWAITED_BACK`
/// months, in the window of the days the last payslips were paid on, read from the bookings linked to them, else
/// around the end of its month. Only an archive whose payslips are current awaits the next, and one without a filed
/// payslip awaits none: it does not know the owner files them.
fn awaited_payslips(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Awaited>> {
    let months = salary::months(conn)?;
    let index = |month: &salary::Month| month.year * 12 + i32::from(month.month) - 1;
    let now = month_index(today);
    let Some(last) = months
        .last()
        .map(index)
        .filter(|last| *last >= now - AWAITED_BACK)
    else {
        return Ok(Vec::new());
    };
    // When the last payslips were paid: how many months after their own, and on which day of the month.
    let mut paid: Vec<(i32, i8)> = Vec::new();
    for month in months
        .iter()
        .rev()
        .filter(|month| !month.bookings.is_empty())
        .take(6)
    {
        let Some(booking) = month.bookings.first() else {
            continue;
        };
        let day: String = conn.query_row(
            "SELECT day FROM bookings WHERE id = ?1",
            params![booking],
            |row| row.get(0),
        )?;
        if let Ok(day) = day.parse::<Date>() {
            paid.push((month_index(day) - index(month), day.day()));
        }
    }
    let mut counts: BTreeMap<i32, usize> = BTreeMap::new();
    for (after, _) in &paid {
        *counts.entry(*after).or_default() += 1;
    }
    let after = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map_or(0, |(months, _)| months);
    let days = || {
        paid.iter()
            .filter(|(months, _)| *months == after)
            .map(|(_, day)| *day)
    };
    let mut awaited = Vec::new();
    for period in (last + 1).max(now - AWAITED_BACK)..=now + 2 {
        let Some(month) = month_at(period) else {
            continue;
        };
        let on = |pays: Date, day: i8| {
            Date::new(pays.year(), pays.month(), day.min(pays.days_in_month())).ok()
        };
        let window = match (days().min(), days().max(), month_at(period + after)) {
            (Some(early), Some(late), Some(pays)) => {
                on(pays, early).zip(on(pays, late)).map(|(early, late)| {
                    (
                        day_after(early, -PAYSLIP_AROUND),
                        day_after(late, PAYSLIP_AROUND),
                    )
                })
            }
            _ => Some((day_after(month, 24), day_after(month.last_of_month(), 10))),
        };
        if let Some((earliest, latest)) = window {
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

/// The days of Start as of `today`, `back` days back and `ahead` days ahead.
pub fn days(conn: &Connection, today: Date, back: u32, ahead: u32) -> rusqlite::Result<StartDays> {
    let first = day_after(today, -i64::from(back));
    let last = day_after(today, i64::from(ahead));
    let (_, series) = balances::all(conn)?;
    let balance_on = |day: Date| -> Option<i64> {
        let at = series.partition_point(|(known, _)| *known <= day);
        at.checked_sub(1).map(|at| series[at].1.value())
    };
    let runs = recurring::found(conn, today)?;
    let recurring_bookings: HashSet<i64> = runs
        .iter()
        .flat_map(|run| run.bookings.iter().copied())
        .collect();

    // The bookings of the days back: money in and the payments of recurring runs are named, all count in the spending.
    let rows = bookings_between(conn, first, today)?;
    let mut spent_by_category: BTreeMap<Option<i64>, (Option<String>, i64)> = BTreeMap::new();
    for (_, _, cents, _, _, category, direction, name, moved) in &rows {
        let (side, amount) = side_of(*cents, direction.as_deref());
        if !moved && side == Side::Spending {
            spent_by_category
                .entry(*category)
                .or_insert_with(|| (name.clone(), 0))
                .1 += amount;
        }
    }
    let mut ranked: Vec<(Option<i64>, Option<String>, i64)> = spent_by_category
        .into_iter()
        .map(|(id, (name, cents))| (id, name, cents))
        .collect();
    ranked.sort_by(|a, b| a.0.is_none().cmp(&b.0.is_none()).then(b.2.cmp(&a.2)));
    let mut groups: Vec<Group> = ranked
        .iter()
        .filter(|(id, _, cents)| id.is_some() && *cents > 0)
        .take(GROUPS - 1)
        .map(|(id, name, _)| Group {
            id: *id,
            name: name.clone().unwrap_or_default(),
            rest: false,
        })
        .collect();
    // A rest group whenever a spending falls outside the named ones, also of a category that nets to zero (#135).
    if ranked
        .iter()
        .any(|(id, _, _)| !groups.iter().any(|group| group.id == *id))
    {
        groups.push(Group {
            id: None,
            name: "Übrige".to_owned(),
            rest: true,
        });
    }
    let group_of = |category: Option<i64>| {
        groups
            .iter()
            .position(|group| !group.rest && category.is_some() && group.id == category)
            .unwrap_or(groups.len().saturating_sub(1))
    };

    // The documents on the day they came, those of these days: one whose own day (its date, the end of its month or of
    // the days a statement covers) lies long before came with an import of the past and is no news of the day (#172).
    let documents: Vec<(i64, String, String, String, Option<String>)> = conn
        .prepare(
            "SELECT d.id, coalesce(d.name, d.original_name), d.state, substr(d.imported_at, 1, 10),
                (SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = d.id AND l.undone_at IS NULL),
                (SELECT max(iif(v.field = 'period', v.value || '-28', v.value)) FROM field_values v WHERE v.document_id = d.id AND v.field IN ('invoice_date', 'date', 'period', 'period_to'))
             FROM documents d WHERE substr(d.imported_at, 1, 10) >= ?1 AND substr(d.imported_at, 1, 10) <= ?2 ORDER BY d.imported_at, d.id",
        )?
        .query_map(params![first.to_string(), today.to_string()], |row| {
            Ok(((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, String>(3)?, row.get(4)?), row.get::<_, Option<String>>(5)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(row, own)| {
            let days = own
                .as_deref()
                .and_then(|own| own.parse::<Date>().ok())
                .zip(row.3.parse::<Date>().ok())
                .map(|(own, came)| i64::from((came - own).get_days()));
            days.is_none_or(|days| days <= OF_THESE_DAYS)
        })
        .map(|(row, _)| row)
        .collect();

    let mut booked = Vec::new();
    let mut day = first;
    while day <= today {
        let iso = day.to_string();
        let mut spending = vec![0; groups.len()];
        let mut named = Vec::new();
        for (id, _, cents, party, other, category, direction, _, moved) in
            rows.iter().filter(|row| row.1 == iso)
        {
            if *moved {
                continue;
            }
            let (side, amount) = side_of(*cents, direction.as_deref());
            if side == Side::Spending
                && let Some(part) = spending.get_mut(group_of(*category))
            {
                *part += amount;
            }
            let recurring = recurring_bookings.contains(id);
            if *cents > 0 || recurring {
                named.push(Booked {
                    booking: *id,
                    name: party
                        .clone()
                        .or_else(|| other.clone())
                        .unwrap_or_else(|| "Buchung".to_owned()),
                    cents: *cents,
                    recurring,
                });
            }
        }
        let came = documents
            .iter()
            .filter(|row| row.3 == iso)
            .map(|(id, name, state, _, paid)| CameIn {
                document: *id,
                name: name.clone(),
                state: state.clone(),
                line: what_was_done(state, paid.as_deref()),
            })
            .collect();
        booked.push(BookedDay {
            day,
            balance: balance_on(day),
            booked: named,
            documents: came,
            spending,
        });
        day = day_after(day, 1);
    }

    // What is expected, from the day after the last known day: a payment due since the last statement is not lost
    // and the days since are no booked balance (#133, #172).
    let balance = balance_on(today);
    let known = recurring::known_until(conn, today)?;
    let tomorrow = day_after(today, 1);
    // The salary is the largest income that comes every month; a refund of every summer is none.
    let salary = runs
        .iter()
        .filter(|run| run.incoming && !run.ended)
        .max_by_key(|run| (run.rhythm == Rhythm::Monthly, run.cents.abs()));
    let next_salary = salary.and_then(|run| {
        expected_payments(std::slice::from_ref(run), tomorrow, day_after(today, 400))
            .into_keys()
            .next()
    });
    let everyday = everyday(conn, known, &recurring_bookings)?;
    let before_salary = next_salary.map(|salary| day_after(salary, -1));
    let reach = before_salary.map_or(last, |day| day.max(last));
    let payments = expected_payments(&runs, day_after(known, 1), reach);
    let all = forecast(balance.unwrap_or(0), known, reach, &payments, everyday);
    let until_salary = match (balance, before_salary) {
        (Some(balance), Some(end)) => {
            let until = || all.iter().filter(|day| day.day <= end);
            let recurring: i64 = until()
                .flat_map(|day| &day.payments)
                .filter(|payment| !payment.incoming)
                .map(|payment| payment.cents)
                .sum();
            let days = i64::from((end - known).get_days()).max(0);
            let lowest = until().fold((balance, known), |lowest, day| {
                if day.balance < lowest.0 {
                    (day.balance, day.day)
                } else {
                    lowest
                }
            });
            Some(UntilSalary {
                out: everyday.map_or(0, |week| week.usual * days / 7) - recurring,
                lowest: lowest.0,
                lowest_day: lowest.1,
            })
        }
        _ => None,
    };
    let awaited = awaited_payslips(conn, today)?
        .into_iter()
        .filter(|one| one.latest >= first && one.earliest <= last)
        .collect();
    let expected = all
        .into_iter()
        .filter(|day| day.day >= first && day.day <= last)
        .collect();
    Ok(StartDays {
        today,
        balance,
        groups,
        booked,
        known,
        expected,
        everyday,
        awaited,
        next_salary,
        until_salary,
    })
}

/// The owner's day: today in the time zone of the machine (#140). The day of UTC was yesterday
/// between midnight and one or two in the night, and on New Year's night the new year counted as over.
pub fn local_today() -> jiff::civil::Date {
    jiff::ZonedDateTime::now().date()
}

#[cfg(test)]
mod tests;
