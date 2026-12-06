//! The days back: the bookings of each day, the spending by group and the documents that came.

use std::collections::{BTreeMap, HashSet};

use jiff::civil::Date;
use rusqlite::{Connection, params};

use super::{Booked, BookedDay, CameIn, Group};
use crate::evaluations::{Side, side_of};

/// A chart has six grays: the five categories spent on most in the days shown and the rest.
const MAX_GROUPS: usize = 6;
/// A document whose own day lies further before the day it came is of the past, not of these days:
/// a payslip of last year read today would stand on today.
const MAX_DAYS_BEFORE_IT_CAME: i64 = 62;

pub(super) struct BookingOfDay {
    pub(super) id: i64,
    pub(super) day: String,
    pub(super) cents: i64,
    party: Option<String>,
    other_side: Option<String>,
    /// Its own, else its party's.
    category: Option<i64>,
    pub(super) direction: Option<String>,
    category_name: Option<String>,
    /// Whether it is half of a move between own accounts.
    pub(super) moved: bool,
}

pub(super) fn bookings_between(
    conn: &Connection,
    from: Date,
    to: Date,
) -> rusqlite::Result<Vec<BookingOfDay>> {
    conn.prepare(
        "SELECT b.id, b.day, b.amount_cents, p.name, b.other_side, iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)), c.direction, c.name,
            EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
         FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
         WHERE b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2 ORDER BY b.day, b.id",
    )?
    .query_map(params![from.to_string(), to.to_string()], |row| {
        Ok(BookingOfDay {
            id: row.get(0)?,
            day: row.get(1)?,
            cents: row.get(2)?,
            party: row.get(3)?,
            other_side: row.get(4)?,
            category: row.get(5)?,
            direction: row.get(6)?,
            category_name: row.get(7)?,
            moved: row.get(8)?,
        })
    })?
    .collect()
}

/// A document that came in the days shown.
struct Came {
    document: i64,
    name: String,
    state: String,
    on: String,
    /// The day of the first booking linked to it.
    paid: Option<String>,
}

/// The days from the first shown to today as they were booked.
pub(super) struct Past {
    bookings: Vec<BookingOfDay>,
    pub(super) groups: Vec<Group>,
    documents: Vec<Came>,
}

impl Past {
    pub(super) fn read(conn: &Connection, first: Date, today: Date) -> rusqlite::Result<Self> {
        let bookings = bookings_between(conn, first, today)?;
        Ok(Self {
            groups: groups_of(&bookings),
            bookings,
            documents: documents_of_these_days(conn, first, today)?,
        })
    }

    /// Money in and the payments of recurring runs are named, every spending counts in its group.
    pub(super) fn day(
        &self,
        day: Date,
        balance: Option<i64>,
        recurring_bookings: &HashSet<i64>,
    ) -> BookedDay {
        let iso = day.to_string();
        let mut spending = vec![0; self.groups.len()];
        let mut named = Vec::new();
        for booking in self
            .bookings
            .iter()
            .filter(|booking| booking.day == iso && !booking.moved)
        {
            let (side, amount) = side_of(booking.cents, booking.direction.as_deref());
            if side == Side::Spending
                && let Some(part) = spending.get_mut(self.group_of(booking.category))
            {
                *part += amount;
            }
            let recurring = recurring_bookings.contains(&booking.id);
            if booking.cents > 0 || recurring {
                named.push(Booked {
                    booking: booking.id,
                    name: booking
                        .party
                        .clone()
                        .or_else(|| booking.other_side.clone())
                        .unwrap_or_else(|| "Buchung".to_owned()),
                    cents: booking.cents,
                    recurring,
                });
            }
        }
        let documents = self
            .documents
            .iter()
            .filter(|came| came.on == iso)
            .map(|came| CameIn {
                document: came.document,
                name: came.name.clone(),
                state: came.state.clone(),
                line: what_was_done(&came.state, came.paid.as_deref()),
            })
            .collect();
        BookedDay {
            day,
            balance,
            booked: named,
            documents,
            spending,
        }
    }

