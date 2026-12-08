//! The parts of a tax year: every amount that counts as the reckoning it is made of, the two lump sums
//! written out, the months of payment, the entries by the day paid and the year beside the next one. The window
//! writes them in words and computes none of them (`knowledge/conventions.md`).

use jiff::civil::Date;
use rusqlite::Connection;

use super::{
    Assignment, CATEGORIES, Category, ERSTAUSBILDUNG, Entry, Group, KM_AT_THE_FIRST_RATE, Note,
    Profile, Year, YearValues, category_of, percent_of,
};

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
        percent_of((base - refunded).max(0), share)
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
    /// The way is reckoned at one rate: it ends within the first kilometres, or the year has one rate for all.
    pub one_rate: bool,
    /// The year has one rate for every kilometre.
    pub rates_alike: bool,
}

pub fn commute(profile: &Profile, values: &YearValues) -> Commute {
    let first_km = profile.commute_km.min(KM_AT_THE_FIRST_RATE);
    let rest_km = (profile.commute_km - KM_AT_THE_FIRST_RATE).max(0);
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
        one_rate: rest_km == 0 || values.entfernung_first_20 == values.entfernung_from_21,
        rates_alike: values.entfernung_first_20 == values.entfernung_from_21,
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
    /// The days times the rate are more than the highest of the year, so the highest counts.
    pub capped: bool,
}

pub fn homeoffice(profile: &Profile, values: &YearValues) -> Homeoffice {
    let full = profile.homeoffice_days * values.homeoffice_per_day;
    Homeoffice {
        days: profile.homeoffice_days,
        per_day: values.homeoffice_per_day,
        full,
        max: values.homeoffice_max,
        result: full.min(values.homeoffice_max),
        capped: full > values.homeoffice_max,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The sum of a group, the documents and for "Werbungskosten" the lump sums with them.
    Group(Group),
    Category(&'static Category),
    Entfernungspauschale,
    Homeoffice,
}

/// None for a year the app has no values for, whose lump sums are not known: a lump sum of that year, and the sum
/// of a group that holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BesideLine {
    pub line: Line,
    pub earlier: Option<i64>,
    pub later: Option<i64>,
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

/// The year beside the next one; a year that runs or lies ahead stands beside the one before it.
pub fn beside(conn: &Connection, year: i32, today: Date) -> rusqlite::Result<Beside> {
    let running_year = i32::from(today.year());
    let (earlier, later) = if year >= running_year {
        (year - 1, year)
    } else {
        (year, year + 1)
    };
    let pair = Pair {
        earlier: super::year(conn, earlier)?,
        later: super::year(conn, later)?,
    };
    let mut lines = Vec::new();
    for group in Group::ALL {
        let of_group = pair.lines_of(group);
        if of_group.is_empty() {
            continue;
        }
        lines.push(BesideLine {
            line: Line::Group(group),
            earlier: of_group.iter().map(|line| line.earlier).sum(),
            later: of_group.iter().map(|line| line.later).sum(),
        });
        lines.extend(of_group);
    }
    Ok(Beside {
        earlier,
        later,
        running: (later == running_year).then_some(today),
        lines,
        alone: pair.alone(),
    })
}

struct Pair {
    earlier: Year,
    later: Year,
}

impl Pair {
    /// The lines of a group: for "Werbungskosten" the lump sums either year has, then every category either year has.
    fn lines_of(&self, group: Group) -> Vec<BesideLine> {
        let mut lines = Vec::new();
        if group == Group::Werbungskosten {
            lines.extend(self.lump_sums());
        }
        for category in CATEGORIES.iter().filter(|one| one.group == group) {
            let (earlier, later) = (
                counted_in(&self.earlier, category),
                counted_in(&self.later, category),
            );
            if earlier.is_none() && later.is_none() {
                continue;
            }
            // A year without an entry of the section counts nothing in it.
            lines.push(BesideLine {
                line: Line::Category(category),
                earlier: Some(earlier.unwrap_or(0)),
                later: Some(later.unwrap_or(0)),
            });
        }
        lines
    }

    fn lump_sums(&self) -> Vec<BesideLine> {
        [
            (
                Line::Entfernungspauschale,
                self.earlier.entfernungspauschale,
                self.later.entfernungspauschale,
            ),
            (
                Line::Homeoffice,
                self.earlier.homeoffice,
                self.later.homeoffice,
            ),
        ]
        .into_iter()
        .map(|(line, earlier, later)| BesideLine {
            line,
            earlier,
            later,
        })
        .filter(|line| {
            [line.earlier, line.later]
                .iter()
                .any(|sum| sum.is_some_and(|sum| sum != 0))
        })
        .collect()
    }

    fn alone(&self) -> Vec<Alone> {
        let mut alone = Vec::new();
        for group in Group::ALL {
            for category in CATEGORIES.iter().filter(|one| one.group == group) {
                match (
                    last_paid(&self.earlier, category),
                    last_paid(&self.later, category),
                ) {
                    (Some(day), None) => alone.push(Alone {
                        category,
                        has: self.earlier.year,
                        last: day,
                        lacks: self.later.year,
                    }),
                    (None, Some(day)) => alone.push(Alone {
                        category,
                        has: self.later.year,
                        last: day,
                        lacks: self.earlier.year,
                    }),
                    _ => {}
                }
            }
        }
        alone
    }
}

/// What a category counts in a year, None where the year has no entry of it.
fn counted_in(year: &Year, category: &Category) -> Option<i64> {
    year.sections
        .iter()
        .find(|section| section.category.key == category.key)
        .map(|section| {
            // The Erstausbildung counts up to its cap, as the year's own line does.
            if section.category.key == ERSTAUSBILDUNG {
                year.erstausbildung
            } else {
                section.counted
            }
        })
}

fn last_paid(year: &Year, category: &Category) -> Option<Date> {
    year.sections
        .iter()
        .find(|section| section.category.key == category.key)
        .and_then(|section| section.entries.iter().map(|entry| entry.day).max())
}
