//! The commands of the recurring payments: what comes again, and "ist keine" of the owner. Amounts cross as whole
//! cents (`i32`) and as German text, days as `YYYY-MM-DD`.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::{CommandError, with_change, with_ready};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::{cents32, id32};
use crate::money::Cents;
use crate::recurring::{self, Recurring, Rhythm};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecurringRow {
    pub party: u32,
    pub name: String,
    pub incoming: bool,
    /// The rhythm "Ist keine" hands back.
    pub rhythm: Rhythm,
    /// "monatlich", "vierteljährlich" or "jährlich".
    pub rhythm_name: String,
    pub since: String,
    pub last: String,
    pub next: Option<String>,
    pub count: u32,
    pub cents: i32,
    pub text: String,
    pub per_year_cents: i32,
    /// What it comes to in a year, without its sign.
    pub per_year_text: String,
    /// "seit März 2026 2,00 € mehr".
    pub change: Option<String>,
    pub ended: bool,
    /// The category of its party, when it has one.
    pub category: Option<String>,
    /// The bookings of the run, oldest first.
    pub bookings: Vec<u32>,
    /// The last `HISTORY_PAYMENTS` payments, oldest first.
    pub history: Vec<RecurringPoint>,
    /// "beendet", "doppelt?", "gestiegen" or "läuft".
    pub mark: crate::marks::Mark,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecurringPoint {
    /// The booking of this payment, so a bar of the history leads to it.
    pub booking: u32,
    /// `YYYY-MM-DD`.
    pub day: String,
    pub cents: i32,
    pub text: String,
}

/// The recurring payments, the running first, and what the running payments out cost.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecurringList {
    pub payments: Vec<RecurringRow>,
    /// Positive whole cents: the year summed, the month a twelfth of it.
    pub month_cents: i32,
    pub year_cents: i32,
    pub running: u32,
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_recurring(
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<RecurringList, CommandError> {
    with_ready(&archive, |conn| {
        let today = crate::days::local_today();
        let found = recurring::found(conn, today).map_err(|_| CommandError::internal())?;
        let hints = crate::hints::found(conn, today).map_err(|_| CommandError::internal())?;
        let doubled = crate::hints::doubled_bookings(&hints);
        let sums = recurring::sums(&found);
        Ok(RecurringList {
            payments: found
                .iter()
                .map(|one| row(conn, one, &doubled))
                .collect::<Result<_, CommandError>>()?,
            month_cents: cents32(sums.month)?,
            year_cents: cents32(sums.year)?,
            running: sums.running,
        })
    })
}

/// "Ist keine": the owner says a found payment is none. Named by party, direction, rhythm and the
/// day of its first payment, as `list_recurring` gave them.
#[tauri::command(async)]
#[specta::specta]
pub fn not_recurring(
    archive: State<'_, Arc<Mutex<Opened>>>,
    payment: NotRecurring,
) -> Result<(), CommandError> {
    let key = recurring::RecurringKey {
        party: i64::from(payment.party),
        incoming: payment.incoming,
        rhythm: payment.rhythm,
        since: payment
            .since
            .parse::<jiff::civil::Date>()
            .map_err(|_| CommandError::refused("Dieser Tag ist kein Tag.".into()))?,
    };
    with_change(&archive, Actor::Window, Action::NotRecurring, |conn| {
        recurring::reject(conn, &key, jiff::Timestamp::now()).map_err(|_| CommandError::internal())
    })
}

/// A found payment as `list_recurring` named it.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct NotRecurring {
    pub party: u32,
    pub incoming: bool,
    pub rhythm: Rhythm,
    pub since: String,
}

const HISTORY_PAYMENTS: usize = 12;

pub fn row(
    conn: &rusqlite::Connection,
    found: &Recurring,
    doubled: &BTreeSet<i64>,
) -> Result<RecurringRow, CommandError> {
    let category = recurring::row::category_of_party(conn, found.party)
        .map_err(|_| CommandError::internal())?;
    let history = found
        .bookings
        .iter()
        .rev()
        .take(HISTORY_PAYMENTS)
        .rev()
        .map(|booking| point(conn, *booking))
        .collect::<Result<_, CommandError>>()?;
    Ok(RecurringRow {
        mark: crate::marks::of_recurring(found, doubled),
        category,
        bookings: found
            .bookings
            .iter()
            .map(|id| id32(*id))
            .collect::<Result<_, _>>()?,
        history,
        party: id32(found.party)?,
        name: found.name.clone(),
        incoming: found.incoming,
        rhythm: found.rhythm,
        rhythm_name: found.rhythm.name().to_owned(),
        since: found.since.to_string(),
        last: found.last.to_string(),
        next: found.next.map(|day| day.to_string()),
        count: found.count,
        cents: cents32(found.cents)?,
        text: Cents::new(found.cents).to_string(),
        per_year_cents: cents32(found.per_year)?,
        per_year_text: Cents::new(found.per_year.abs()).to_string(),
        change: found.change_text(),
        ended: found.ended,
    })
}

fn point(conn: &rusqlite::Connection, booking: i64) -> Result<RecurringPoint, CommandError> {
    let paid = recurring::row::paid(conn, booking).map_err(|_| CommandError::internal())?;
    Ok(RecurringPoint {
        booking: id32(booking)?,
        day: paid.day,
        cents: cents32(paid.cents)?,
        text: Cents::new(paid.cents.abs()).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payment() -> Recurring {
        let day = jiff::civil::date(2026, 3, 2);
        Recurring {
            party: 1,
            name: "Testhaus Energie AG".into(),
            incoming: false,
            rhythm: Rhythm::Monthly,
            since: day,
            last: day,
            next: None,
            count: 1,
            cents: -5_000,
            per_year: -60_000,
            change: None,
            ended: false,
            bookings: Vec::new(),
            early: 0,
            late: 0,
            least: -5_000,
            most: -5_000,
        }
    }

    #[test]
    fn the_category_of_a_payment_that_cannot_be_read_is_a_fault_and_not_none() {
        let (_dir, ready) = crate::testing::ready_archive();
        let conn = ready.connection();
        conn.execute_batch("ALTER TABLE categories RENAME TO categories_away")
            .unwrap();
        assert!(row(conn, &payment(), &BTreeSet::new()).is_err());
    }

    #[test]
    fn a_payment_says_what_it_comes_to_in_a_year_without_its_sign() {
        let (_dir, ready) = crate::testing::ready_archive();
        let shown = row(ready.connection(), &payment(), &BTreeSet::new()).unwrap();
        assert_eq!(shown.per_year_text, "600,00 €");
        assert_eq!(shown.per_year_cents, -60_000);
    }
}
