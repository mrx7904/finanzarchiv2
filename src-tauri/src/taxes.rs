//! Taxes for the return: a tax assignment on a document or a booking, the amount that counts
//! computed from it, the tax year the year paid (§ 11 EStG), the values the law fixes per year from
//! checked sources, sums by form and section. No tax is computed, no refund, and nothing is
//! presented as settled (knowledge/decision-taxes.md).

use std::collections::BTreeMap;

use jiff::civil::Date;
#[cfg(test)]
use rusqlite::params;
use rusqlite::{Connection, OptionalExtension};

mod assignments;
mod categories;
pub mod parts;
mod profile;
pub mod rules;
pub mod shown;
mod values;

pub use assignments::{Assignment, On, TaxError, assign, assignment_of, counted, unassign};
pub use categories::{CATEGORIES, Category, ERSTAUSBILDUNG, Group, SPENDE, category_of};
pub(crate) use profile::KM_AT_THE_FIRST_RATE;
pub use profile::{Profile, entfernungspauschale, homeoffice, profile_of, set_profile};
pub use values::{YearValues, year_values};

/// Said wherever tax content stands.
pub const CHECK_NOTICE: &str = "Keine Steuerberatung, bitte alles selbst prüfen.";

/// The first letters of a moment, which are its day.
const LETTERS_OF_A_DAY: usize = 10;

/// A hint at an entry, which never blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// No booking paid it: the year is that of the invoice date.
    YearFromInvoice,
    /// § 35a without a labour share: nothing counts.
    NoLabour,
    /// A donation above the simplified proof needs a Zuwendungsbestätigung.
    NeedsReceipt,
}

