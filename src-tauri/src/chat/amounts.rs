//! The amounts of an answer, and the check that a lookup returned each of them.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::fixed;

/// Every way an answer writes an amount: with cents, with "€", "EUR" or "Euro" after it, or "€"
/// before it. An amount without cents and without its sign of money is none, so a year or a count
/// passes.
static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    fixed::pattern(
        r"€\s?\d{1,3}(?:\.\d{3})*(?:,\d{2})?|\d{1,3}(?:\.\d{3})*(?:,\d{2})?\s?(?:€|EUR\b|Euro\b)|\d{1,3}(?:\.\d{3})*,\d{2}",
    )
});

/// The amounts an answer names that no lookup returned.
pub fn unchecked(answer: &str, amounts: &BTreeSet<String>) -> Vec<String> {
    written_in(answer)
        .filter(|amount| !amounts.contains(amount))
        .collect()
}

/// The amounts a text names, each as the lookups write theirs.
pub(super) fn written_in(text: &str) -> impl Iterator<Item = String> + '_ {
    AMOUNT
        .find_iter(text)
        .map(|found| canonical(found.as_str()))
}

/// An amount as the check compares it: without sign and spaces.
pub(super) fn without_sign(amount: &str) -> String {
    amount
        .trim_start_matches(['-', '+', '−'])
        .replace([' ', '\u{a0}'], "")
}

/// An amount of an answer as the lookups write theirs ("1.234,56€"), whatever way it was written.
fn canonical(found: &str) -> String {
    let digits: String = found
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    let digits = digits.trim_matches(['.', ',']);
    match digits.split_once(',') {
        Some((whole, cents)) => format!("{whole},{cents}€"),
        None => format!("{digits},00€"),
    }
}
