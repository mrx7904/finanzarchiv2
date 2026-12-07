//! The command of the line of time of Start: the days back as booked and the days after the last known one as
//! expected, in types of their own, whole cents for the chart and German text for reading.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::days;
use crate::documents::DocumentState;
use crate::money::Cents;

/// A booking a day names: money in or a payment of a recurring run.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookedRow {
    pub booking: u32,
    pub name: String,
    pub cents: i32,
    pub text: String,
    pub recurring: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CameInRow {
    pub document: u32,
    pub name: String,
    pub state: DocumentState,
    pub line: String,
}

/// A day back or today, as booked. `spending` holds one amount per group of `StartDaysRow.groups`.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookedDayRow {
    /// ISO day.
    pub day: String,
    pub balance: Option<i32>,
    pub booked: Vec<BookedRow>,
    pub documents: Vec<CameInRow>,
    pub spending: Vec<i32>,
}

/// A payment a recurring run makes expected. Not a booking: the window draws it dashed and names it "erwartet".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedPaymentRow {
    pub party: u32,
    pub name: String,
    pub cents: i32,
    pub text: String,
    pub incoming: bool,
    /// The window of days the run kept so far, ISO days; the same day twice for a payment that has its day.
    pub earliest: String,
    pub latest: String,
    pub exact: bool,
    /// Its last amounts differed: the amount is about the last one.
    pub about: bool,
}

/// A day after the last known one: the balance expected at its end and the span it lies in.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedDayRow {
    pub day: String,
    pub payments: Vec<ExpectedPaymentRow>,
    pub expected_balance: i32,
    pub low: i32,
    pub high: i32,
}

/// A payslip that is due, in the window it is awaited in. Not a document.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AwaitedRow {
    pub name: String,
    pub earliest: String,
    pub latest: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpendingGroup {
    pub id: Option<u32>,
    pub name: String,
    pub rest: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartDaysRow {
    pub today: String,
    pub balance: Option<i32>,
    pub balance_text: Option<String>,
    pub groups: Vec<SpendingGroup>,
    pub booked: Vec<BookedDayRow>,
    /// The last day the statements reach: the balance is booked up to it and expected after it.
    pub known_until: String,
    pub expected: Vec<ExpectedDayRow>,
    pub awaited: Vec<AwaitedRow>,
    pub next_salary: Option<String>,
    /// What goes out until the next salary and the lowest balance until then, reckoned by the core.
    pub out_until_salary: Option<String>,
    pub lowest_until_salary: Option<String>,
    pub lowest_day: Option<String>,
    /// The day of the lowest balance expected among the days ahead shown, which the line marks beside today.
    pub lowest_ahead_day: Option<String>,
}

const MAX_DAYS: u32 = 400;

/// The days around today: `back` days as booked, `ahead` days as expected, each at most 400.
#[tauri::command(async)]
#[specta::specta]
pub fn start_days(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    back: u32,
    ahead: u32,
) -> Result<StartDaysRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        start_days_row(conn, crate::days::local_today(), back, ahead)
    })
}

pub fn start_days_row(
    conn: &rusqlite::Connection,
    today: jiff::civil::Date,
    back: u32,
    ahead: u32,
) -> Result<StartDaysRow, CommandError> {
    let shown = days::days(conn, today, back.min(MAX_DAYS), ahead.min(MAX_DAYS))
        .map_err(|_| CommandError::internal())?;
    let until_salary = shown.until_salary.as_ref();
    Ok(StartDaysRow {
        today: shown.today.to_string(),
        balance: shown.balance.map(cents).transpose()?,
        balance_text: shown.balance.map(|balance| Cents::new(balance).to_string()),
        groups: shown
            .groups
            .iter()
            .map(spending_group)
            .collect::<Result<_, CommandError>>()?,
        booked: shown
            .booked
            .iter()
            .map(booked_day_row)
            .collect::<Result<_, CommandError>>()?,
        expected: shown
            .expected
            .iter()
            .map(expected_day_row)
            .collect::<Result<_, CommandError>>()?,
        known_until: shown.known.to_string(),
        awaited: shown
            .awaited
            .iter()
            .map(|one| AwaitedRow {
                name: one.name.clone(),
                earliest: one.earliest.to_string(),
                latest: one.latest.to_string(),
            })
            .collect(),
        next_salary: shown.next_salary.map(|day| day.to_string()),
        out_until_salary: until_salary.map(|until| Cents::new(until.out).to_string()),
        lowest_until_salary: until_salary.map(|until| Cents::new(until.lowest).to_string()),
        lowest_day: until_salary.map(|until| until.lowest_day.to_string()),
        lowest_ahead_day: shown.lowest_ahead().map(|day| day.to_string()),
    })
}

fn spending_group(group: &days::Group) -> Result<SpendingGroup, CommandError> {
    Ok(SpendingGroup {
        id: group.id.map(id32).transpose()?,
        name: group.name.clone(),
        rest: group.rest,
    })
}

fn booked_day_row(day: &days::BookedDay) -> Result<BookedDayRow, CommandError> {
    Ok(BookedDayRow {
        day: day.day.to_string(),
        balance: day.balance.map(cents).transpose()?,
        booked: day
            .booked
            .iter()
            .map(|one| {
                Ok(BookedRow {
                    booking: id32(one.booking)?,
                    name: one.name.clone(),
                    cents: cents(one.cents)?,
                    text: Cents::new(one.cents).to_string(),
                    recurring: one.recurring,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        documents: day
            .documents
            .iter()
            .map(|one| {
                Ok(CameInRow {
                    document: id32(one.document)?,
                    name: one.name.clone(),
                    state: one.state,
                    line: one.line.clone(),
                })
            })
            .collect::<Result<_, CommandError>>()?,
        spending: day
            .spending
            .iter()
            .map(|value| cents(*value))
            .collect::<Result<_, CommandError>>()?,
    })
}

fn expected_day_row(day: &days::ExpectedDay) -> Result<ExpectedDayRow, CommandError> {
    Ok(ExpectedDayRow {
        day: day.day.to_string(),
        payments: day
            .payments
            .iter()
            .map(expected_payment_row)
            .collect::<Result<_, CommandError>>()?,
        expected_balance: cents(day.balance)?,
        low: cents(day.low)?,
        high: cents(day.high)?,
    })
}

fn expected_payment_row(one: &days::ExpectedPayment) -> Result<ExpectedPaymentRow, CommandError> {
    Ok(ExpectedPaymentRow {
        party: id32(one.party)?,
        name: one.name.clone(),
        cents: cents(one.cents)?,
        text: Cents::new(one.cents).to_string(),
        incoming: one.incoming,
        earliest: one.earliest.to_string(),
        latest: one.latest.to_string(),
        exact: one.exact,
        about: one.least != one.most,
    })
}

fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}

fn id32(value: i64) -> Result<u32, CommandError> {
    u32::try_from(value).map_err(|_| CommandError::internal())
}
