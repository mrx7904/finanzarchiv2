//! The commands of the taxes (#41): the categories, assigning a document or a booking, the tax
//! profile of a year, and what a year collects by form and section. Cents as `i32` and as German
//! text. Every result carries the notice that the owner checks it himself.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::money::Cents;
use crate::taxes::parts::{self, Reckoning};
use crate::taxes::{self, Assignment, On, Profile, TaxError};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxCategoryRow {
    pub key: String,
    pub label: String,
    pub group: String,
    /// Form and section as ELSTER shows them, never a line number.
    pub elster: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxAmount {
    pub cents: i32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxEntryRow {
    pub document: Option<u32>,
    pub booking: Option<u32>,
    /// What it is: the name of the document, or the party and the day of the booking (#58).
    pub label: String,
    pub day: String,
    pub gross: TaxAmount,
    pub counted: TaxAmount,
    pub notes: Vec<String>,
    /// The key of its section, for the entries by the day paid.
    pub category: String,
    pub reckoning: TaxReckoningRow,
    /// ISO day the assignment was made or last changed.
    pub made_at: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxSectionRow {
    pub category: TaxCategoryRow,
    pub entries: Vec<TaxEntryRow>,
    pub counted: TaxAmount,
}

/// A group of sections as the return has it, with what counts in it (#92): for "Werbungskosten" the lump sums with
/// the documents.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxGroupRow {
    /// The label the sections carry in `category.group`.
    pub group: String,
    /// The heading of the form.
    pub heading: String,
    pub counted: TaxAmount,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxProfileRow {
    pub commute_km: u32,
    pub commute_days: u32,
    pub own_car: bool,
    pub employer_commute_cents: u32,
    pub homeoffice_days: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxYearRow {
    pub year: i32,
    pub notice: String,
    /// Where the values of the year come from; `None` when the app has none for it.
    pub values_source: Option<String>,
    pub profile: TaxProfileRow,
    pub sections: Vec<TaxSectionRow>,
    pub entfernungspauschale: Option<TaxAmount>,
    pub homeoffice: Option<TaxAmount>,
    pub werbungskosten: TaxAmount,
    pub pauschbetrag: Option<TaxAmount>,
    pub above_pauschbetrag: Option<TaxAmount>,
    pub erstausbildung: TaxAmount,
    pub haushalt_reduction: Option<TaxAmount>,
    pub handwerker_reduction: Option<TaxAmount>,
    pub below_pauschbetrag: Option<TaxAmount>,
    /// The groups with a section, in the order of the return.
    pub groups: Vec<TaxGroupRow>,
    /// The two lump sums in their parts, none in a year without values (#92).
    pub commute: Option<TaxCommuteRow>,
    pub homeoffice_parts: Option<TaxHomeofficeRow>,
    /// The twelve months by the day paid.
    pub months: Vec<TaxMonthRow>,
    /// The entries of every section by the day paid.
    pub by_day: Vec<TaxEntryRow>,
}

/// How an entry counts in its parts (#92): "amount", "labour" or "noLabour". The window writes it in one line.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxReckoningRow {
    pub kind: String,
    pub gross: TaxAmount,
    pub refunded: TaxAmount,
    pub labour: Option<TaxAmount>,
    pub share_percent: u32,
}

/// The Entfernungspauschale in its parts (#92).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxCommuteRow {
    pub km: u32,
    pub days: u32,
    pub first_km: u32,
    pub first_rate: TaxAmount,
    pub rest_km: u32,
    pub rest_rate: TaxAmount,
    pub full: TaxAmount,
    pub cap: Option<TaxAmount>,
    pub employer: TaxAmount,
    pub result: TaxAmount,
}

/// The Homeoffice-Pauschale in its parts (#92).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxHomeofficeRow {
    pub days: u32,
    pub per_day: TaxAmount,
    pub full: TaxAmount,
    pub max: TaxAmount,
    pub result: TaxAmount,
}

/// A month of the year by the day paid (#92).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxMonthRow {
    /// 1 to 12.
    pub month: u32,
    pub count: u32,
    pub gross: TaxAmount,
    pub from_invoice: u32,
}

