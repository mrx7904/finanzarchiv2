//! The reading an answer took where a word of the question has a usual one, named by code under the answer with the
//! other readings offered as questions to ask anew, never as a question back: a season, and a missing year
//! (knowledge/decision-chat.md, "Asking back").

use super::instructions::{RECKONED_SPANS, TODAY};
use super::lookups::span::{Month, Span};
use super::lookups::without_written_umlauts;
use super::{Asking, Offer, Reading};
use crate::search::quick::fold;

/// The seasons by their German words, each with its usual first and last month. Winter begins in December of the
/// year before the year it ends in. No other calendar word has one usual reading.
const SEASONS: [(&str, i8, i8); 5] = [
    ("Frühling", 3, 5),
    ("Frühjahr", 3, 5),
    ("Sommer", 6, 8),
    ("Herbst", 9, 11),
    ("Winter", 12, 2),
];

/// The years a number of the question may name.
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2999;

/// The reading the answer took of `spans`, the months its lookups read in their order: of a season the question
/// names, else of a year it leaves out where the first span lies in the year a missing one is. None where neither is.
pub(super) fn named(asking: &Asking<'_>, spans: &[Span]) -> Option<Reading> {
    let taken = *spans.first()?;
    season_of(asking.question, taken).or_else(|| without_a_year(asking, taken))
}

/// The season the question names read as `taken`: offered are its usual months where others were taken, its other
/// reading a month later, and the months taken a year before.
fn season_of(question: &str, taken: Span) -> Option<Reading> {
    let (word, first, last) = SEASONS
        .into_iter()
        .find(|(word, _, _)| words_of(question).contains(&compared(word)))?;
    let begins_in = taken.last_year() - i32::from(first > last);
    let usual = Span::months(
        Month::new(begins_in, first)?,
        Month::new(taken.last_year(), last)?,
    )?;
    let mut offered: Vec<Span> = Vec::new();
    for other in [usual, usual.a_month_later(), taken.a_year_before()] {
        if other != taken && !offered.contains(&other) {
            offered.push(other);
        }
    }
    Some(Reading {
        taken: format!("{word} als {}", taken.label()),
        offers: offered.into_iter().map(offer).collect(),
    })
}

/// The year a question leaves out, read as the running one: named where the chat is held to no year and `taken` lies
/// in the running year, with the same months a year before offered.
fn without_a_year(asking: &Asking<'_>, taken: Span) -> Option<Reading> {
    let running = i32::from(asking.today.year());
    if asking.range.is_some()
        || names_a_year(asking.question)
        || names_a_reckoned_span(asking.question)
        || !taken.within(running)
    {
        return None;
    }
    Some(Reading {
        taken: format!("ohne Jahr als {}", taken.label()),
        offers: vec![offer(taken.a_year_before())],
    })
}

/// Another reading as the question that asks it: "Und für Juli bis September 2026?".
fn offer(span: Span) -> Offer {
    let label = span.label();
    Offer {
        question: format!("Und für {label}?"),
        label,
    }
}

/// Whether a number of the question is a year.
fn names_a_year(question: &str) -> bool {
    question
        .split(|letter: char| !letter.is_ascii_digit())
        .filter_map(|number| number.parse::<i32>().ok())
        .any(|number| YEARS.contains(&number))
}

/// Whether the question names its time by the words the instructions reckon for the model: the day itself, or one of
/// their adjectives in any ending before one of their nouns, as "im letzten Monat" or "dieses Jahres". Such a span
/// leaves no year out.
fn names_a_reckoned_span(question: &str) -> bool {
    let words = words_of(question);
    words.contains(&compared(TODAY))
        || words.windows(2).any(|pair| {
            RECKONED_SPANS.iter().any(|[adjective, _]| {
                stem_of(&pair[0]) == stem_of(&compared(adjective))
                    && RECKONED_SPANS
                        .iter()
                        .any(|[_, noun]| is_inflected(&pair[1], &compared(noun)))
            })
        })
}

/// An adjective without its ending: "letzt" of "letzten", "dies" of "dieses".
fn stem_of(adjective: &str) -> &str {
    ["er", "es", "en", "em", "e"]
        .into_iter()
        .find_map(|ending| adjective.strip_suffix(ending))
        .unwrap_or(adjective)
}

/// Whether `word` is `noun` or its genitive: "jahr", "jahres", "monats".
fn is_inflected(word: &str, noun: &str) -> bool {
    word.strip_prefix(noun)
        .is_some_and(|ending| ["", "s", "es"].contains(&ending))
}

/// The words of a text as they are compared: folded, without written umlauts.
fn words_of(text: &str) -> Vec<String> {
    compared(text)
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn compared(text: &str) -> String {
    without_written_umlauts(&fold(text))
}
