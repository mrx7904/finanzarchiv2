//! The days around today on one line of time for Start: for the days back, what was booked (the balance of
//! all accounts at the end of each day, the bookings that are income or a recurring payment, the documents on the day
//! they came with one line of what the archive did, the spending by category), and from the day after the last known
//! day on what is expected, in types of their own: the recurring payments, each in the window of days
//! its run kept, the everyday spending of a usual week, and the balance that follows as a span from low to high. A
//! payslip that is due is awaited in its window. Nothing expected is stored or enters an evaluation, a sum of
//! "Umsätze" or the chat. Beside them the owner's day itself: today, the day of a stored moment, and a day as it
//! is written in German.

mod awaited;
mod booked;
mod expected;

use std::collections::HashSet;

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::Connection;
#[cfg(test)]
use rusqlite::params;

use crate::documents::DocumentState;
use crate::{balances, recurring};

/// A booking of a day that Start names: money in, or a payment of a recurring run. In cents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub booking: i64,
    pub name: String,
    pub cents: i64,
    pub recurring: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameIn {
    pub document: i64,
    pub name: String,
    pub state: DocumentState,
    /// What the archive did with it, in German.
    pub line: String,
}

/// A day that is past or today, as it was booked.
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
    /// The window of days the run kept so far. One day says little for a bill that wanders.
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
    /// Until the next salary, whatever the width of the line. Reckoned from the day after the last known day, so a
    /// payment due after the last statement is not lost. None without a balance.
    pub until_salary: Option<UntilSalary>,
}

/// What the recurring payments and the everyday spending take out until the next salary, and the lowest balance
/// expected on the way with its day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntilSalary {
    pub out: i64,
    pub lowest: i64,
    pub lowest_day: Date,
}

impl StartDays {
    /// The day of the lowest balance expected after today among the days shown, the first of equals: the mark the
    /// line of Start sets beside the balance of today. None when no day ahead is shown.
    pub fn lowest_ahead(&self) -> Option<Date> {
        self.expected
            .iter()
            .filter(|day| day.day > self.today)
            .min_by_key(|day| day.balance)
            .map(|day| day.day)
    }
}

/// The days of Start as of `today`, `back` days back and `ahead` days ahead.
pub fn days(conn: &Connection, today: Date, back: u32, ahead: u32) -> rusqlite::Result<StartDays> {
    let first = plus_days(today, -i64::from(back));
    let last = plus_days(today, i64::from(ahead));
    let total = balances::all(conn)?.total;
    let balance_on = |day: Date| balances::total_on(&total, day).map(crate::money::Cents::value);
    let runs = recurring::found(conn, today)?;
    let recurring_bookings: HashSet<i64> = runs
        .iter()
        .flat_map(|run| run.bookings.iter().copied())
        .collect();

    let past = booked::Past::read(conn, first, today)?;
    let mut booked = Vec::new();
    let mut day = first;
    while day <= today {
        booked.push(past.day(day, balance_on(day), &recurring_bookings));
        day = plus_days(day, 1);
    }

    // What is expected is reckoned from the day after the last known day: a payment due after the
    // last statement is not lost, and the days past it are no booked balance.
    let balance = balance_on(today);
    let known = recurring::known_until(conn, today)?;
    let next_salary = expected::next_salary(&runs, today);
    let outlook = expected::Outlook {
        // Without a balance the span is reckoned from nothing, and `until_salary` is none.
        balance: balance.unwrap_or(0),
        known,
        everyday: expected::everyday(conn, known, &recurring_bookings)?,
    };
    let before_salary = next_salary.map(|salary_day| plus_days(salary_day, -1));
    let reach = before_salary.map_or(last, |day| day.max(last));
    let payments = expected::expected_payments(&runs, plus_days(known, 1), reach);
    let forecast = outlook.forecast(reach, &payments);
    let until_salary = balance
        .and(before_salary)
        .map(|end| outlook.until_salary(&forecast, end));
    let awaited = awaited::awaited_payslips(conn, today)?
        .into_iter()
        .filter(|one| one.latest >= first && one.earliest <= last)
        .collect();
    let expected = forecast
        .into_iter()
        .filter(|day| day.day >= first && day.day <= last)
        .collect();
    Ok(StartDays {
        today,
        balance,
        groups: past.groups,
        booked,
        known,
        expected,
        everyday: outlook.everyday,
        awaited,
        next_salary,
        until_salary,
    })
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
