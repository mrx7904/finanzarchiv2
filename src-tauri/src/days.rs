//! The days ahead for Start: what is available until the next salary. It counts the money of everyday life alone, the
//! current accounts and the cash (`purses`), and takes from it what goes out: the recurring payments and the regular
//! moves to other accounts, each in the window of days its run kept, and the everyday spending of a usual week. A
//! payslip that is due is awaited in its window. Nothing expected is stored or enters an evaluation, a sum of
//! "Umsätze" or the chat. Beside them the owner's day itself: today, the day of a stored moment, and a day as it is
//! written in German.

mod awaited;
mod expected;
mod purses;

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::Connection;
#[cfg(test)]
use rusqlite::params;

/// The days shown when no salary is known.
const DAYS_WITHOUT_SALARY: i64 = 30;
/// A way shorter than this says little: it goes on to the salary after the next.
const LEAST_DAYS_TO_SALARY: i32 = 10;

/// A payment a recurring run or a regular move makes expected. Never a booking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedPayment {
    /// The party of the run, none for a move to another own account, which `name` names then.
    pub party: Option<i64>,
    pub name: String,
    pub cents: i64,
    pub incoming: bool,
    /// The window of days the run kept so far. One day says little for a bill that wanders.
    pub earliest: Date,
    pub latest: Date,
    /// A subscription has its day: the window is no wider than a weekend moves a debit.
    pub exact: bool,
    /// The smallest and the largest of the run's last amounts, as booked.
    pub least: i64,
    pub most: i64,
}

/// A day ahead: the payments most likely on it, and the balance expected at its end with the span it lies in. Low
/// takes what goes out at its earliest and largest, what comes in at its latest and smallest, and a dear week; high
/// the other way round.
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

/// The way from today to the next salary, or the one after it where the next is near.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ahead {
    pub today: Date,
    /// What the current accounts and the cash hold, as booked up to `known`.
    pub balance: i64,
    /// The last day a statement or a booking of them reaches.
    pub known: Date,
    /// The days a salary is expected on among `days`: the next one, and the one after it where the next is near.
    pub salaries: Vec<Date>,
    /// What goes out after the last known day and before the next salary: payments, moves and the everyday spending.
    pub out: i64,
    /// The day of the lowest balance expected from today to the day before the next salary, the first of equals: what is
    /// available until then is its balance.
    pub lowest: ExpectedDay,
    /// Expected after the last known day and before today: likely booked already, the statement is not here yet.
    pub due: Vec<ExpectedDay>,
    /// From today to the last of `salaries`, or `DAYS_WITHOUT_SALARY` days.
    pub days: Vec<ExpectedDay>,
    /// The payslips that are due, those whose window touches the days shown.
    pub awaited: Vec<Awaited>,
}

/// The days ahead as of `today`. `None` without a balance of a current account or of cash.
pub fn ahead(conn: &Connection, today: Date) -> rusqlite::Result<Option<Ahead>> {
    let Some(purses) = purses::Purses::read(conn, today)? else {
        return Ok(None);
    };
    let mut salaries = expected::next_salaries(&purses.runs, today);
    let is_near = salaries
        .first()
        .is_some_and(|next| (*next - today).get_days() < LEAST_DAYS_TO_SALARY);
    salaries.truncate(if is_near { 2 } else { 1 });
    let last = salaries
        .last()
        .copied()
        .unwrap_or_else(|| plus_days(today, DAYS_WITHOUT_SALARY));
    let before_salary = salaries.first().map_or(last, |day| plus_days(*day, -1));
    let payments = expected::expected_payments(&purses.runs, last);
    let forecast = expected::forecast(&purses, (today, last), &payments);
    let (due, days): (Vec<ExpectedDay>, Vec<ExpectedDay>) =
        forecast.into_iter().partition(|day| day.day < today);
    let Some(lowest) = days
        .iter()
        .filter(|day| day.day <= before_salary)
        .min_by_key(|day| day.balance)
        .cloned()
    else {
        return Ok(None);
    };
    let awaited = awaited::awaited_payslips(conn, today)?
        .into_iter()
        .filter(|one| one.latest >= today && one.earliest <= last)
        .collect();
    Ok(Some(Ahead {
        today,
        balance: purses.balance,
        known: purses.known,
        salaries,
        out: expected::out_until(&purses, before_salary, &payments),
        lowest,
        due: due
            .into_iter()
            .filter(|day| !day.payments.is_empty())
            .collect(),
        days,
        awaited,
    }))
}

/// The owner's day: today in the time zone of the machine. The day of UTC is yesterday between
/// midnight and one or two in the night, and on New Year's night the new year would count as over.
pub fn local_today() -> jiff::civil::Date {
    jiff::ZonedDateTime::now().date()
}

/// The owner's day of a stored moment, not the day of UTC. `None` for a text that is no moment.
pub fn local_day(moment: &str) -> Option<Date> {
    moment
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|at| at.to_zoned_datetime(jiff::tz::TimeZone::system()).date())
}

/// A day as it is written in German: "02.12.2026".
pub fn german(day: Date) -> String {
    day.strftime(GERMAN_DAY).to_string()
}

/// A stored day ("2026-12-02") as it is written in German. A text that is no day stays as it was stored.
pub fn german_or_stored(stored: &str) -> String {
    stored
        .parse::<Date>()
        .map_or_else(|_| stored.to_owned(), german)
}

/// A day and its time as they are written in German: "02.12.2026 14:05".
pub fn german_with_time(at: jiff::civil::DateTime) -> String {
    at.strftime(&format!("{GERMAN_DAY} %H:%M")).to_string()
}

const GERMAN_DAY: &str = "%d.%m.%Y";

/// `days` may be negative. Past the ends of the calendar the day stays.
fn plus_days(day: Date, days: i64) -> Date {
    day.checked_add(days.days()).unwrap_or(day)
}

#[cfg(test)]
mod tests;
