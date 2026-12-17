//! The commands of the taxes: the categories, assigning a document or a booking, the tax profile of a year, and
//! what a year collects by form and section. Every result carries the notice that the owner checks it himself.

pub mod rows;
pub mod rules;

use std::sync::{Arc, Mutex};

use tauri::State;

use super::{CommandError, ONE_OF_THE_TWO, with_change};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::taxes::{self, Assignment, On, Profile, TaxError};

pub use rows::{
    TaxAssignmentInput, TaxAssignmentRow, TaxBesideRow, TaxCategoryRow, TaxProfileRow, TaxYearRow,
    beside_row, year_row,
};
pub use rules::{TaxRuleInput, TaxRuleRow, TaxRuleTally, TaxSenderRow};

#[tauri::command(async)]
#[specta::specta]
pub fn tax_categories() -> Vec<TaxCategoryRow> {
    taxes::CATEGORIES.iter().map(rows::category_row).collect()
}

/// The years with an entry, newest first.
#[tauri::command(async)]
#[specta::specta]
pub fn tax_years(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<i32>, CommandError> {
    super::read(&reading, &archive, |conn| {
        taxes::years(conn).map_err(|_| CommandError::internal())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn tax_year(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    year: i32,
) -> Result<TaxYearRow, CommandError> {
    super::read(&reading, &archive, |conn| year_row(conn, year))
}

/// The year beside the next one, section by section with the difference; a running year beside the one before.
#[tauri::command(async)]
#[specta::specta]
pub fn tax_beside(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    year: i32,
) -> Result<TaxBesideRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        beside_row(conn, year, crate::days::local_today())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn tax_assignment(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: Option<u32>,
    booking: Option<u32>,
) -> Result<Option<TaxAssignmentRow>, CommandError> {
    let target = on(document, booking)?;
    super::read(&reading, &archive, |conn| {
        let count_of = |n: i64| u32::try_from(n).map_err(|_| CommandError::internal());
        taxes::assignment_of(conn, target)
            .map_err(|_| CommandError::internal())?
            .map(|found| {
                Ok(TaxAssignmentRow {
                    category: found.category,
                    share_percent: count_of(found.share_percent)?,
                    refunded_cents: count_of(found.refunded_cents)?,
                    labour_cents: found.labour_cents.map(count_of).transpose()?,
                })
            })
            .transpose()
    })
}

/// Assigns a document or a booking, or changes its assignment. Refused where the assignment does not fit its
/// category.
#[tauri::command(async)]
#[specta::specta]
pub fn assign_tax(
    archive: State<'_, Arc<Mutex<Opened>>>,
    input: TaxAssignmentInput,
) -> Result<(), CommandError> {
    let target = on(input.document, input.booking)?;
    let assignment = Assignment {
        category: input.category,
        share_percent: i64::from(input.share_percent),
        refunded_cents: i64::from(input.refunded_cents),
        labour_cents: input.labour_cents.map(i64::from),
    };
    with_change(&archive, Actor::Window, Action::AssignTax, |conn| {
        taxes::assign(conn, target, &assignment, jiff::Timestamp::now()).map_err(tax_error)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn unassign_tax(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: Option<u32>,
    booking: Option<u32>,
) -> Result<(), CommandError> {
    let target = on(document, booking)?;
    with_change(&archive, Actor::Window, Action::UnassignTax, |conn| {
        taxes::unassign(conn, target, jiff::Timestamp::now()).map_err(|_| CommandError::internal())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn set_tax_profile(
    archive: State<'_, Arc<Mutex<Opened>>>,
    year: i32,
    profile: TaxProfileRow,
) -> Result<(), CommandError> {
    let stored = Profile {
        commute_km: i64::from(profile.commute_km),
        commute_days: i64::from(profile.commute_days),
        own_car: profile.own_car,
        employer_commute_cents: i64::from(profile.employer_commute_cents),
        homeoffice_days: i64::from(profile.homeoffice_days),
    };
    with_change(&archive, Actor::Window, Action::SetTaxProfile, |conn| {
        taxes::set_profile(conn, year, &stored, jiff::Timestamp::now())
            .map_err(|_| CommandError::internal())
    })
}

/// Exactly one of the two is given.
fn on(document: Option<u32>, booking: Option<u32>) -> Result<On, CommandError> {
    match (document, booking) {
        (Some(document), None) => Ok(On::Document(i64::from(document))),
        (None, Some(booking)) => Ok(On::Booking(i64::from(booking))),
        _ => Err(CommandError::refused(ONE_OF_THE_TWO.into())),
    }
}

fn tax_error(error: TaxError) -> CommandError {
    match error {
        TaxError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_tax_assignment_that_names_neither_a_document_nor_a_booking_is_refused() {
        for (document, booking) in [(None, None), (Some(1), Some(2))] {
            let error = super::on(document, booking).unwrap_err();
            assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
            assert!(error.message.contains("Buchung"), "{}", error.message);
        }
    }
}