impl Note {
    pub fn text(self) -> &'static str {
        match self {
            Note::YearFromInvoice => "Jahr nach Rechnungsdatum, keine Zahlung gefunden",
            Note::NoLabour => "Lohnanteil fehlt",
            Note::NeedsReceipt => "Zuwendungsbestätigung nötig",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub on: On,
    pub category: &'static Category,
    pub day: Date,
    /// What was paid, positive.
    pub gross: i64,
    pub counted: i64,
    pub notes: Vec<Note>,
    /// What the owner entered, from which `parts::reckoning` writes what counts out.
    pub assignment: Assignment,
    /// When the assignment was made or last changed; the archive keeps no earlier state.
    pub made_at: String,
    /// The rule by sender that made it, none for the owner's own.
    pub rule: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub category: &'static Category,
    pub entries: Vec<Entry>,
    pub counted: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Year {
    pub year: i32,
    pub values: Option<YearValues>,
    pub profile: Profile,
    pub sections: Vec<Section>,
    pub entfernungspauschale: Option<i64>,
    pub homeoffice: Option<i64>,
    /// The documents and the lump sums of Werbungskosten together.
    pub werbungskosten: i64,
    /// What they are above the Arbeitnehmer-Pauschbetrag, zero when below.
    pub above_pauschbetrag: Option<i64>,
    /// What is left up to the Arbeitnehmer-Pauschbetrag, zero when above.
    pub below_pauschbetrag: Option<i64>,
    /// Erstausbildung capped at its maximum, where the year has values.
    pub erstausbildung: i64,
    /// The § 35a reductions, by the year's rate, capped.
    pub haushalt_reduction: Option<i64>,
    pub handwerker_reduction: Option<i64>,
}

/// The years that have an entry, newest first.
pub fn years(conn: &Connection) -> rusqlite::Result<Vec<i32>> {
    let mut with_entries: Vec<i32> = entries(conn, None)?
        .iter()
        .map(|entry| i32::from(entry.day.year()))
        .collect();
    with_entries.sort_unstable_by(|a, b| b.cmp(a));
    with_entries.dedup();
    Ok(with_entries)
}

/// What a tax year collects, by the day paid.
pub fn year(conn: &Connection, year: i32) -> rusqlite::Result<Year> {
    let values = year_values(year);
    let said = profile_of(conn, year)?;
    let sections = sections(conn, year, values.as_ref())?;
    let way_to_work = values
        .as_ref()
        .map(|values| entfernungspauschale(&said, values));
    let at_home = values.as_ref().map(|values| homeoffice(&said, values));
    let werbungskosten =
        sum_of(&sections, Group::Werbungskosten) + way_to_work.unwrap_or(0) + at_home.unwrap_or(0);
    let erstausbildung: i64 = sections
        .iter()
        .filter(|section| section.category.key == ERSTAUSBILDUNG)
        .map(|section| section.counted)
        .sum();
    let reduction = |cents: i64, percent: i64, max: i64| percent_of(cents, percent).min(max);
    Ok(Year {
        year,
        values,
        profile: said,
        entfernungspauschale: way_to_work,
        homeoffice: at_home,
        werbungskosten,
        above_pauschbetrag: values
            .as_ref()
            .map(|values| (werbungskosten - values.arbeitnehmer_pauschbetrag).max(0)),
        below_pauschbetrag: values
            .as_ref()
            .map(|values| (values.arbeitnehmer_pauschbetrag - werbungskosten).max(0)),
        erstausbildung: values.as_ref().map_or(erstausbildung, |values| {
            erstausbildung.min(values.erstausbildung_max)
        }),
        haushalt_reduction: values.as_ref().map(|values| {
            reduction(
                sum_of(&sections, Group::Haushalt),
                values.haushalt_percent,
                values.haushalt_max,
            )
        }),
        handwerker_reduction: values.as_ref().map(|values| {
            reduction(
                sum_of(&sections, Group::Handwerker),
                values.handwerker_percent,
                values.handwerker_max,
            )
        }),
        sections,
    })
}

/// A percent of an amount, rounded to the cent.
pub(crate) fn percent_of(cents: i64, percent: i64) -> i64 {
    (cents * percent + 50) / 100
}

/// The sections of a year in the order of the categories, each with its entries by the day paid.
fn sections(
    conn: &Connection,
    year: i32,
    values: Option<&YearValues>,
) -> rusqlite::Result<Vec<Section>> {
    let mut by_category: BTreeMap<&'static str, Vec<Entry>> = BTreeMap::new();
    for entry in entries(conn, values)? {
        if i32::from(entry.day.year()) == year {
            by_category
                .entry(entry.category.key)
                .or_default()
                .push(entry);
        }
    }
    Ok(CATEGORIES
        .iter()
        .filter_map(|category| {
            let mut of_category = by_category.remove(category.key)?;
            of_category.sort_by_key(|entry| entry.day);
            Some(Section {
                category,
                counted: of_category.iter().map(|entry| entry.counted).sum(),
                entries: of_category,
            })
        })
        .collect())
}

fn sum_of(sections: &[Section], group: Group) -> i64 {
    sections
        .iter()
        .filter(|section| section.category.group == group)
        .map(|section| section.counted)
        .sum()
}

fn entries(conn: &Connection, values: Option<&YearValues>) -> rusqlite::Result<Vec<Entry>> {
    let mut all = Vec::new();
    for stored in stored_assignments(conn)? {
        if let Some(entry) = stored.entry(conn, values)? {
            all.push(entry);
        }
    }
    Ok(all)
}

/// A row of `tax_assignments`.
struct Stored {
    document: Option<i64>,
    booking: Option<i64>,
    assignment: Assignment,
    made_at: String,
    rule: Option<i64>,
}

fn stored_assignments(conn: &Connection) -> rusqlite::Result<Vec<Stored>> {
    conn.prepare("SELECT document_id, booking_id, category, share_percent, refunded_cents, labour_cents, made_at, rule_id FROM tax_assignments")?
        .query_map([], |row| {
            Ok(Stored {
                document: row.get(0)?,
                booking: row.get(1)?,
                assignment: Assignment {
                    category: row.get(2)?,
                    share_percent: row.get(3)?,
                    refunded_cents: row.get(4)?,
                    labour_cents: row.get(5)?,
                },
                made_at: row.get(6)?,
                rule: row.get(7)?,
            })
        })?
        .collect()
}

/// What an assignment is on, with the day it was paid and what was paid, positive.
struct Paid {
    on: On,
    day: Date,
    gross: i64,
    /// No booking paid it, so the day is that of the invoice.
    by_invoice_date: bool,
}

impl Stored {
    /// None for an assignment that counts nowhere: its category is not known, or what it is on has no day or no
    /// amount that can be read.
    fn entry(
        self,
        conn: &Connection,
        values: Option<&YearValues>,
    ) -> rusqlite::Result<Option<Entry>> {
        let Some(category) = category_of(&self.assignment.category) else {
            return Ok(None);
        };
        let paid = match (self.document, self.booking) {
            (Some(document), _) => paid_document(conn, document)?,
            (None, Some(booking)) => paid_booking(conn, booking)?,
            (None, None) => None,
        };
        let Some(paid) = paid else {
            return Ok(None);
        };
        let mut notes = Vec::new();
        if paid.by_invoice_date {
            notes.push(Note::YearFromInvoice);
        }
        if category.group == Group::Handwerker && self.assignment.labour_cents.is_none() {
            notes.push(Note::NoLabour);
        }
        if category.key == SPENDE
            && values.is_some_and(|values| paid.gross > values.spende_vereinfacht)
        {
            notes.push(Note::NeedsReceipt);
        }
        Ok(Some(Entry {
            on: paid.on,
            category,
            day: paid.day,
            gross: paid.gross,
            counted: counted(paid.gross, &self.assignment),
            notes,
            assignment: self.assignment,
            made_at: self.made_at,
            rule: self.rule,
        }))
    }
}

/// The year paid of a document: the first booking that paid it and still counts, else the invoice date.
fn paid_document(conn: &Connection, document: i64) -> rusqlite::Result<Option<Paid>> {
    let chosen = crate::checks::chosen_of(conn, document)?;
    let gross = chosen
        .get("gross")
        .and_then(|seen| seen.value.parse::<i64>().ok());
    let first_paid: Option<String> = conn
        .query_row(
            "SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id
             WHERE l.document_id = ?1 AND l.undone_at IS NULL AND b.replaced_by IS NULL",
            [document],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    let paid_on = first_paid.as_deref().and_then(day_of);
    let day = paid_on.or_else(|| {
        chosen
            .get("invoice_date")
            .and_then(|seen| day_of(&seen.value))
    });
    let (Some(day), Some(gross)) = (day, gross) else {
        return Ok(None);
    };
    Ok(Some(Paid {
        on: On::Document(document),
        day,
        gross: gross.abs(),
        by_invoice_date: paid_on.is_none(),
    }))
}

/// A payment counts once: a booking that no longer counts, or whose linked document is assigned and counts itself
/// (both assigned before they were linked), is left out.
fn paid_booking(conn: &Connection, booking: i64) -> rusqlite::Result<Option<Paid>> {
    let (day, cents, replaced): (String, i64, bool) = conn.query_row(
        "SELECT day, amount_cents, replaced_by IS NOT NULL FROM bookings WHERE id = ?1",
        [booking],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if replaced || counts_on_its_document(conn, booking)? {
        return Ok(None);
    }
    Ok(day_of(&day).map(|day| Paid {
        on: On::Booking(booking),
        day,
        gross: cents.abs(),
        by_invoice_date: false,
    }))
}

/// Whether a document linked to the booking is assigned and counts itself: a known category, a gross and a day.
fn counts_on_its_document(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    let assigned: Vec<(i64, String)> = conn
        .prepare(
            "SELECT l.document_id, t.category FROM links l JOIN tax_assignments t ON t.document_id = l.document_id
             WHERE l.booking_id = ?1 AND l.undone_at IS NULL",
        )?
        .query_map([booking], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (document, category) in assigned {
        if category_of(&category).is_some() && paid_document(conn, document)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn day_of(moment: &str) -> Option<Date> {
    moment.get(..LETTERS_OF_A_DAY)?.parse().ok()
}

#[cfg(test)]
mod tests;
