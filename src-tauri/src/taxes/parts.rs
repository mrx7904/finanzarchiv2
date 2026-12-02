//! The parts of a tax year (#92): every amount that counts as the reckoning it is made of, the two lump sums
//! written out, the months of payment, the entries by the day paid and the year beside the next one. The window
//! writes them in words and computes none of them (`knowledge/conventions.md`).

use jiff::civil::Date;
use rusqlite::Connection;

use super::{Assignment, Category, Entry, Group, Note, Profile, Year, YearValues, category_of};

/// How an entry counts, in the parts it is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reckoning {
    /// The amount, less what was paid back, times the share.
    Amount {
        gross: i64,
        refunded: i64,
        share_percent: i64,
    },
    /// Of a craftsman only the labour share with travel, at most the amount, less what was paid back, times the share.
    Labour {
        labour: i64,
        gross: i64,
        refunded: i64,
        share_percent: i64,
    },
    /// A craftsman without a labour share: nothing counts.
    NoLabour { gross: i64 },
}

/// The parts of what an entry of `gross` counts by its assignment.
pub fn reckoning(gross: i64, assignment: &Assignment) -> Reckoning {
    let craftsman = category_of(&assignment.category)
        .is_some_and(|category| category.group == Group::Handwerker);
    match (craftsman, assignment.labour_cents) {
        (false, _) => Reckoning::Amount {
            gross,
            refunded: assignment.refunded_cents,
            share_percent: assignment.share_percent,
        },
        (true, None) => Reckoning::NoLabour { gross },
        (true, Some(labour)) => Reckoning::Labour {
            labour: labour.min(gross),
            gross,
            refunded: assignment.refunded_cents,
            share_percent: assignment.share_percent,
        },
    }
}

impl Reckoning {
    /// What the parts give, reckoned from the parts alone: never below zero, rounded to the cent.
    pub fn counted(self) -> i64 {
        let (base, refunded, share) = match self {
            Reckoning::Amount {
                gross,
                refunded,
                share_percent,
            } => (gross, refunded, share_percent),
            Reckoning::Labour {
                labour,
                refunded,
                share_percent,
                ..
            } => (labour, refunded, share_percent),
            Reckoning::NoLabour { .. } => return 0,
        };
        ((base - refunded).max(0) * share + 50) / 100
    }
}

/// The Entfernungspauschale written out: the kilometres at the two rates of the year, the days, the cap without an
/// own car where it applies, and what the employer paid towards the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Commute {
    pub km: i64,
    pub days: i64,
    /// Kilometres 1 to 20 and their rate in cents.
    pub first_km: i64,
    pub first_rate: i64,
    /// Kilometres from 21 and their rate in cents.
    pub rest_km: i64,
    pub rest_rate: i64,
    pub full: i64,
    /// The highest sum without an own car, where it lowers the full sum.
    pub cap: Option<i64>,
    pub employer: i64,
    pub result: i64,
}

pub fn commute(profile: &Profile, values: &YearValues) -> Commute {
    let first_km = profile.commute_km.min(20);
    let rest_km = (profile.commute_km - 20).max(0);
    let full = (first_km * values.entfernung_first_20 + rest_km * values.entfernung_from_21)
        * profile.commute_days;
    let cap = (!profile.own_car && full > values.entfernung_max_ohne_auto)
        .then_some(values.entfernung_max_ohne_auto);
    Commute {
        km: profile.commute_km,
        days: profile.commute_days,
        first_km,
        first_rate: values.entfernung_first_20,
        rest_km,
        rest_rate: values.entfernung_from_21,
        full,
        cap,
        employer: profile.employer_commute_cents,
        result: (cap.unwrap_or(full) - profile.employer_commute_cents).max(0),
    }
}

/// The Homeoffice-Pauschale written out: the days times the rate of a day, at most the highest of the year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Homeoffice {
    pub days: i64,
    pub per_day: i64,
    pub full: i64,
    pub max: i64,
    pub result: i64,
}

pub fn homeoffice(profile: &Profile, values: &YearValues) -> Homeoffice {
    let full = profile.homeoffice_days * values.homeoffice_per_day;
    Homeoffice {
        days: profile.homeoffice_days,
        per_day: values.homeoffice_per_day,
        full,
        max: values.homeoffice_max,
        result: full.min(values.homeoffice_max),
    }
}

/// A month of the year: how many entries were paid in it and their amount, and how many of them stand in it by the
/// invoice date because no payment was found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaidMonth {
    pub count: u32,
    pub gross: i64,
    pub from_invoice: u32,
}

