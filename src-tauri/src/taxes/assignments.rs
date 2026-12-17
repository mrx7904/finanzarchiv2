//! The tax assignment of a document or a booking, and what counts of it.

use std::ops::RangeInclusive;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use super::{Group, category_of, percent_of};

const SHARES_IN_PERCENT: RangeInclusive<i64> = 1..=100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub category: String,
    /// The share used for work or the household, 1 to 100.
    pub share_percent: i64,
    /// What an employer, an insurance or someone else paid back.
    pub refunded_cents: i64,
    /// For craftsmen: the labour share with travel, the only part § 35a counts.
    pub labour_cents: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum TaxError {
    #[error("Diese Steuerkategorie gibt es nicht.")]
    UnknownCategory,
    #[error("Der Anteil liegt zwischen 1 und 100 Prozent.")]
    Share,
    #[error("Die Zahlung ist schon über ihren Beleg zugeordnet.")]
    ThroughDocument,
    #[error("Der Beleg ist schon über seine Zahlung zugeordnet.")]
    ThroughBooking,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// What an assignment is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    Document(i64),
    Booking(i64),
}

impl On {
    fn column(self) -> &'static str {
        match self {
            On::Document(_) => "document_id",
            On::Booking(_) => "booking_id",
        }
    }

    fn id(self) -> i64 {
        match self {
            On::Document(id) | On::Booking(id) => id,
        }
    }

    /// The bookings that paid a document, or the documents a booking paid.
    fn linked(self, conn: &Connection) -> rusqlite::Result<Vec<On>> {
        match self {
            On::Document(document) => conn
                .prepare(
                    "SELECT booking_id FROM links WHERE document_id = ?1 AND undone_at IS NULL",
                )?
                .query_map([document], |row| row.get(0).map(On::Booking))?
                .collect(),
            On::Booking(booking) => conn
                .prepare(
                    "SELECT document_id FROM links WHERE booking_id = ?1 AND undone_at IS NULL",
                )?
                .query_map([booking], |row| row.get(0).map(On::Document))?
                .collect(),
        }
    }

    fn is_assigned(self, conn: &Connection) -> rusqlite::Result<bool> {
        conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM tax_assignments WHERE {} = ?1)",
                self.column()
            ),
            [self.id()],
            |row| row.get(0),
        )
    }

    fn assigned_through_the_other_side(self) -> TaxError {
        match self {
            On::Document(_) => TaxError::ThroughBooking,
            On::Booking(_) => TaxError::ThroughDocument,
        }
    }
}

/// What counts: the amount less what was paid back, times the share, for craftsmen the labour
/// share only. Never below zero, rounded to the cent.
pub fn counted(gross: i64, assignment: &Assignment) -> i64 {
    let group = category_of(&assignment.category).map(|category| category.group);
    let base = if group == Some(Group::Handwerker) {
        assignment.labour_cents.unwrap_or(0).min(gross)
    } else {
        gross
    };
    let after = (base - assignment.refunded_cents).max(0);
    percent_of(after, assignment.share_percent)
}

pub fn assignment_of(conn: &Connection, on: On) -> rusqlite::Result<Option<Assignment>> {
    conn.query_row(
        &format!(
            "SELECT category, share_percent, refunded_cents, labour_cents FROM tax_assignments WHERE {} = ?1",
            on.column()
        ),
        [on.id()],
        |row| {
            Ok(Assignment {
                category: row.get(0)?,
                share_percent: row.get(1)?,
                refunded_cents: row.get(2)?,
                labour_cents: row.get(3)?,
            })
        },
    )
    .optional()
}

/// Assigns, or changes the assignment, which is the owner's from then on, also one a rule made. A payment is assigned once: on its document when it has one
/// assigned, never on both.
pub fn assign(
    conn: &Connection,
    on: On,
    assignment: &Assignment,
    now: Timestamp,
) -> Result<(), TaxError> {
    if category_of(&assignment.category).is_none() {
        return Err(TaxError::UnknownCategory);
    }
    if !SHARES_IN_PERCENT.contains(&assignment.share_percent) {
        return Err(TaxError::Share);
    }
    for other_side in on.linked(conn)? {
        if other_side.is_assigned(conn)? {
            return Err(on.assigned_through_the_other_side());
        }
    }
    let column = on.column();
    conn.execute(
        &format!(
            "INSERT INTO tax_assignments ({column}, category, share_percent, refunded_cents, labour_cents, made_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT ({column}) DO UPDATE SET category = excluded.category, share_percent = excluded.share_percent,
               refunded_cents = excluded.refunded_cents, labour_cents = excluded.labour_cents, made_at = excluded.made_at,
               rule_id = NULL
             WHERE tax_assignments.category IS NOT excluded.category
               OR tax_assignments.share_percent IS NOT excluded.share_percent
               OR tax_assignments.refunded_cents IS NOT excluded.refunded_cents
               OR tax_assignments.labour_cents IS NOT excluded.labour_cents
               OR tax_assignments.rule_id IS NOT NULL"
        ),
        params![
            on.id(),
            assignment.category,
            assignment.share_percent,
            assignment.refunded_cents.max(0),
            assignment.labour_cents.map(|cents| cents.max(0)),
            now.to_string()
        ],
    )?;
    Ok(())
}

/// Takes an assignment back. One a rule made stays back: the rule never assigns it again.
pub fn unassign(conn: &Connection, on: On, now: Timestamp) -> rusqlite::Result<()> {
    super::rules::decline(conn, on, now)?;
    conn.execute(
        &format!("DELETE FROM tax_assignments WHERE {} = ?1", on.column()),
        [on.id()],
    )?;
    Ok(())
}
