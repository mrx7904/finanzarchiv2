//! The command of the balances over time: each account and the sum of all at the end of each month, the bank's
//! balance where it printed one, and a difference named as in "Konten".

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::balances::{self, Day};
use crate::money::Cents;

/// The balance at the end of a month, or of the last day known.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BalancePoint {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub cents: i32,
    pub text: String,
    pub by_bank: bool,
    /// The bank's minus the one counted, when they differ.
    pub difference_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountBalances {
    pub account: u32,
    pub name: String,
    pub points: Vec<BalancePoint>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BalancesRow {
    pub accounts: Vec<AccountBalances>,
    pub total: Vec<BalancePoint>,
}

#[tauri::command(async)]
#[specta::specta]
pub fn balances_by_month(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<BalancesRow, CommandError> {
    super::read(&reading, &archive, balances_row)
}

pub fn balances_row(conn: &rusqlite::Connection) -> Result<BalancesRow, CommandError> {
    let balances::Balances { accounts, total } =
        balances::all(conn).map_err(|_| CommandError::internal())?;
    Ok(BalancesRow {
        accounts: accounts
            .into_iter()
            .map(account_balances)
            .collect::<Result<Vec<_>, CommandError>>()?
            .into_iter()
            .flatten()
            .collect(),
        total: total_points(&total)?,
    })
}

/// None for an account without a day.
fn account_balances(account: balances::Account) -> Result<Option<AccountBalances>, CommandError> {
    let (Some(first), Some(last)) = (account.days.first(), account.days.last()) else {
        return Ok(None);
    };
    let points = balances::month_ends(first.day, last.day)
        .into_iter()
        .filter_map(|end| balances::on(&account.days, end))
        .map(point)
        .collect::<Result<_, _>>()?;
    Ok(Some(AccountBalances {
        account: u32::try_from(account.id).map_err(|_| CommandError::internal())?,
        name: account.name,
        points,
    }))
}

fn total_points(total: &[balances::DayTotal]) -> Result<Vec<BalancePoint>, CommandError> {
    let (Some(first), Some(last)) = (total.first(), total.last()) else {
        return Ok(Vec::new());
    };
    balances::month_ends(first.day, last.day)
        .into_iter()
        .filter_map(|end| total.iter().rev().find(|known| known.day <= end).copied())
        .map(|known| {
            Ok(BalancePoint {
                day: known.day.to_string(),
                cents: cents32(known.sum)?,
                text: known.sum.to_string(),
                by_bank: false,
                difference_text: None,
            })
        })
        .collect()
}

fn point(day: Day) -> Result<BalancePoint, CommandError> {
    Ok(BalancePoint {
        day: day.day.to_string(),
        cents: cents32(day.shown())?,
        text: day.shown().to_string(),
        by_bank: day.bank.is_some(),
        difference_text: day.difference().map(|cents| cents.to_string()),
    })
}

fn cents32(cents: Cents) -> Result<i32, CommandError> {
    i32::try_from(cents.value()).map_err(|_| CommandError::internal())
}