impl Year {
    /// Every entry of every section, by the day paid; on one day in the order of the sections.
    pub fn by_day(&self) -> Vec<&Entry> {
        let mut all: Vec<&Entry> = self
            .sections
            .iter()
            .flat_map(|section| section.entries.iter())
            .collect();
        all.sort_by_key(|entry| entry.day);
        all
    }

    /// The twelve months of the year by the day paid.
    pub fn months(&self) -> [PaidMonth; 12] {
        let mut months = [PaidMonth::default(); 12];
        for entry in self.sections.iter().flat_map(|section| &section.entries) {
            let month = &mut months[usize::from(entry.day.month().unsigned_abs()) - 1];
            month.count += 1;
            month.gross += entry.gross;
            if entry.notes.contains(&Note::YearFromInvoice) {
                month.from_invoice += 1;
            }
        }
        months
    }
}

/// A line of the year beside the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The sum of a group, the documents and for "Werbungskosten" the lump sums with them.
    Group(Group),
    Category(&'static Category),
    Entfernungspauschale,
    Homeoffice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BesideLine {
    pub line: Line,
    pub earlier: i64,
    pub later: i64,
}

/// A section with a document in one of the two years and none in the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alone {
    pub category: &'static Category,
    /// The year that has it, and the day its last entry was paid there.
    pub has: i32,
    pub last: Date,
    pub lacks: i32,
}

/// Two years side by side, section by section. Nothing is forecast: a running year stands with what it holds so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beside {
    pub earlier: i32,
    pub later: i32,
    /// Today, when the later year is still running.
    pub running: Option<Date>,
    pub lines: Vec<BesideLine>,
    pub alone: Vec<Alone>,
}

const GROUPS: [Group; 5] = [
    Group::Werbungskosten,
    Group::Sonderausgaben,
    Group::Belastungen,
    Group::Haushalt,
    Group::Handwerker,
];

/// The year beside the next one; a year that runs or lies ahead stands beside the one before it.
pub fn beside(conn: &Connection, year: i32, today: Date) -> rusqlite::Result<Beside> {
    let now = i32::from(today.year());
    let (earlier, later) = if year >= now {
        (year - 1, year)
    } else {
        (year, year + 1)
    };
    let first = super::year(conn, earlier)?;
    let second = super::year(conn, later)?;
    let counted = |year: &Year, category: &Category| -> Option<i64> {
        year.sections
            .iter()
            .find(|section| section.category.key == category.key)
            // The Erstausbildung counts up to its cap, as the year's own line does (#128).
            .map(|section| {
                if section.category.key == "erstausbildung" {
                    year.erstausbildung
                } else {
                    section.counted
                }
            })
    };
    let mut lines = Vec::new();
    let mut alone = Vec::new();
    for group in GROUPS {
        let mut inner = Vec::new();
        if group == Group::Werbungskosten {
            for (line, a, b) in [
                (
                    Line::Entfernungspauschale,
                    first.entfernungspauschale,
                    second.entfernungspauschale,
                ),
                (Line::Homeoffice, first.homeoffice, second.homeoffice),
            ] {
                let (a, b) = (a.unwrap_or(0), b.unwrap_or(0));
                if a != 0 || b != 0 {
                    inner.push(BesideLine {
                        line,
                        earlier: a,
                        later: b,
                    });
                }
            }
        }
        for category in super::CATEGORIES.iter().filter(|one| one.group == group) {
            let (a, b) = (counted(&first, category), counted(&second, category));
            if a.is_none() && b.is_none() {
                continue;
            }
            inner.push(BesideLine {
                line: Line::Category(category),
                earlier: a.unwrap_or(0),
                later: b.unwrap_or(0),
            });
            let last = |year: &Year| {
                year.sections
                    .iter()
                    .find(|section| section.category.key == category.key)
                    .and_then(|section| section.entries.iter().map(|entry| entry.day).max())
            };
            match (last(&first), last(&second)) {
                (Some(day), None) => alone.push(Alone {
                    category,
                    has: earlier,
                    last: day,
                    lacks: later,
                }),
                (None, Some(day)) => alone.push(Alone {
                    category,
                    has: later,
                    last: day,
                    lacks: earlier,
                }),
                _ => {}
            }
        }
        if inner.is_empty() {
            continue;
        }
        lines.push(BesideLine {
            line: Line::Group(group),
            earlier: inner.iter().map(|line| line.earlier).sum(),
            later: inner.iter().map(|line| line.later).sum(),
        });
        lines.extend(inner);
    }
    Ok(Beside {
        earlier,
        later,
        running: (later == now).then_some(today),
        lines,
        alone,
    })
}