/// A line of the year beside the next one (#92): "group" for the sum of a form, "section" for one section.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxBesideLineRow {
    pub kind: String,
    pub label: String,
    pub earlier: TaxAmount,
    pub later: TaxAmount,
    /// The later less the earlier; `None` where both are equal.
    pub difference: Option<TaxAmount>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxAloneRow {
    pub label: String,
    pub has: i32,
    pub lacks: i32,
    /// ISO day of the last entry in the year that has it.
    pub last: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxBesideRow {
    pub earlier: i32,
    pub later: i32,
    /// ISO day of today, when the later year still runs.
    pub running: Option<String>,
    pub lines: Vec<TaxBesideLineRow>,
    pub alone: Vec<TaxAloneRow>,
}

#[derive(Debug, Clone, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxAssignmentInput {
    pub document: Option<u32>,
    pub booking: Option<u32>,
    pub category: String,
    pub share_percent: u32,
    pub refunded_cents: u32,
    pub labour_cents: Option<u32>,
}

fn amount(cents: i64) -> Result<TaxAmount, CommandError> {
    Ok(TaxAmount {
        cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
        text: Cents::new(cents).to_string(),
    })
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

fn category_row(category: &taxes::Category) -> TaxCategoryRow {
    TaxCategoryRow {
        key: category.key.to_owned(),
        label: category.label.to_owned(),
        group: category.group.label().to_owned(),
        elster: category.elster.to_owned(),
    }
}

fn on(document: Option<u32>, booking: Option<u32>) -> Result<On, CommandError> {
    match (document, booking) {
        (Some(document), None) => Ok(On::Document(i64::from(document))),
        (None, Some(booking)) => Ok(On::Booking(i64::from(booking))),
        _ => Err(CommandError::not_found()),
    }
}

fn tax_error(error: TaxError) -> CommandError {
    match error {
        TaxError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    run(ready.connection())
}

#[tauri::command(async)]
#[specta::specta]
pub fn tax_categories() -> Vec<TaxCategoryRow> {
    taxes::CATEGORIES.iter().map(category_row).collect()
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

fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn reckoning_row(parts: Reckoning) -> Result<TaxReckoningRow, CommandError> {
    let (kind, gross, refunded, labour, share) = match parts {
        Reckoning::Amount {
            gross,
            refunded,
            share_percent,
        } => ("amount", gross, refunded, None, share_percent),
        Reckoning::Labour {
            labour,
            gross,
            refunded,
            share_percent,
        } => ("labour", gross, refunded, Some(labour), share_percent),
        Reckoning::NoLabour { gross } => ("noLabour", gross, 0, None, 100),
    };
    Ok(TaxReckoningRow {
        kind: kind.to_owned(),
        gross: amount(gross)?,
        refunded: amount(refunded)?,
        labour: labour.map(amount).transpose()?,
        share_percent: count(share),
    })
}

fn entry_row(
    conn: &rusqlite::Connection,
    entry: &taxes::Entry,
) -> Result<TaxEntryRow, CommandError> {
    let (document, booking, label) = match entry.on {
        On::Document(id) => (
            Some(id32(id)?),
            None,
            super::money::document_line(conn, id)?,
        ),
        On::Booking(id) => (None, Some(id32(id)?), super::money::booking_line(conn, id)?),
    };
    Ok(TaxEntryRow {
        document,
        booking,
        label,
        day: entry.day.to_string(),
        gross: amount(entry.gross)?,
        counted: amount(entry.counted)?,
        notes: entry
            .notes
            .iter()
            .map(|note| note.text().to_owned())
            .collect(),
        category: entry.category.key.to_owned(),
        reckoning: reckoning_row(parts::reckoning(entry.gross, &entry.assignment))?,
        made_at: entry.made_at.chars().take(10).collect(),
    })
}

pub fn year_row(conn: &rusqlite::Connection, year: i32) -> Result<TaxYearRow, CommandError> {
    let found = taxes::year(conn, year).map_err(|_| CommandError::internal())?;
    let sections = found
        .sections
        .iter()
        .map(|section| {
            Ok(TaxSectionRow {
                category: category_row(section.category),
                entries: section
                    .entries
                    .iter()
                    .map(|entry| entry_row(conn, entry))
                    .collect::<Result<_, CommandError>>()?,
                counted: amount(section.counted)?,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let optional = |cents: Option<i64>| cents.map(amount).transpose();
    let profile = found.profile;
    let small = |value: i64| u32::try_from(value).unwrap_or(0);
    Ok(TaxYearRow {
        year,
        notice: taxes::CHECK_NOTICE.to_owned(),
        values_source: found.values.map(|values| values.source.to_owned()),
        profile: TaxProfileRow {
            commute_km: small(profile.commute_km),
            commute_days: small(profile.commute_days),
            own_car: profile.own_car,
            employer_commute_cents: small(profile.employer_commute_cents),
            homeoffice_days: small(profile.homeoffice_days),
        },
        sections,
        entfernungspauschale: optional(found.entfernungspauschale)?,
        homeoffice: optional(found.homeoffice)?,
        werbungskosten: amount(found.werbungskosten)?,
        pauschbetrag: optional(found.values.map(|values| values.arbeitnehmer_pauschbetrag))?,
        above_pauschbetrag: optional(found.above_pauschbetrag)?,
        erstausbildung: amount(found.erstausbildung)?,
        haushalt_reduction: optional(found.haushalt_reduction)?,
        handwerker_reduction: optional(found.handwerker_reduction)?,
        below_pauschbetrag: optional(found.below_pauschbetrag)?,
        groups: {
            let mut groups: Vec<(taxes::Group, i64)> = Vec::new();
            if found.werbungskosten > 0 {
                groups.push((taxes::Group::Werbungskosten, found.werbungskosten));
            }
            for section in &found.sections {
                let group = section.category.group;
                if group == taxes::Group::Werbungskosten {
                    if groups.is_empty() {
                        groups.push((group, found.werbungskosten));
                    }
                    continue;
                }
                // The Erstausbildung counts up to its cap, as its own line does (#128).
                let section_counted = if section.category.key == "erstausbildung" {
                    found.erstausbildung
                } else {
                    section.counted
                };
                match groups.iter_mut().find(|(one, _)| *one == group) {
                    Some((_, counted)) => *counted += section_counted,
                    None => groups.push((group, section_counted)),
                }
            }
            groups
                .into_iter()
                .map(|(group, counted)| {
                    Ok(TaxGroupRow {
                        group: group.label().to_owned(),
                        heading: match group {
                            taxes::Group::Werbungskosten => "Anlage N · Werbungskosten".to_owned(),
                            other => other.label().to_owned(),
                        },
                        counted: amount(counted)?,
                    })
                })
                .collect::<Result<_, CommandError>>()?
        },
        commute: found
            .values
            .map(|values| {
                let way = parts::commute(&found.profile, &values);
                Ok::<_, CommandError>(TaxCommuteRow {
                    km: count(way.km),
                    days: count(way.days),
                    first_km: count(way.first_km),
                    first_rate: amount(way.first_rate)?,
                    rest_km: count(way.rest_km),
                    rest_rate: amount(way.rest_rate)?,
                    full: amount(way.full)?,
                    cap: way.cap.map(amount).transpose()?,
                    employer: amount(way.employer)?,
                    result: amount(way.result)?,
                })
            })
            .transpose()?,
        homeoffice_parts: found
            .values
            .map(|values| {
                let home = parts::homeoffice(&found.profile, &values);
                Ok::<_, CommandError>(TaxHomeofficeRow {
                    days: count(home.days),
                    per_day: amount(home.per_day)?,
                    full: amount(home.full)?,
                    max: amount(home.max)?,
                    result: amount(home.result)?,
                })
            })
            .transpose()?,
        months: found
            .months()
            .iter()
            .zip(1..)
            .map(|(month, number)| {
                Ok(TaxMonthRow {
                    month: number,
                    count: month.count,
                    gross: amount(month.gross)?,
                    from_invoice: month.from_invoice,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        by_day: found
            .by_day()
            .into_iter()
            .map(|entry| entry_row(conn, entry))
            .collect::<Result<_, CommandError>>()?,
    })
}

/// What a tax year collects.
#[tauri::command(async)]
#[specta::specta]
pub fn tax_year(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    year: i32,
) -> Result<TaxYearRow, CommandError> {
    super::read(&reading, &archive, |conn| year_row(conn, year))
}

pub fn beside_row(
    conn: &rusqlite::Connection,
    year: i32,
    today: jiff::civil::Date,
) -> Result<TaxBesideRow, CommandError> {
    let found = parts::beside(conn, year, today).map_err(|_| CommandError::internal())?;
    let lines = found
        .lines
        .iter()
        .map(|line| {
            let (kind, label) = match line.line {
                parts::Line::Group(group) => ("group", group.label()),
                parts::Line::Category(category) => ("section", category.label),
                parts::Line::Entfernungspauschale => ("section", "Entfernungspauschale"),
                parts::Line::Homeoffice => ("section", "Homeoffice-Pauschale"),
            };
            let difference = line.later - line.earlier;
            Ok(TaxBesideLineRow {
                kind: kind.to_owned(),
                label: label.to_owned(),
                earlier: amount(line.earlier)?,
                later: amount(line.later)?,
                difference: (difference != 0)
                    .then(|| {
                        Ok::<_, CommandError>(TaxAmount {
                            cents: i32::try_from(difference)
                                .map_err(|_| CommandError::internal())?,
                            text: if difference > 0 {
                                format!("+{}", Cents::new(difference))
                            } else {
                                Cents::new(difference).to_string()
                            },
                        })
                    })
                    .transpose()?,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    Ok(TaxBesideRow {
        earlier: found.earlier,
        later: found.later,
        running: found.running.map(|day| day.to_string()),
        lines,
        alone: found
            .alone
            .iter()
            .map(|one| TaxAloneRow {
                label: one.category.label.to_owned(),
                has: one.has,
                lacks: one.lacks,
                last: one.last.to_string(),
            })
            .collect(),
    })
}

/// The year beside the next one, section by section with the difference (#92); a running year beside the one before.
#[tauri::command(async)]
#[specta::specta]
pub fn tax_beside(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    year: i32,
) -> Result<TaxBesideRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        beside_row(conn, year, super::recurring::today())
    })
}

/// The assignment of a document or a booking as it stands, for "Zuordnung ändern …" (#128).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxAssignmentRow {
    pub category: String,
    pub share_percent: u32,
    pub refunded_cents: u32,
    pub labour_cents: Option<u32>,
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
        let cents = |n: i64| u32::try_from(n).map_err(|_| CommandError::internal());
        taxes::assignment_of(conn, target)
            .map_err(|_| CommandError::internal())?
            .map(|found| {
                Ok(TaxAssignmentRow {
                    category: found.category,
                    share_percent: cents(found.share_percent)?,
                    refunded_cents: cents(found.refunded_cents)?,
                    labour_cents: found.labour_cents.map(cents).transpose()?,
                })
            })
            .transpose()
    })
}

/// Assigns a document or a booking, or changes its assignment.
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
    with_ready(&archive, |conn| {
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
    with_ready(&archive, |conn| {
        taxes::unassign(conn, target).map_err(|_| CommandError::internal())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn set_tax_profile(
    archive: State<'_, Arc<Mutex<Opened>>>,
    year: i32,
    profile: TaxProfileRow,
) -> Result<(), CommandError> {
    let profile = Profile {
        commute_km: i64::from(profile.commute_km),
        commute_days: i64::from(profile.commute_days),
        own_car: profile.own_car,
        employer_commute_cents: i64::from(profile.employer_commute_cents),
        homeoffice_days: i64::from(profile.homeoffice_days),
    };
    with_ready(&archive, |conn| {
        taxes::set_profile(conn, year, &profile, jiff::Timestamp::now())
            .map_err(|_| CommandError::internal())
    })
}
