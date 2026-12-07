//! What "Überblick" of Auswertungen shows beside the steps of a period: the rows of "Wofür" with their shares and
//! changes, and the balance at the end of each month, week and account up to the end of the period.

use serde::Serialize;
use specta::Type;

use super::{DayCents, cents, day_cents, id_of};
use crate::commands::CommandError;
use crate::evaluations::ends::{self, Ends};
use crate::evaluations::wofuer::{self, CategoryShare};
use crate::evaluations::{self as evaluated, Period, steps};
use crate::shares::{self, Change};

pub struct Beside {
    pub wofuer: Vec<CategoryShareRow>,
    pub fixed_percent: Option<i32>,
    pub ends: BalanceEndsRow,
}

/// Reads the sums of the period and its days of balance, which the steps alone do not hold.
pub fn beside(
    conn: &rusqlite::Connection,
    period: Period,
    shown: &steps::Steps,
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
            .map(cents)
            .transpose()?,
        ends: balance_ends_row(&ends::of(&days, period, shown.figures.to))?,
    })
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
        cents: cents(share.cents)?,
        count: share.count,
        before: cents(share.before)?,
        months: share
            .months
            .into_iter()
            .map(cents)
            .collect::<Result<_, _>>()?,
        percent: share.percent.map(cents).transpose()?,
        change: share.change,
    })
}

fn balance_ends_row(ends: &Ends) -> Result<BalanceEndsRow, CommandError> {
    Ok(BalanceEndsRow {
        months: ends
            .months
            .iter()
            .map(|month| month.map(cents).transpose())
            .collect::<Result<_, _>>()?,
        weeks: day_cents(&ends.weeks)?,
        accounts: ends
            .accounts
            .iter()
            .map(|account| {
                Ok(AccountEndRow {
                    id: u32::try_from(account.id).map_err(|_| CommandError::internal())?,
                    name: account.name.clone(),
                    cents: account.balance.map(cents).transpose()?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
    })
}
