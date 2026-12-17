//! The set made of a full invented archive, the chat corpus: on its fixed day, with every lookup of the chat needed,
//! and no follow-up that passes when it loses its qualifier.

use finanzarchiv2_lib::chat;
use jiff::civil::date;

use super::corpus::archive_of_the_chat_corpus;
use crate::chat::judge::Expected;
use crate::chat::set::{self, Kind};

/// Every lookup the chat offers the model, by the name the model calls it.
const LOOKUPS: [&str; 16] = [
    "einnahmen_ausgaben",
    "kategorie",
    "partei",
    "buchungen",
    "vergleich",
    "verlauf",
    "groesste",
    "rechnen",
    "dokumente",
    "gehalt",
    "regelmaessig",
    "steuern",
    "kontostand",
    "offene_rechnungen",
    "sparhinweise",
    "umbuchungen",
];

const DAY: jiff::civil::Date = date(2025, 4, 14);

#[test]
fn the_set_is_made_on_the_day_given() {
    let (_dir, path) = archive_of_the_chat_corpus();
    let conn = chat::read_only(&path).unwrap();
    let chains = set::questions(&conn, DAY).unwrap();
    let text = |id: &str| {
        chains
            .iter()
            .flatten()
            .find(|question| question.id == id)
            .map(|question| question.text.clone())
            .unwrap_or_default()
    };
    assert!(
        text("nicht_im_archiv.zukunft").contains("2027"),
        "{}",
        text("nicht_im_archiv.zukunft")
    );
    assert!(
        text("zahl.ausgaben_jahr").contains("2024"),
        "the main year is the whole year before the day: {}",
        text("zahl.ausgaben_jahr")
    );
}

#[test]
fn every_lookup_of_the_chat_is_needed_by_a_question_of_the_set_on_a_full_archive() {
    let (_dir, path) = archive_of_the_chat_corpus();
    let conn = chat::read_only(&path).unwrap();
    let chains = set::questions(&conn, DAY).unwrap();
    let needed: std::collections::BTreeSet<&str> = chains
        .iter()
        .flatten()
        .flat_map(|question| {
            question
                .needs
                .iter()
                .flat_map(|serving| serving.iter().copied())
        })
        .collect();
    let never: Vec<&str> = LOOKUPS
        .into_iter()
        .filter(|lookup| !needed.contains(lookup))
        .collect();
    assert!(never.is_empty(), "needed by no question: {never:?}");
}

#[test]
fn every_follow_up_differs_from_the_reading_that_loses_its_qualifier() {
    let (_dir, path) = archive_of_the_chat_corpus();
    let conn = chat::read_only(&path).unwrap();
    let chains = set::questions(&conn, DAY).unwrap();
    let follow_ups: Vec<_> = chains
        .iter()
        .flatten()
        .filter(|question| question.kind == Kind::FollowUp.code())
        .filter_map(|question| match &question.expected {
            Expected::Amounts { right, others } => Some((question.id.clone(), right, others)),
            _ => None,
        })
        .collect();
    assert!(follow_ups.len() >= 4, "{follow_ups:?}");
    for (id, right, others) in follow_ups {
        assert!(
            !others.is_empty(),
            "{id} names no reading that lost its qualifier"
        );
        assert!(right.iter().all(|cents| !others.contains(cents)), "{id}");
    }
}
