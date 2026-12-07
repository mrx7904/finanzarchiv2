//! The commands of Konten in four steps: the months of every account, the statements of one with their reckoning, and
//! the moves between own accounts of a year. Whole cents for the window and German text for reading.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::account_months::{self, MonthState};
use crate::archive::Opened;
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountMonthRow {
    /// `YYYY-MM`.
    pub month: String,
    /// "agrees", "differs", "missing", "without" or "none".
    pub state: String,
    /// Its statement is missing or differs from the bank: "Was den Konten fehlt" names it.
    pub lacks: bool,
    pub closing: Option<i32>,
    pub statement: Option<u32>,
    pub document: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountMonthsRow {
    pub id: u32,
    pub name: String,
    /// "monatlich", "vierteljährlich" or "jährlich", the rhythm in use; none without statements and for an account
    /// that expects none.
    pub rhythm: Option<String>,
    pub months: Vec<AccountMonthRow>,
}

const MAX_MONTHS: u32 = 120;

/// "YYYY-MM", the head of an ISO day.
const MONTH_LETTERS: usize = 7;

/// The last `count` months up to the running one.
#[tauri::command(async)]
#[specta::specta]
pub fn account_months(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    count: u32,
) -> Result<Vec<AccountMonthsRow>, CommandError> {
    super::read(&reading, &archive, |conn| {
        months_row(conn, crate::days::local_today(), count)
    })
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementRow {
    pub statement: u32,
    pub document: u32,
    /// ISO days.
    pub from: String,
    pub to: String,
    pub count: u32,
    pub opening: String,
    pub came: String,
    pub went: String,
    pub computed: String,
    pub bank: String,
    pub difference: Option<String>,
}

/// The newest first.
#[tauri::command(async)]
#[specta::specta]
pub fn account_statements(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    account: u32,
) -> Result<Vec<StatementRow>, CommandError> {
    super::read(&reading, &archive, |conn| {
        let mut rows = account_months::statements(conn, i64::from(account))
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|one| {
                Ok(StatementRow {
                    statement: id32(one.statement)?,
                    document: id32(one.document)?,
                    from: one.from.to_string(),
                    to: one.to.to_string(),
                    count: one.count,
                    opening: Cents::new(one.opening).to_string(),
                    came: format!("+{}", Cents::new(one.came)),
                    went: Cents::new(one.went).to_string(),
                    computed: Cents::new(one.computed).to_string(),
                    bank: Cents::new(one.bank).to_string(),
                    difference: (one.difference != 0)
                        .then(|| Cents::new(one.difference).to_string()),
                })
            })
            .collect::<Result<Vec<_>, CommandError>>()?;
        rows.reverse();
        Ok(rows)
    })
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairRow {
    pub from: String,
    /// None where the other half is not in the archive.
    pub to: Option<String>,
    pub count: u32,
    pub cents: i32,
    pub text: String,
    pub unsure: u32,
    /// The bookings of the pair's moves, which "Umsätze" opens.
    pub bookings: Vec<u32>,
}

#[tauri::command(async)]
#[specta::specta]
pub fn account_pairs(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    year: i32,
) -> Result<Vec<PairRow>, CommandError> {
    let year = i16::try_from(year).map_err(|_| CommandError::internal())?;
    super::read(&reading, &archive, |conn| {
        account_months::pairs(conn, year)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|pair| {
                Ok(PairRow {
                    from: pair.from,
                    to: pair.to,
                    count: pair.count,
                    cents: cents(pair.cents)?,
                    text: Cents::new(pair.cents).to_string(),
                    unsure: pair.unsure,
                    bookings: pair
                        .bookings
                        .into_iter()
                        .map(id32)
                        .collect::<Result<_, CommandError>>()?,
                })
            })
            .collect()
    })
}

pub fn months_row(
    conn: &rusqlite::Connection,
    today: jiff::civil::Date,
    count: u32,
) -> Result<Vec<AccountMonthsRow>, CommandError> {
    let shown = count.clamp(1, MAX_MONTHS);
    let first = today
        .first_of_month()
        .checked_sub(jiff::Span::new().months(i64::from(shown) - 1))
        .map_err(|_| CommandError::internal())?;
    account_months::months(conn, today, first, shown)
        .map_err(|_| CommandError::internal())?
        .into_iter()
        .map(|account| {
            Ok(AccountMonthsRow {
                id: id32(account.id)?,
                name: account.name,
                rhythm: account.rhythm.map(|months| rhythm_word(months).to_owned()),
                months: account
                    .months
                    .into_iter()
                    .map(|month| {
                        Ok(AccountMonthRow {
                            month: month
                                .month
                                .to_string()
                                .chars()
                                .take(MONTH_LETTERS)
                                .collect(),
                            state: state_word(month.state).to_owned(),
                            lacks: month.state.lacks(),
                            closing: month.closing.map(cents).transpose()?,
                            statement: month.statement.map(id32).transpose()?,
                            document: month.document.map(id32).transpose()?,
                        })
                    })
                    .collect::<Result<_, CommandError>>()?,
            })
        })
        .collect()
}

fn state_word(state: MonthState) -> &'static str {
    match state {
        MonthState::Agrees => "agrees",
        MonthState::Differs => "differs",
        MonthState::Missing => "missing",
        MonthState::WithoutStatements => "without",
        MonthState::None => "none",
    }
}

/// The word of a rhythm from the months between two statements.
fn rhythm_word(months: u8) -> &'static str {
    match months {
        12.. => "jährlich",
        3.. => "vierteljährlich",
        _ => "monatlich",
    }
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}
