//! The command of the salary: the months of the payslips within a period, each with its amounts or "fehlt", and the
//! Netto against what the booking brought. Cents as `i32` and as German text.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::money::Cents;
use crate::salary::{self, FIELDS, Month, PayslipField};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SalaryAmount {
    pub field: PayslipField,
    pub label: String,
    pub cents: i32,
    pub text: String,
}

/// A month: its amounts, or `missing` ("fehlt") with none.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SalaryMonthRow {
    /// `YYYY-MM`.
    pub month: String,
    pub missing: bool,
    pub payslips: Vec<u32>,
    pub amounts: Vec<SalaryAmount>,
    pub paid_text: Option<String>,
    pub bookings: Vec<u32>,
    /// What the bookings brought minus the Netto, "-50,00 €", when they differ.
    pub difference_text: Option<String>,
}

/// The months oldest first, and their sums.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SalaryPeriodRow {
    pub months: Vec<SalaryMonthRow>,
    pub totals: Vec<SalaryAmount>,
    pub missing: u32,
    /// The filed payslips whose month cannot be read, so they stand in no month.
    pub without_month: Vec<u32>,
}

/// The months of the payslips within the months `from` to `to` (`YYYY-MM`), null when none falls into them.
#[tauri::command(async)]
#[specta::specta]
pub fn salary_period(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    from: String,
    to: String,
) -> Result<Option<SalaryPeriodRow>, CommandError> {
    let period = super::evaluations::period_of(&from, &to)?;
    super::read(&reading, &archive, |conn| period_row(conn, period))
}

pub fn period_row(
    conn: &rusqlite::Connection,
    period: crate::evaluations::Period,
) -> Result<Option<SalaryPeriodRow>, CommandError> {
    let Some(salary::PeriodMonths {
        months,
        totals,
        without_month,
    }) = salary::of_period(conn, period).map_err(|_| CommandError::internal())?
    else {
        return Ok(None);
    };
    Ok(Some(SalaryPeriodRow {
        missing: u32::try_from(months.iter().filter(|month| month.is_missing()).count())
            .map_err(|_| CommandError::internal())?,
        months: months.iter().map(month_row).collect::<Result<_, _>>()?,
        totals: amounts(&totals)?,
        without_month: ids(&without_month)?,
    }))
}

fn amounts(
    by_field: &std::collections::BTreeMap<&'static str, i64>,
) -> Result<Vec<SalaryAmount>, CommandError> {
    FIELDS
        .iter()
        .filter_map(|(field, label)| {
            by_field
                .get(field.code())
                .map(|cents| (*field, *label, *cents))
        })
        .map(|(field, label, cents)| {
            Ok(SalaryAmount {
                field,
                label: label.to_owned(),
                cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
                text: Cents::new(cents).to_string(),
            })
        })
        .collect()
}

fn month_row(month: &Month) -> Result<SalaryMonthRow, CommandError> {
    Ok(SalaryMonthRow {
        month: format!("{:04}-{:02}", month.year, month.month),
        missing: month.is_missing(),
        payslips: ids(&month.payslips)?,
        amounts: amounts(&month.amounts)?,
        paid_text: month.paid.map(|cents| Cents::new(cents).to_string()),
        bookings: ids(&month.bookings)?,
        difference_text: month
            .difference()
            .map(|cents| Cents::new(cents).to_string()),
    })
}

fn ids(stored: &[i64]) -> Result<Vec<u32>, CommandError> {
    stored
        .iter()
        .map(|id| u32::try_from(*id).map_err(|_| CommandError::internal()))
        .collect()
}
