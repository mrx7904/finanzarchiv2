//! What Steuern shows of a year beside its sums: the lump sums and the reduction that stand in a group, the parts of
//! the bar of Werbungskosten, and the words of the Arbeitnehmer-Pauschbetrag beside it.

use serde::Serialize;
use specta::Type;

use super::{Group, Year};
use crate::money::Cents;

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LumpSum {
    /// The Entfernungspauschale.
    Commute,
    /// The Homeoffice-Pauschale.
    Homeoffice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lump {
    pub kind: LumpSum,
    pub cents: i64,
}

/// A part of the bar of Werbungskosten, named as the bar names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarPart {
    pub name: String,
    pub cents: i64,
}

/// The words beside the bar, and whether the Werbungskosten are above the Arbeitnehmer-Pauschbetrag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pausch {
    pub words: String,
    pub above: bool,
}

/// The lump sums of the profile that count in a group, those that come to more than nothing: the way to work and the
/// Homeoffice-Pauschale, both in Werbungskosten.
pub fn lump_sums(found: &Year, group: Group) -> Vec<Lump> {
    if group != Group::Werbungskosten {
        return Vec::new();
    }
    [
        (LumpSum::Commute, found.entfernungspauschale),
        (LumpSum::Homeoffice, found.homeoffice),
    ]
    .into_iter()
    .filter_map(|(kind, cents)| {
        cents
            .filter(|cents| *cents > 0)
            .map(|cents| Lump { kind, cents })
    })
    .collect()
}

/// The reduction by § 35a of the group it belongs to, when it comes to more than nothing.
pub fn reduction(found: &Year, group: Group) -> Option<i64> {
    match group {
        Group::Haushalt => found.haushalt_reduction,
        Group::Handwerker => found.handwerker_reduction,
        _ => None,
    }
    .filter(|cents| *cents > 0)
}

/// The way to work, the Homeoffice-Pauschale and each section of Werbungskosten, those that count more than nothing.
pub fn bar_parts(found: &Year) -> Vec<BarPart> {
    let part = |name: &str, cents: i64| BarPart {
        name: name.to_owned(),
        cents,
    };
    let lumps = lump_sums(found, Group::Werbungskosten)
        .into_iter()
        .map(|lump| match lump.kind {
            LumpSum::Commute => part("Entfernung", lump.cents),
            LumpSum::Homeoffice => part("Homeoffice", lump.cents),
        });
    let sections = found
        .sections
        .iter()
        .filter(|section| section.category.group == Group::Werbungskosten && section.counted > 0)
        .map(|section| part(section.category.label, section.counted));
    lumps.chain(sections).collect()
}

pub fn pausch(found: &Year) -> Pausch {
    let Some(above) = found.above_pauschbetrag else {
        return Pausch {
            words: format!("Für {} ist kein Pauschbetrag hinterlegt", found.year),
            above: false,
        };
    };
    if above > 0 {
        return Pausch {
            words: format!("{} über dem Pauschbetrag", Cents::new(above)),
            above: true,
        };
    }
    let below = found
        .below_pauschbetrag
        .map(|below| Cents::new(below).to_string())
        .unwrap_or_default();
    Pausch {
        words: format!("noch {below} bis zum Pauschbetrag"),
        above: false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CATEGORIES, Profile, Section, year_values};
    use super::*;

    fn year(werbungskosten_section: i64) -> Year {
        let category = CATEGORIES
            .iter()
            .find(|category| category.group == Group::Werbungskosten)
            .unwrap();
        Year {
            year: 2025,
            values: year_values(2025),
            profile: Profile::default(),
            sections: vec![Section {
                category,
                entries: Vec::new(),
                counted: werbungskosten_section,
            }],
            entfernungspauschale: Some(120_000),
            homeoffice: Some(0),
            werbungskosten: 120_000 + werbungskosten_section,
            above_pauschbetrag: Some(0),
            below_pauschbetrag: Some(3_000),
            erstausbildung: 0,
            haushalt_reduction: Some(4_000),
            handwerker_reduction: Some(0),
        }
    }

    #[test]
    fn the_lump_sums_that_count_stand_in_werbungskosten() {
        let found = year(0);
        assert_eq!(
            lump_sums(&found, Group::Werbungskosten),
            vec![Lump {
                kind: LumpSum::Commute,
                cents: 120_000
            }]
        );
        assert!(lump_sums(&found, Group::Haushalt).is_empty());
    }

    #[test]
    fn a_reduction_stands_in_its_group_when_it_is_more_than_nothing() {
        let found = year(0);
        assert_eq!(reduction(&found, Group::Haushalt), Some(4_000));
        assert_eq!(reduction(&found, Group::Handwerker), None);
        assert_eq!(reduction(&found, Group::Werbungskosten), None);
    }

    #[test]
    fn the_bar_of_werbungskosten_has_the_lump_sums_and_the_sections_that_count() {
        let found = year(5_000);
        let label = found.sections[0].category.label.to_owned();
        assert_eq!(
            bar_parts(&found),
            vec![
                BarPart {
                    name: "Entfernung".into(),
                    cents: 120_000
                },
                BarPart {
                    name: label,
                    cents: 5_000
                },
            ]
        );
        assert_eq!(bar_parts(&year(0)).len(), 1);
    }

    #[test]
    fn the_words_of_the_pauschbetrag_say_what_is_left_above_or_that_there_is_none() {
        let below = year(0);
        assert_eq!(
            pausch(&below),
            Pausch {
                words: "noch 30,00 € bis zum Pauschbetrag".into(),
                above: false
            }
        );
        let above = Year {
            above_pauschbetrag: Some(12_345),
            below_pauschbetrag: Some(0),
            ..year(0)
        };
        assert_eq!(
            pausch(&above),
            Pausch {
                words: "123,45 € über dem Pauschbetrag".into(),
                above: true
            }
        );
        let none = Year {
            values: None,
            above_pauschbetrag: None,
            below_pauschbetrag: None,
            ..year(0)
        };
        assert_eq!(
            pausch(&none).words,
            "Für 2025 ist kein Pauschbetrag hinterlegt"
        );
    }
}
