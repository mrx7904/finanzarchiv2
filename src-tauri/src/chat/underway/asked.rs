//! What a step asked, in words, in chips and as an ask over bookings, and whether it lies outside the chat's year.

use crate::chat::Asked;
use crate::chat::lookups::{Step, Tool};

/// What a step asked, for the line of steps: its query, the year it searched in and its month.
pub(super) fn asked_in_words(step: &Step, searched: Option<i32>) -> String {
    [
        step.query.clone().unwrap_or_default(),
        searched.map(|year| year.to_string()).unwrap_or_default(),
        step.month
            .map(|month| format!("{month:02}"))
            .unwrap_or_default(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

/// What a step asked, each part apart for its chips, a month by its name: its query, the year it searched in, its
/// month and the period it was compared with.
pub(super) fn asked_in_chips(step: &Step, searched: Option<i32>) -> Vec<String> {
    let month = |month: Option<i8>| {
        month
            .and_then(|month| usize::try_from(month).ok())
            .and_then(|month| crate::recurring::MONTHS.get(month.wrapping_sub(1)))
            .map(|name| (*name).to_owned())
    };
    [
        step.query.clone(),
        searched.map(|year| year.to_string()),
        month(step.month),
        step.other_year.map(|year| year.to_string()),
        month(step.other_month),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.trim().is_empty())
    .collect()
}

/// `searched` is none for bookings searched in every year.
pub(super) fn asked_over_bookings(step: &Step, searched: Option<i32>) -> Asked {
    Asked {
        tool: step.tool.clone().unwrap_or_default(),
        query: step.query.clone().unwrap_or_default(),
        year: searched,
        month: step.month,
        made_at: String::new(),
        sum_then: None,
    }
}

/// The refusal of a lookup outside the year the chat is held to, none where it is inside or has no year.
pub(super) fn outside_range(
    range: Option<i32>,
    tool: Option<Tool>,
    year: i32,
    step: &Step,
) -> Option<String> {
    range
        .filter(|range| {
            !tool.is_some_and(Tool::has_no_year)
                && (*range != year || step.other_year.is_some_and(|other| other != *range))
        })
        .map(|range| format!("außerhalb des Bereichs {range}"))
}
