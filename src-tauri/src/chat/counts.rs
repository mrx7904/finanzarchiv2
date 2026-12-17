//! The counts of an answer, and the check that a lookup wrote each of them or the question named it.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::fixed;

/// A whole number before a German word that counts things of an archive, directly or after up to two words that
/// describe them: "160 Buchungen", "3 Monate", "9-mal", "5 offene Rechnungen". The number is read whole, with its
/// thousands points or without.
static COUNT: LazyLock<Regex> = LazyLock::new(|| {
    fixed::pattern(
        r"(\d{1,3}(?:\.\d{3})+|\d+)((?:\s+[a-zäöüß]+){0,2}?)(?:\s+|-)(Buchung(?:en)?|Zahlung(?:en)?|Rechnung(?:en)?|Dokument(?:e|en)?|Monat(?:e|en)?|Umbuchung(?:en)?|Überweisung(?:en)?|Lastschrift(?:en)?|[Mm]al)\b",
    )
});

/// The endings of a word that describes the things counted after a number: "offene", "laufenden", "weitere".
const DESCRIBING: [&str; 5] = ["e", "en", "er", "es", "em"];

/// Words with such an ending that do not describe what is counted but stand between a number and a noun of their own,
/// as in "2024 keine Buchungen" or "2026 jeden Monat".
const NOT_DESCRIBING: [&str; 52] = [
    "aber", "alle", "allen", "aller", "alles", "beide", "beiden", "dem", "den", "der", "des",
    "die", "diese", "diesem", "diesen", "dieser", "dieses", "eine", "einem", "einen", "einer",
    "eines", "einige", "einigen", "ihre", "je", "jede", "jedem", "jeden", "jeder", "jedes",
    "keine", "keinem", "keinen", "keiner", "keines", "mehrere", "meine", "meinen", "oder", "ohne",
    "seine", "solche", "sowie", "unter", "viele", "vielen", "weder", "welche", "welchen", "wenige",
    "wieder",
];

/// The years a number with words between it and a noun is taken for: "im März 2025 erste Buchung".
const YEARS: std::ops::RangeInclusive<u64> = 1900..=2199;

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
        .filter(|found| found[2].is_empty() || describes(&found[1], &found[2]))
        .filter_map(|found| {
            let count = whole(&found[1])?;
            let of_the_calendar = found[3].starts_with("Monat") && count <= MONTHS_OF_A_YEAR;
            let checked = known.contains(&count) || asked.contains(&count) || of_the_calendar;
            (!checked).then(|| found[0].to_owned())
        })
        .collect()
}

/// Whether the words between a number and a noun describe what it counts, so the number is a count of it, and the
/// number is no year.
fn describes(number: &str, between: &str) -> bool {
    let a_year = number.len() == 4 && whole(number).is_some_and(|number| YEARS.contains(&number));
    !a_year
        && between.split_whitespace().all(|word| {
            DESCRIBING.iter().any(|ending| word.ends_with(ending))
                && !NOT_DESCRIBING.contains(&word)
        })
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
