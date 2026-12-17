//! The accounts as "Konten" shows them, each with its balance against the bank, and "Kontoart …".

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::accounts::kinds::{self, Expects, Kind};
use crate::accounts::{ListedAccount, RenameError};
use crate::archive::Opened;
use crate::changes::{Action, Actor, Subject};
use crate::commands::change::{LastChangeRow, last_change_of};
use crate::commands::{CommandError, Reading, read, with_change};
use crate::commands::{OrInternal, id32};
use crate::depot::Depot;

/// `balance` of the account of a depot is its last value plus what was paid in or taken out after the day of the
/// value.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DepotRow {
    /// Every deposit and withdrawal, as "1.234,56 €".
    pub paid_in: String,
    /// Every value the owner entered, the newest first.
    pub values: Vec<DepotValueRow>,
    /// "Einzahlung?": the bookings that may have paid into the depot, the newest first.
    pub deposits: Vec<DepositRow>,
    /// What the value changed by beyond the deposits since the first value, with its sign as "+114,30 €", and the ISO
    /// day of the first value. None before a second value.
    pub gain: Option<String>,
    pub gain_since: Option<String>,
    /// "Warum?" of its values: the last change of one of them, with "Rückgängig" where the log takes it back.
    pub last_change: Option<LastChangeRow>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DepotValueRow {
    /// ISO day, at whose end the depot was worth it.
    pub day: String,
    pub cents: i32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DepositRow {
    pub booking: u32,
    /// ISO day.
    pub day: String,
    pub payee: String,
    /// Money out, without its sign as every amount out, "100,00 €".
    pub amount: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountRow {
    pub id: u32,
    pub name: String,
    pub iban: Option<String>,
    /// After every booking read, as "1.234,56 €".
    pub balance: Option<String>,
    /// The bank's last printed balance and its day (ISO).
    pub bank_balance: Option<String>,
    pub bank_day: Option<String>,
    /// What does not match, in German.
    pub findings: Vec<String>,
    /// How it stands against its bank, by `marks::of_account`.
    pub mark: crate::marks::Mark,
    /// A statement is missing between two others, so "Start" names the account without reading the sentences.
    pub missing_statement: bool,
    /// An account without statements, which takes bookings by hand.
    pub by_hand: bool,
    pub kind: Kind,
    pub expects: Expects,
    /// Of a depot kept by hand: what was paid in and what the owner says it is worth, kept apart.
    pub depot: Option<DepotRow>,
    /// Whether the owner may set its opening balance: its statements give none, or the owner set it.
    pub opening_free: bool,
    /// The opening the owner set, for "Startsaldo …" to start from: ISO day and whole cents.
    pub opening_day: Option<String>,
    pub opening_cents: Option<i32>,
}

/// A kind of "Kontoart …" with its German word.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KindChoice {
    pub code: Kind,
    pub label: String,
    /// The rhythm it expects until the owner says otherwise.
    pub expects: Expects,
}

/// A rhythm of "Kontoart …" with its German word.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RhythmChoice {
    pub code: Expects,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KindOptions {
    pub kinds: Vec<KindChoice>,
    pub rhythms: Vec<RhythmChoice>,
}

/// A balance asked on this day counts every booking read, whatever day it is.
const AFTER_EVERY_BOOKING: jiff::civil::Date = jiff::civil::date(9999, 12, 31);

#[tauri::command(async)]
#[specta::specta]
pub fn list_accounts(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
) -> Result<Vec<AccountRow>, CommandError> {
    read(&reading, &archive, |conn| {
        crate::accounts::list(conn, AFTER_EVERY_BOOKING)
            .or_internal()?
            .into_iter()
            .map(|account| account_row(conn, account))
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn rename_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    name: String,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::RenameAccount, |conn| {
        crate::accounts::rename(conn, i64::from(account), &name).map_err(|error| match error {
            RenameError::Database(_) => CommandError::internal(),
            other => CommandError::refused(other.to_string()),
        })
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn account_kind_options() -> Result<KindOptions, CommandError> {
    Ok(kind_options())
}

/// "Kontoart …": the kind of an account and the statements it expects. Refused for an account that is gone.
#[tauri::command(async)]
#[specta::specta]
pub fn set_account_kind(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    kind: Kind,
    expects: Expects,
) -> Result<(), CommandError> {
    with_change(
        &archive,
        Actor::Window,
        Action::SetAccountKind,
        |conn| match kinds::set(conn, i64::from(account), kind, expects) {
            Ok(true) => Ok(()),
            Ok(false) => Err(CommandError::refused("Nicht gefunden.".to_owned())),
            Err(_) => Err(CommandError::internal()),
        },
    )
}

pub fn kind_options() -> KindOptions {
    KindOptions {
        kinds: Kind::ALL
            .into_iter()
            .map(|kind| KindChoice {
                code: kind,
                label: kind.label().to_owned(),
                expects: kind.default_expects(),
            })
            .collect(),
        rhythms: Expects::ALL
            .into_iter()
            .map(|expects| RhythmChoice {
                code: expects,
                label: expects.label().to_owned(),
            })
            .collect(),
    }
}

fn account_row(
    conn: &rusqlite::Connection,
    account: ListedAccount,
) -> Result<AccountRow, CommandError> {
    let opening = crate::accounts::opening(conn, account.id).or_internal()?;
    let by_owner = opening.filter(|opening| opening.by_owner);
    let kinds::AccountKind { kind, expects } = kinds::of(conn, account.id).or_internal()?;
    let depot = crate::depot::of(conn, account.id, AFTER_EVERY_BOOKING)
        .or_internal()?
        .map(|depot| depot_row(conn, account.id, depot))
        .transpose()?;
    let mark = crate::marks::of_account(&account);
    Ok(AccountRow {
        mark,
        depot,
        kind,
        expects,
        id: id32(account.id)?,
        name: account.name,
        iban: account.iban,
        balance: account.balance.map(|cents| cents.to_string()),
        bank_balance: account
            .bank_balance
            .map(|printed| printed.balance.to_string()),
        bank_day: account.bank_balance.map(|printed| printed.day.to_string()),
        missing_statement: account
            .findings
            .iter()
            .any(crate::accounts::Finding::is_gap),
        findings: account
            .findings
            .iter()
            .map(crate::accounts::Finding::sentence)
            .collect(),
        by_hand: crate::hand::is_by_hand(conn, account.id).or_internal()?,
        opening_free: opening.is_none_or(|opening| opening.by_owner),
        opening_day: by_owner.map(|opening| opening.day.to_string()),
        opening_cents: by_owner
            .map(|opening| i32::try_from(opening.balance.value()))
            .transpose()
            .map_err(|_| CommandError::internal())?,
    })
}

fn depot_row(
    conn: &rusqlite::Connection,
    account: i64,
    depot: Depot,
) -> Result<DepotRow, CommandError> {
    let values = crate::depot::values(conn, account)
        .or_internal()?
        .into_iter()
        .rev()
        .map(|valued| {
            Ok(DepotValueRow {
                day: valued.day.to_string(),
                cents: i32::try_from(valued.worth.value()).map_err(|_| CommandError::internal())?,
                text: valued.worth.to_string(),
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let deposits = crate::depot::deposits::proposed(conn, account)
        .or_internal()?
        .into_iter()
        .map(|proposed| {
            Ok(DepositRow {
                booking: id32(proposed.booking)?,
                day: proposed.day,
                payee: proposed.payee,
                amount: crate::money::Cents::new(-proposed.cents).to_string(),
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let gain = crate::depot::gain(conn, account).or_internal()?;
    Ok(DepotRow {
        paid_in: depot.paid_in.to_string(),
        values,
        deposits,
        gain: gain.map(|gain| {
            let sign = if gain.cents > crate::money::Cents::ZERO {
                "+"
            } else {
                ""
            };
            format!("{sign}{}", gain.cents)
        }),
        gain_since: gain.map(|gain| gain.since.to_string()),
        last_change: last_change_of(conn, Subject::DepotValues(account))?,
    })
}
