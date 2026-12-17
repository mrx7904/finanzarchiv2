//! The counts of an answer, and the check that a lookup wrote each of them or the question named it.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::fixed;

/// A whole number directly before a German word that counts things of an archive: "160 Buchungen", "3 Monate",
/// "14-mal". The number is read whole, with its thousands points or without.
static COUNT: LazyLock<Regex> = LazyLock::new(|| {
    fixed::pattern(
        r"(\d{1,3}(?:\.\d{3})+|\d+)(?:\s+|-)(Buchung(?:en)?|Zahlung(?:en)?|Rechnung(?:en)?|Dokument(?:e|en)?|Monat(?:e|en)?|Umbuchung(?:en)?|Überweisung(?:en)?|Lastschrift(?:en)?|[Mm]al)\b",
    )
});

/// Every whole number of a text, with its thousands points or without.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| fixed::pattern(r"\d{1,3}(?:\.\d{3})+|\d+"));

/// The months of a year: a count of months up to it is said of the calendar, as "über 12 Monate", and no lookup
/// counts it.
const MONTHS_OF_A_YEAR: u64 = 12;

/// The counts the text names that no lookup wrote and the question does not name, each as the text writes it.
pub fn unchecked_counts(text: &str, known: &BTreeSet<u64>, question: &str) -> Vec<String> {
    let asked: BTreeSet<u64> = NUMBER
        .find_iter(question)
        .filter_map(|number| whole(number.as_str()))
        .collect();
    COUNT
        .captures_iter(text)
        .filter(|found| {
            found
                .get(0)
                .is_some_and(|whole| stands_alone(text, whole.start()))
        })
        .filter_map(|found| {
            let count = whole(&found[1])?;
            let of_the_calendar = found[2].starts_with("Monat") && count <= MONTHS_OF_A_YEAR;
            let checked = known.contains(&count) || asked.contains(&count) || of_the_calendar;
            (!checked).then(|| found[0].to_owned())
        })
        .collect()
}

/// Whether a number found at `at` begins there, and is no end of a day, an amount or a longer number.
fn stands_alone(text: &str, at: usize) -> bool {
    !text[..at]
        .chars()
        .next_back()
        .is_some_and(|before| before.is_ascii_digit() || matches!(before, '.' | ','))
}

fn whole(written: &str) -> Option<u64> {
    written.replace('.', "").parse().ok()
}
