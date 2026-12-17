//! The percents of an answer, a share or a change, and the check that a lookup wrote each of them or the question
//! named it.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::fixed;

/// A number before "%" or "Prozent", read whole with its thousands points or without, and its decimals: "24,4 %",
/// "+8,3 %", "100 Prozent". A sign before it is not read: a share or a change is compared without it.
static PERCENT: LazyLock<Regex> =
    LazyLock::new(|| fixed::pattern(r"(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?\s?(?:%|Prozent\b)"));

/// The hundredths of a percent one decimal stands for.
const HUNDREDTHS_OF_A_TENTH: u64 = 10;
const HUNDREDTHS_OF_A_PERCENT: u64 = 100;

/// Every percent a text names, in hundredths of a percent and without its sign: "24,4 %" is 2440, "24 %" is 2400.
pub(super) fn percents_in(text: &str) -> impl Iterator<Item = u64> + '_ {
    found_in(text).map(|(_, hundredths)| hundredths)
}

/// The percents the text names that are not in `known`, each as the text writes it.
pub(super) fn unchecked_percents(text: &str, known: &BTreeSet<u64>) -> Vec<String> {
    found_in(text)
        .filter(|(_, hundredths)| !known.contains(hundredths))
        .map(|(written, _)| written)
        .collect()
}

fn found_in(text: &str) -> impl Iterator<Item = (String, u64)> + '_ {
    PERCENT.captures_iter(text).filter_map(|found| {
        let whole: u64 = found[1].replace('.', "").parse().ok()?;
        let decimals = match found.get(2).map(|decimals| decimals.as_str()) {
            None => 0,
            Some(tenth) if tenth.len() == 1 => tenth.parse::<u64>().ok()? * HUNDREDTHS_OF_A_TENTH,
            Some(hundredths) => hundredths.parse().ok()?,
        };
        Some((
            found[0].to_owned(),
            whole
                .checked_mul(HUNDREDTHS_OF_A_PERCENT)?
                .checked_add(decimals)?,
        ))
    })
}