    /// The place of a category among the groups. What is none of the named ones is of the rest,
    /// the last group.
    fn group_of(&self, category: Option<i64>) -> usize {
        self.groups
            .iter()
            .position(|group| !group.rest && category.is_some() && group.id == category)
            .unwrap_or(self.groups.len().saturating_sub(1))
    }
}

/// The categories spent on most in these days, the dearest first, and the rest.
fn groups_of(bookings: &[BookingOfDay]) -> Vec<Group> {
    struct Spent {
        category: Option<i64>,
        name: Option<String>,
        cents: i64,
    }
    let mut by_category: BTreeMap<Option<i64>, Spent> = BTreeMap::new();
    for booking in bookings {
        let (side, amount) = side_of(booking.cents, booking.direction.as_deref());
        if !booking.moved && side == Side::Spending {
            by_category
                .entry(booking.category)
                .or_insert_with(|| Spent {
                    category: booking.category,
                    name: booking.category_name.clone(),
                    cents: 0,
                })
                .cents += amount;
        }
    }
    let mut ranked: Vec<Spent> = by_category.into_values().collect();
    ranked.sort_by(|a, b| {
        a.category
            .is_none()
            .cmp(&b.category.is_none())
            .then(b.cents.cmp(&a.cents))
    });
    let mut groups: Vec<Group> = ranked
        .iter()
        .filter(|spent| spent.category.is_some() && spent.cents > 0)
        .take(MAX_GROUPS - 1)
        .map(|spent| Group {
            id: spent.category,
            name: spent.name.clone().unwrap_or_default(),
            rest: false,
        })
        .collect();
    // A rest group whenever a spending falls outside the named ones, also of a category that nets to zero.
    if ranked
        .iter()
        .any(|spent| !groups.iter().any(|group| group.id == spent.category))
    {
        groups.push(Group {
            id: None,
            name: "Übrige".to_owned(),
            rest: true,
        });
    }
    groups
}

/// The documents on the day they came, those of these days: one whose own day (its date, the end
/// of its month or of the days a statement covers) lies long before came with an import of the
/// past and is no news of the day.
fn documents_of_these_days(
    conn: &Connection,
    first: Date,
    today: Date,
) -> rusqlite::Result<Vec<Came>> {
    let read: Vec<(Came, Option<String>)> = conn
        .prepare(
            "SELECT d.id, coalesce(d.name, d.original_name), d.state, substr(d.imported_at, 1, 10),
                (SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = d.id AND l.undone_at IS NULL),
                (SELECT max(iif(v.field = 'period', v.value || '-28', v.value)) FROM field_values v WHERE v.document_id = d.id AND v.field IN ('invoice_date', 'date', 'period', 'period_to'))
             FROM documents d WHERE substr(d.imported_at, 1, 10) >= ?1 AND substr(d.imported_at, 1, 10) <= ?2 ORDER BY d.imported_at, d.id",
        )?
        .query_map(params![first.to_string(), today.to_string()], |row| {
            Ok((
                Came {
                    document: row.get(0)?,
                    name: row.get(1)?,
                    state: row.get(2)?,
                    on: row.get(3)?,
                    paid: row.get(4)?,
                },
                row.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(read
        .into_iter()
        .filter(|(came, own_day)| {
            // A document without a day of its own, or with one that is none, is of the day it came.
            let days_before = own_day
                .as_deref()
                .and_then(|own| own.parse::<Date>().ok())
                .zip(came.on.parse::<Date>().ok())
                .map(|(own, came)| i64::from((came - own).get_days()));
            days_before.is_none_or(|days| days <= MAX_DAYS_BEFORE_IT_CAME)
        })
        .map(|(came, _)| came)
        .collect())
}

/// One line of what the archive did with a document, from its state and the day a booking paid it.
fn what_was_done(state: &str, paid: Option<&str>) -> String {
    match (state, paid) {
        ("filed", Some(day)) => format!(
            "abgelegt, bezahlt am {}",
            day.split('-').rev().collect::<Vec<_>>().join(".")
        ),
        ("filed", None) => "abgelegt".to_owned(),
        ("waiting", _) => "wartet auf Prüfung".to_owned(),
        ("failed", _) => "konnte nicht gelesen werden".to_owned(),
        _ => "wird gelesen".to_owned(),
    }
}
