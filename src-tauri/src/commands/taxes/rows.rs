//! A tax year and the year beside it as the window takes them: cents as `i32` and as German text.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::commands::CommandError;
use crate::commands::id32;
use crate::commands::money::{booking_line, document_line};
use crate::money::Cents;
use crate::taxes::parts::{self, Reckoning};
use crate::taxes::shown::{self, LumpSum};
use crate::taxes::{self, On, Profile, YearValues};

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
    /// What it is: the name of the document, or the party and the day of the booking.
    pub label: String,
    pub day: String,
    pub gross: TaxAmount,
    pub counted: TaxAmount,
    pub notes: Vec<String>,
    pub category: String,
    pub reckoning: TaxReckoningRow,
    /// ISO day the assignment was made or last changed.
    pub made_at: String,
    /// The rule by sender that made it, none for the owner's own.
    pub rule: Option<super::rules::TaxEntryRule>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxSectionRow {
    pub category: TaxCategoryRow,
    pub entries: Vec<TaxEntryRow>,
    pub counted: TaxAmount,
}

/// A group of sections as the return has it, with what counts in it: for "Werbungskosten" the lump sums with the
/// documents.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxGroupRow {
    /// The label the sections carry in `category.group`.
    pub group: String,
    pub heading: String,
    pub counted: TaxAmount,
    /// The lump sums of the profile that count in it, more than nothing.
    pub lump_sums: Vec<TaxLumpRow>,
    /// Its reduction by § 35a, more than nothing.
    pub reduction: Option<TaxAmount>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxLumpRow {
    pub kind: LumpSum,
    pub amount: TaxAmount,
}

/// A part of the bar of Werbungskosten.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxBarPart {
    pub name: String,
    pub cents: i32,
}

/// The words beside the bar of Werbungskosten, and whether they are above the Arbeitnehmer-Pauschbetrag.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxPauschRow {
    pub words: String,
    pub above: bool,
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
    /// The way to work, the Homeoffice-Pauschale and each section of Werbungskosten that counts.
    pub bar_parts: Vec<TaxBarPart>,
    pub pausch: TaxPauschRow,
    /// The two lump sums in their parts, none in a year without values.
    pub commute: Option<TaxCommuteRow>,
    pub homeoffice_parts: Option<TaxHomeofficeRow>,
    /// One per month of the year, by the day paid.
    pub months: Vec<TaxMonthRow>,
    /// The entries of every section by the day paid.
    pub by_day: Vec<TaxEntryRow>,
}

/// How an entry counts in its parts. `kind` is "amount", "labour" or "noLabour".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxReckoningRow {
    pub kind: String,
    pub gross: TaxAmount,
    pub refunded: TaxAmount,
    pub labour: Option<TaxAmount>,
    pub share_percent: u32,
}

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
    /// What the employer paid towards the way, none when nothing.
    pub employer: Option<TaxAmount>,
    pub result: TaxAmount,
    pub one_rate: bool,
    pub rates_alike: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxHomeofficeRow {
    pub days: u32,
    pub per_day: TaxAmount,
    pub full: TaxAmount,
    pub max: TaxAmount,
    pub result: TaxAmount,
    pub capped: bool,
}

/// By the day paid.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxMonthRow {
    /// 1 to 12.
    pub month: u32,
    pub count: u32,
    pub gross: TaxAmount,
    pub from_invoice: u32,
}

/// A line of the year beside the next one. `kind` is "group" for the sum of a form, "section" for one section.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxBesideLineRow {
    pub kind: String,
    pub label: String,
    /// `None` for a lump sum of a year the app has no values for, and the sum of its group.
    pub earlier: Option<TaxAmount>,
    pub later: Option<TaxAmount>,
    /// The later less the earlier; `None` where both are equal or one is not known.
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

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxAssignmentRow {
    pub category: String,
    pub share_percent: u32,
    pub refunded_cents: u32,
    pub labour_cents: Option<u32>,
}

const ISO_DAY_LETTERS: usize = 10;

