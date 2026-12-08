//! What "Überblick" of Auswertungen shows beside the steps of a period: the rows of "Wofür" with their shares and
//! changes, the balance at the end of each month, week and account up to the end of the period, and the running
//! payments out with the state of each month.

use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

use super::{DayCents, day_cents, id_of};
use crate::commands::CommandError;
use crate::commands::cents32;
use crate::evaluations::ends::{self, Ends};
use crate::evaluations::wofuer::{self, CategoryShare};
use crate::evaluations::{self as evaluated, Period, steps};
use crate::recurring::months::{self, MonthState, Paid};
use crate::recurring::{self, Recurring};
use crate::shares::{self, Change};

pub struct Beside {
    pub wofuer: Vec<CategoryShareRow>,
    pub fixed_percent: Option<i32>,
    pub ends: BalanceEndsRow,
    pub running: Vec<RunningRow>,
}

/// A recurring payment out that did not end, with the state of each month of the period.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunningRow {
    pub party: u32,
    pub rhythm: String,
    pub since: String,
    pub name: String,
    pub text: String,
    pub months: Vec<PaymentMonthRow>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMonthRow {
    /// `YYYY-MM`.
    pub month: String,
    pub state: MonthState,
    /// The first payment of the month, positive, and its booking.
    pub cents: Option<i32>,
    pub booking: Option<u32>,
}

/// Reads the sums of the period and its days of balance, which the steps alone do not hold.
pub fn beside(
    conn: &rusqlite::Connection,
    period: Period,
    shown: &steps::Steps,
    today: Date,
) -> Result<Beside, CommandError> {
    let totals = evaluated::period(conn, period).map_err(|_| CommandError::internal())?;
    let days =
        steps::days(conn, period.first, period.last).map_err(|_| CommandError::internal())?;
    let spending = shown.figures.spending.now;
    Ok(Beside {
        wofuer: wofuer::of(&shown.grid, &totals.categories, spending)
            .into_iter()
            .map(category_share_row)
            .collect::<Result<_, _>>()?,
        fixed_percent: shares::percent(shown.figures.fixed.now, spending)
            .map(|value| cents32(value))
            .transpose()?,
        ends: balance_ends_row(&ends::of(&days, period, shown.figures.to))?,
        running: running(conn, today, period, shown.figures.to)?,
    })
}

/// The dearest first by what each costs in a year; payments that cost the same keep the order the core found them in.
fn running(
    conn: &rusqlite::Connection,
    today: Date,
    period: Period,
    to: Date,
) -> Result<Vec<RunningRow>, CommandError> {
    let found = recurring::found(conn, today).map_err(|_| CommandError::internal())?;
    let mut running: Vec<&Recurring> = found
        .iter()
        .filter(|payment| !payment.incoming && !payment.ended)
        .collect();
    running.sort_by_key(|payment| std::cmp::Reverse(payment.per_year.abs()));
    let firsts = month_firsts(period);
    running
        .into_iter()
        .map(|payment| running_row(conn, payment, &firsts, to))
        .collect()
}

fn running_row(
    conn: &rusqlite::Connection,
    payment: &Recurring,
    firsts: &[Date],
    to: Date,
) -> Result<RunningRow, CommandError> {
    let shown = crate::commands::recurring::row(conn, payment, &BTreeSet::new())?;
    let history = shown
        .history
        .iter()
        .map(|point| {
            Ok(Paid {
                day: point.day.parse().map_err(|_| CommandError::internal())?,
                cents: i64::from(point.cents),
                booking: i64::from(point.booking),
            })
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    Ok(RunningRow {
        party: shown.party,
        rhythm: shown.rhythm_name,
        since: shown.since,
        name: shown.name,
        text: shown.text,
        months: months::states(&history, payment.next, firsts, to)
            .iter()
            .map(payment_month_row)
            .collect::<Result<_, _>>()?,
    })
}

fn payment_month_row(month: &months::Month) -> Result<PaymentMonthRow, CommandError> {
    Ok(PaymentMonthRow {
        month: month.first.strftime("%Y-%m").to_string(),
        state: month.state,
        cents: month.paid.map(|paid| cents32(paid.cents)).transpose()?,
        booking: month
            .paid
            .map(|paid| u32::try_from(paid.booking).map_err(|_| CommandError::internal()))
            .transpose()?,
    })
}

/// The first day of every month of the period.
fn month_firsts(period: Period) -> Vec<Date> {
    let mut firsts = Vec::new();
    let mut first = period.first.first_of_month();
    while first <= period.last {
        firsts.push(first);
        let Ok(next) = first.checked_add(1.month()) else {
            break;
        };
        first = next;
    }
    firsts
}

/// A category of "Wofür" in the period and in the one before, with its spending by month.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryShareRow {
    pub id: Option<u32>,
    pub name: String,
    pub cents: i32,
    pub count: u32,
    pub before: i32,
    pub months: Vec<i32>,
    /// Of all spending of the period in whole percent, none without spending.
    pub percent: Option<i32>,
    pub change: Option<Change>,
}

/// The balance at the end of each month of the period begun by its end, of each week and of each account.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BalanceEndsRow {
    /// None for a month before the first balance.
    pub months: Vec<Option<i32>>,
    pub weeks: Vec<DayCents>,
    pub accounts: Vec<AccountEndRow>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountEndRow {
    pub id: u32,
    pub name: String,
    /// None before its first balance.
    pub cents: Option<i32>,
}

fn category_share_row(share: CategoryShare) -> Result<CategoryShareRow, CommandError> {
    Ok(CategoryShareRow {
        id: id_of(share.id)?,
        name: share.name,
        cents: cents32(share.cents)?,
        count: share.count,
        before: cents32(share.before)?,
        months: share
            .months
            .into_iter()
            .map(|value| cents32(value))
            .collect::<Result<_, _>>()?,
        percent: share.percent.map(|value| cents32(value)).transpose()?,
        change: share.change,
    })
}

fn balance_ends_row(ends: &Ends) -> Result<BalanceEndsRow, CommandError> {
    Ok(BalanceEndsRow {
        months: ends
            .months
            .iter()
            .map(|month| month.map(|value| cents32(value)).transpose())
            .collect::<Result<_, _>>()?,
        weeks: day_cents(&ends.weeks)?,
        accounts: ends
            .accounts
            .iter()
            .map(|account| {
                Ok(AccountEndRow {
                    id: u32::try_from(account.id).map_err(|_| CommandError::internal())?,
                    name: account.name.clone(),
                    cents: account.balance.map(|value| cents32(value)).transpose()?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
    })
}
