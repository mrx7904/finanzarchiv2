//! The command of the line of time of Start (#89): the days back as booked and the days after the last known one as
//! expected, in types of their own, whole cents for the chart and German text for reading.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::days;
use crate::money::Cents;

fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}

fn id32(value: i64) -> Result<u32, CommandError> {
    u32::try_from(value).map_err(|_| CommandError::internal())
}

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

/// A document on the day it came.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CameInRow {
    pub document: u32,
    pub name: String,
    pub state: String,
    pub line: String,
}

/// A day back or today, as booked.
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
    /// The window of days the run kept so far, ISO days; the same day twice for a payment that has its day (#170).
    pub earliest: String,
    pub latest: String,
    pub exact: bool,
    /// Its last amounts differed: the amount is about the last one.
    pub about: bool,
}

/// A day after the last known one: the balance expected at its end and the span it lies in (#170).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedDayRow {
    pub day: String,
    pub payments: Vec<ExpectedPaymentRow>,
    pub expected_balance: i32,
    pub low: i32,
    pub high: i32,
}

/// A payslip that is due, in the window it is awaited in. Not a document (#170).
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

/// The days around today of Start (#89).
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
    /// What goes out until the next salary and the lowest balance until then, reckoned by the core (#133).
    pub out_until_salary: Option<String>,
    pub lowest_until_salary: Option<String>,
    pub lowest_day: Option<String>,
}

pub fn start_days_row(
    conn: &rusqlite::Connection,
    today: jiff::civil::Date,
    back: u32,
    ahead: u32,
) -> Result<StartDaysRow, CommandError> {
    let shown = days::days(conn, today, back.min(400), ahead.min(400))
        .map_err(|_| CommandError::internal())?;
    let list = |values: &[i64]| {
        values
            .iter()
            .map(|value| cents(*value))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(StartDaysRow {
        today: shown.today.to_string(),
        balance: shown.balance.map(cents).transpose()?,
        balance_text: shown.balance.map(|balance| Cents::new(balance).to_string()),
        groups: shown
            .groups
            .iter()
            .map(|group| {
                Ok(SpendingGroup {
                    id: group.id.map(id32).transpose()?,
                    name: group.name.clone(),
                    rest: group.rest,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        booked: shown
            .booked
            .iter()
            .map(|day| {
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
                                state: one.state.clone(),
                                line: one.line.clone(),
                            })
                        })
                        .collect::<Result<_, CommandError>>()?,
                    spending: list(&day.spending)?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        expected: shown
            .expected
            .iter()
            .map(|day| {
                Ok(ExpectedDayRow {
                    day: day.day.to_string(),
                    payments: day
                        .payments
                        .iter()
                        .map(|one| {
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
                        })
                        .collect::<Result<_, CommandError>>()?,
                    expected_balance: cents(day.balance)?,
                    low: cents(day.low)?,
                    high: cents(day.high)?,
                })
            })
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
        out_until_salary: shown
            .until_salary
            .as_ref()
            .map(|until| Cents::new(until.out).to_string()),
        lowest_until_salary: shown
            .until_salary
            .as_ref()
            .map(|until| Cents::new(until.lowest).to_string()),
        lowest_day: shown
            .until_salary
            .as_ref()
            .map(|until| until.lowest_day.to_string()),
    })
}

/// The days around today: `back` days as booked, `ahead` days as expected (#89).
#[tauri::command(async)]
#[specta::specta]
pub fn start_days(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    back: u32,
    ahead: u32,
) -> Result<StartDaysRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        start_days_row(conn, super::recurring::today(), back, ahead)
    })
}