pub fn year_row(conn: &rusqlite::Connection, year: i32) -> Result<TaxYearRow, CommandError> {
    let found = taxes::year(conn, year).map_err(|_| CommandError::internal())?;
    let sections = found
        .sections
        .iter()
        .map(|section| section_row(conn, section))
        .collect::<Result<_, CommandError>>()?;
    let optional = |cents: Option<i64>| cents.map(amount).transpose();
    Ok(TaxYearRow {
        year,
        notice: taxes::CHECK_NOTICE.to_owned(),
        values_source: found.values.map(|values| values.source.to_owned()),
        profile: profile_row(&found.profile),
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
        groups: group_rows(&found)?,
        bar_parts: bar_part_rows(&found)?,
        pausch: pausch_row(&found),
        commute: found
            .values
            .map(|values| commute_row(&found.profile, &values))
            .transpose()?,
        homeoffice_parts: found
            .values
            .map(|values| homeoffice_row(&found.profile, &values))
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
            let difference = line
                .later
                .zip(line.earlier)
                .map(|(later, earlier)| later - earlier)
                .filter(|difference| *difference != 0);
            Ok(TaxBesideLineRow {
                kind: kind.to_owned(),
                label: label.to_owned(),
                earlier: line.earlier.map(amount).transpose()?,
                later: line.later.map(amount).transpose()?,
                difference: difference.map(signed_amount).transpose()?,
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

pub(super) fn category_row(category: &taxes::Category) -> TaxCategoryRow {
    TaxCategoryRow {
        key: category.key.to_owned(),
        label: category.label.to_owned(),
        group: category.group.label().to_owned(),
        elster: category.elster.to_owned(),
    }
}

fn section_row(
    conn: &rusqlite::Connection,
    section: &taxes::Section,
) -> Result<TaxSectionRow, CommandError> {
    Ok(TaxSectionRow {
        category: category_row(section.category),
        entries: section
            .entries
            .iter()
            .map(|entry| entry_row(conn, entry))
            .collect::<Result<_, CommandError>>()?,
        counted: amount(section.counted)?,
    })
}

fn entry_row(
    conn: &rusqlite::Connection,
    entry: &taxes::Entry,
) -> Result<TaxEntryRow, CommandError> {
    let (document, booking, label) = match entry.on {
        On::Document(id) => (Some(id32(id)?), None, document_line(conn, id)?),
        On::Booking(id) => (None, Some(id32(id)?), booking_line(conn, id)?),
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
        made_at: entry.made_at.chars().take(ISO_DAY_LETTERS).collect(),
        rule: entry
            .rule
            .map(|rule| super::rules::entry_rule(conn, rule))
            .transpose()?,
    })
}

fn reckoning_row(reckoning: Reckoning) -> Result<TaxReckoningRow, CommandError> {
    Ok(match reckoning {
        Reckoning::Amount {
            gross,
            refunded,
            share_percent,
        } => TaxReckoningRow {
            kind: "amount".to_owned(),
            gross: amount(gross)?,
            refunded: amount(refunded)?,
            labour: None,
            share_percent: count(share_percent),
        },
        Reckoning::Labour {
            labour,
            gross,
            refunded,
            share_percent,
        } => TaxReckoningRow {
            kind: "labour".to_owned(),
            gross: amount(gross)?,
            refunded: amount(refunded)?,
            labour: Some(amount(labour)?),
            share_percent: count(share_percent),
        },
        Reckoning::NoLabour { gross } => TaxReckoningRow {
            kind: "noLabour".to_owned(),
            gross: amount(gross)?,
            refunded: amount(0)?,
            labour: None,
            share_percent: 100,
        },
    })
}

fn profile_row(profile: &Profile) -> TaxProfileRow {
    TaxProfileRow {
        commute_km: count(profile.commute_km),
        commute_days: count(profile.commute_days),
        own_car: profile.own_car,
        employer_commute_cents: count(profile.employer_commute_cents),
        homeoffice_days: count(profile.homeoffice_days),
    }
}

struct Counted {
    group: taxes::Group,
    cents: i64,
}

/// The groups with a section, in the order of the return. "Werbungskosten" stands first and counts the lump sums
/// with its sections.
fn bar_part_rows(found: &taxes::Year) -> Result<Vec<TaxBarPart>, CommandError> {
    shown::bar_parts(found)
        .into_iter()
        .map(|part| {
            Ok(TaxBarPart {
                cents: amount(part.cents)?.cents,
                name: part.name,
            })
        })
        .collect()
}

fn pausch_row(found: &taxes::Year) -> TaxPauschRow {
    let pausch = shown::pausch(found);
    TaxPauschRow {
        words: pausch.words,
        above: pausch.above,
    }
}

fn group_rows(found: &taxes::Year) -> Result<Vec<TaxGroupRow>, CommandError> {
    let mut groups: Vec<Counted> = Vec::new();
    if found.werbungskosten > 0 {
        groups.push(Counted {
            group: taxes::Group::Werbungskosten,
            cents: found.werbungskosten,
        });
    }
    for section in &found.sections {
        let group = section.category.group;
        if group == taxes::Group::Werbungskosten {
            if groups.is_empty() {
                groups.push(Counted {
                    group,
                    cents: found.werbungskosten,
                });
            }
            continue;
        }
        // The Erstausbildung counts up to its cap, as its own line does.
        let section_counted = if section.category.key == taxes::ERSTAUSBILDUNG {
            found.erstausbildung
        } else {
            section.counted
        };
        match groups.iter_mut().find(|counted| counted.group == group) {
            Some(counted) => counted.cents += section_counted,
            None => groups.push(Counted {
                group,
                cents: section_counted,
            }),
        }
    }
    groups
        .into_iter()
        .map(|counted| {
            Ok(TaxGroupRow {
                lump_sums: shown::lump_sums(found, counted.group)
                    .into_iter()
                    .map(|lump| {
                        Ok(TaxLumpRow {
                            kind: lump.kind,
                            amount: amount(lump.cents)?,
                        })
                    })
                    .collect::<Result<_, CommandError>>()?,
                reduction: shown::reduction(found, counted.group)
                    .map(amount)
                    .transpose()?,
                group: counted.group.label().to_owned(),
                heading: match counted.group {
                    taxes::Group::Werbungskosten => "Anlage N · Werbungskosten".to_owned(),
                    other => other.label().to_owned(),
                },
                counted: amount(counted.cents)?,
            })
        })
        .collect()
}

fn commute_row(profile: &Profile, values: &YearValues) -> Result<TaxCommuteRow, CommandError> {
    let way = parts::commute(profile, values);
    Ok(TaxCommuteRow {
        km: count(way.km),
        days: count(way.days),
        first_km: count(way.first_km),
        first_rate: amount(way.first_rate)?,
        rest_km: count(way.rest_km),
        rest_rate: amount(way.rest_rate)?,
        full: amount(way.full)?,
        cap: way.cap.map(amount).transpose()?,
        employer: (way.employer > 0)
            .then(|| amount(way.employer))
            .transpose()?,
        result: amount(way.result)?,
        one_rate: way.one_rate,
        rates_alike: way.rates_alike,
    })
}

fn homeoffice_row(
    profile: &Profile,
    values: &YearValues,
) -> Result<TaxHomeofficeRow, CommandError> {
    let home = parts::homeoffice(profile, values);
    Ok(TaxHomeofficeRow {
        days: count(home.days),
        per_day: amount(home.per_day)?,
        full: amount(home.full)?,
        max: amount(home.max)?,
        result: amount(home.result)?,
        capped: home.capped,
    })
}

pub(super) fn amount(cents: i64) -> Result<TaxAmount, CommandError> {
    Ok(TaxAmount {
        cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
        text: Cents::new(cents).to_string(),
    })
}

/// As `amount`, a gain with its "+".
fn signed_amount(cents: i64) -> Result<TaxAmount, CommandError> {
    Ok(TaxAmount {
        cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
        text: if cents > 0 {
            format!("+{}", Cents::new(cents))
        } else {
            Cents::new(cents).to_string()
        },
    })
}

/// A count, a distance or a percent of the core is never below zero. One that is shows as 0.
fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(0)
}
