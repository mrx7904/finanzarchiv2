//! The commands of Start: the way to the next salary, the pots and the news, in types of their own, whole cents for
//! the drawing and German text for reading.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::commands::{cents32, id32};
use crate::documents::DocumentState;
use crate::money::Cents;
use crate::pots::PotKind;
use crate::{days, news, pots};

/// A payment a recurring run or a regular move makes expected. Not a booking: the window names it as expected.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedPaymentRow {
    pub name: String,
    pub cents: i32,
    pub text: String,
    pub incoming: bool,
    /// Money that moves to another own account.
    pub moved: bool,
    /// The window of days the run kept so far, ISO days; the same day twice for a payment that has its day.
    pub earliest: String,
    pub latest: String,
    pub exact: bool,
    /// Its last amounts differed: the amount is about the last one.
    pub about: bool,
}

/// A day ahead: the balance expected at its end and the span it lies in.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedDayRow {
    /// ISO day.
    pub day: String,
    pub payments: Vec<ExpectedPaymentRow>,
    pub balance: i32,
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

/// The way from today to the next salary, counted over the current accounts and the cash alone.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AheadRow {
    pub today: String,
    pub balance: i32,
    /// The last day the balance is booked to.
    pub known: String,
    /// The days of a salary among `days`, the next one first: what is available is until it. Empty when none is known.
    pub salaries: Vec<String>,
    /// What goes out after `known` and before the next salary, as positive cents.
    pub out: i32,
    /// The lowest day until then: its balance is what is available.
    pub lowest: ExpectedDayRow,
    /// Expected after `known` and before today, only days with a payment.
    pub due: Vec<ExpectedDayRow>,
    pub days: Vec<ExpectedDayRow>,
    pub awaited: Vec<AwaitedRow>,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PotCode {
    Giro,
    Cash,
    Card,
    Savings,
    Invested,
    Other,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PotRow {
    pub kind: PotCode,
    pub name: String,
    pub cents: i32,
    pub text: String,
    /// The last day it knows, ISO.
    pub known: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PotsRow {
    pub pots: Vec<PotRow>,
    /// The sum of all accounts.
    pub total: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CameInRow {
    pub document: u32,
    pub name: String,
    pub state: DocumentState,
    pub line: String,
    /// The owner's day it came, ISO.
    pub day: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DearerRow {
    pub booking: u32,
    pub name: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NewsRow {
    /// How many documents came since. At zero `documents` are the last ones before.
    pub came: u32,
    pub documents: Vec<CameInRow>,
    pub dearer: Vec<DearerRow>,
}

/// More documents than Start could ever name.
const MAX_NEWS: u32 = 50;

/// What is available until the next salary. `null` without a balance of a current account or of cash.
#[tauri::command(async)]
#[specta::specta]
pub fn start_ahead(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Option<AheadRow>, CommandError> {
    super::read(&reading, &archive, |conn| {
        start_ahead_row(conn, days::local_today())
    })
}

pub fn start_ahead_row(
    conn: &rusqlite::Connection,
    today: jiff::civil::Date,
) -> Result<Option<AheadRow>, CommandError> {
    days::ahead(conn, today)
        .map_err(|_| CommandError::internal())?
        .map(|ahead| ahead_row(&ahead))
        .transpose()
}

/// The accounts by what they are for, and their sum.
#[tauri::command(async)]
#[specta::specta]
pub fn start_pots(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<PotsRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        let pots = pots::pots(conn, days::local_today()).map_err(|_| CommandError::internal())?;
        Ok(PotsRow {
            total: Cents::new(pots.iter().map(|pot| pot.cents).sum()).to_string(),
            pots: pots
                .iter()
                .map(pot_row)
                .collect::<Result<_, CommandError>>()?,
        })
    })
}

/// What came since the owner looked last, a moment as ISO text, or `null` when the computer remembers none.
#[tauri::command(async)]
#[specta::specta]
pub fn start_news(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    since: Option<String>,
    most: u32,
) -> Result<NewsRow, CommandError> {
    // A remembered text that is no moment is none remembered.
    let since = since.and_then(|at| at.parse::<jiff::Timestamp>().ok());
    super::read(&reading, &archive, |conn| {
        let news = news::news(conn, jiff::Timestamp::now(), since, most.min(MAX_NEWS))
            .map_err(|_| CommandError::internal())?;
        news_row(&news)
    })
}

fn news_row(news: &news::News) -> Result<NewsRow, CommandError> {
    Ok(NewsRow {
        came: news.came,
        documents: news
            .documents
            .iter()
            .map(|one| {
                Ok(CameInRow {
                    document: id32(one.document)?,
                    name: one.name.clone(),
                    state: one.state,
                    line: one.line.clone(),
                    day: days::local_day(&one.at).map(|day| day.to_string()),
                })
            })
            .collect::<Result<_, CommandError>>()?,
        dearer: news
            .dearer
            .iter()
            .map(|one| {
                Ok(DearerRow {
                    booking: id32(one.booking)?,
                    name: one.name.clone(),
                    line: one.line.clone(),
                })
            })
            .collect::<Result<_, CommandError>>()?,
    })
}

fn pot_row(pot: &pots::Pot) -> Result<PotRow, CommandError> {
    Ok(PotRow {
        kind: match pot.kind {
            PotKind::Giro => PotCode::Giro,
            PotKind::Cash => PotCode::Cash,
            PotKind::Card => PotCode::Card,
            PotKind::Savings => PotCode::Savings,
            PotKind::Invested => PotCode::Invested,
            PotKind::Other => PotCode::Other,
        },
        name: pot.name.to_owned(),
        cents: cents32(pot.cents)?,
        text: Cents::new(pot.cents).to_string(),
        known: pot.known.to_string(),
    })
}

fn ahead_row(ahead: &days::Ahead) -> Result<AheadRow, CommandError> {
    let rows = |of: &[days::ExpectedDay]| {
        of.iter()
            .map(expected_day_row)
            .collect::<Result<Vec<_>, CommandError>>()
    };
    Ok(AheadRow {
        today: ahead.today.to_string(),
        balance: cents32(ahead.balance)?,
        known: ahead.known.to_string(),
        salaries: ahead.salaries.iter().map(ToString::to_string).collect(),
        out: cents32(ahead.out)?,
        lowest: expected_day_row(&ahead.lowest)?,
        due: rows(&ahead.due)?,
        days: rows(&ahead.days)?,
        awaited: ahead
            .awaited
            .iter()
            .map(|one| AwaitedRow {
                name: one.name.clone(),
                earliest: one.earliest.to_string(),
                latest: one.latest.to_string(),
            })
            .collect(),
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
        balance: cents32(day.balance)?,
        low: cents32(day.low)?,
        high: cents32(day.high)?,
    })
}

fn expected_payment_row(one: &days::ExpectedPayment) -> Result<ExpectedPaymentRow, CommandError> {
    Ok(ExpectedPaymentRow {
        name: one.name.clone(),
        cents: cents32(one.cents)?,
        text: Cents::new(one.cents).to_string(),
        incoming: one.incoming,
        moved: one.party.is_none(),
        earliest: one.earliest.to_string(),
        latest: one.latest.to_string(),
        exact: one.exact,
        about: one.least != one.most,
    })
}
