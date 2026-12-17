//! The reading an answer took where a word of the question has a usual one, named by code under the answer with the
//! other readings offered as questions to ask anew, never as a question back: a season, and a missing year
//! (knowledge/decision-chat.md, "Asking back").

use super::instructions::{RECKONED_SPANS, TODAY};
use super::lookups::span::{Month, Span};
use super::lookups::without_written_umlauts;
use super::{Asking, Offer, Reading};
use crate::recurring::MONTHS;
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

/// The words before a season that make it a time, "im Sommer", "über den Winter", besides the adjectives the
/// instructions reckon. Elsewhere a season's word may be a name, "Elektro Winter".
const BEFORE_A_TIME: [&str; 5] = ["im", "in", "den", "dem", "jeden"];

/// The words after a number that make it an amount.
const OF_MONEY: [&str; 3] = ["€", "eur", "euro"];

/// A quarter as the words of a question are compared.
const QUARTER: &str = "quartal";

/// The numbers of the quarters and their ordinals without an ending, the only words that name one quarter of some
/// year.
const QUARTER_NUMBERS: [&str; 4] = ["1", "2", "3", "4"];
const QUARTER_ORDINALS: [&str; 4] = ["erst", "zweit", "dritt", "viert"];

/// The years a number of the question may name.
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2999;

/// The reading the answer took of `spans`, the months its lookups read in their order: of a season the question
/// names, else of a year it leaves out where the first span lies in the year a missing one is. None where neither is,
/// and in a reply to a question back, whose sentence is the owner's choice and not the question that named the time.
pub(super) fn named(asking: &Asking<'_>, spans: &[Span]) -> Option<Reading> {
    if asking.reply.is_some() {
        return None;
    }
    let taken = *spans.first()?;
    season_of(asking, taken).or_else(|| without_a_year(asking, taken))
}

/// The season the question names as a time, read as `taken`: offered are its usual months where others were taken,
/// its other reading a month later, and the months taken a year before, each only within the year the chat is held to
/// and none that begins after today.
fn season_of(asking: &Asking<'_>, taken: Span) -> Option<Reading> {
    let (word, first, last) = SEASONS
        .into_iter()
        .find(|(word, _, _)| names_a_time(asking.question, word))?;
    let usual = usual_months(asking, taken, (first, last));
    let others = usual
        .into_iter()
        .flat_map(|usual| [usual, usual.a_month_later()])
        .chain([taken.a_year_before()]);
    let mut offered: Vec<Span> = Vec::new();
    for other in others {
        let allowed =
            asking.range.is_none_or(|year| other.within(year)) && !other.begins_after(asking.today);
        if allowed && other != taken && !offered.contains(&other) {
            offered.push(other);
        }
    }
    Some(Reading {
        taken: format!("{word} als {}", taken.label()),
        offers: offered.into_iter().map(offer).collect(),
    })
}

/// The usual months of a season, `months` its first and its last, near `taken`: of the season beginning in the year
/// `taken` ends in and of the one a year before, the one `taken` holds most of, the later where both hold alike. A
/// season that begins after today is none: the archive holds nothing of it.
fn usual_months(asking: &Asking<'_>, taken: Span, months: (i8, i8)) -> Option<Span> {
    let (first, last) = months;
    let crosses_a_year = i32::from(first > last);
    let season = |begins_in: i32| {
        Span::months(
            Month::new(begins_in, first)?,
            Month::new(begins_in + crosses_a_year, last)?,
        )
    };
    [taken.last_year(), taken.last_year() - 1]
        .into_iter()
        .filter_map(season)
        .filter(|season| !season.begins_after(asking.today))
        .max_by_key(|season| (taken.months_shared(*season), *season))
}

/// Whether the question names `season` as a time: after a word of time, after an adjective the instructions reckon
/// ("diesen Sommer", "letzten Winter"), or before a year ("Sommer 2025").
fn names_a_time(question: &str, season: &str) -> bool {
    let words = words_of(question);
    let season = compared(season);
    words.iter().enumerate().any(|(at, word)| {
        let before = at.checked_sub(1).and_then(|at| words.get(at));
        let after = words.get(at + 1);
        *word == season
            && (before.is_some_and(|before| {
                BEFORE_A_TIME.contains(&before.as_str()) || is_a_reckoned_adjective(before)
            }) || after.is_some_and(|after| is_a_year(after)))
    })
}

/// The year a question leaves out, read as the running one: named where the question names a month, a quarter or a
/// season and no year, the chat is held to no year and `taken` lies in the running year, with the same months a year
/// before offered. A span named otherwise, "in den letzten drei Monaten" or "bisher", leaves no year out.
fn without_a_year(asking: &Asking<'_>, taken: Span) -> Option<Reading> {
    let running = i32::from(asking.today.year());
    if asking.range.is_some()
        || !names_a_month_of_some_year(asking.question)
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

/// Whether the question names months that lie in some year: a month by its name, a quarter by its number ("im 2.
/// Quartal", "Q2", "zweites Quartal", "Quartal 2"), never by an adjective such as "voriges" or "laufendes", or a
/// season as a time.
fn names_a_month_of_some_year(question: &str) -> bool {
    let words = words_of(question);
    let month = MONTHS.iter().any(|name| words.contains(&compared(name)));
    let quarter = words.iter().enumerate().any(|(at, word)| {
        let numbered = |at: Option<usize>| {
            at.and_then(|at| words.get(at))
                .is_some_and(|word| QUARTER_NUMBERS.contains(&word.as_str()))
        };
        let ordinal = at
            .checked_sub(1)
            .and_then(|at| words.get(at))
            .is_some_and(|before| QUARTER_ORDINALS.contains(&stem_of(before)));
        let named = is_inflected(word, QUARTER)
            && (numbered(at.checked_sub(1)) || numbered(Some(at + 1)) || ordinal);
        let short = word
            .strip_prefix('q')
            .is_some_and(|number| QUARTER_NUMBERS.contains(&number));
        named || short
    });
    let season = SEASONS
        .iter()
        .any(|(season, _, _)| names_a_time(question, season));
    month || quarter || season
}

/// Another reading as the question that asks it: "Und für Juli bis September 2026?".
fn offer(span: Span) -> Offer {
    let label = span.label();
    Offer {
        question: format!("Und für {label}?"),
        label,
    }
}

/// Whether a word of the question is a year: four digits of a year, written apart, and no amount ("2000 €",
/// "2000€").
fn names_a_year(question: &str) -> bool {
    let words: Vec<String> = fold(question)
        .split(|letter: char| letter.is_whitespace() || letter == '/')
        .map(|word| {
            word.trim_matches(|letter: char| {
                letter.is_ascii_punctuation() || "„“”".contains(letter)
            })
            .to_owned()
        })
        .collect();
    words.iter().enumerate().any(|(at, word)| {
        is_a_year(word)
            && words
                .get(at + 1)
                .is_none_or(|next| !OF_MONEY.contains(&next.as_str()))
    })
}

fn is_a_year(word: &str) -> bool {
    word.len() == 4
        && word.chars().all(|letter| letter.is_ascii_digit())
        && word.parse().is_ok_and(|number| YEARS.contains(&number))
}

/// Whether the question names its time by the words the instructions reckon for the model: the day itself, or one of
/// their adjectives in any ending before one of their nouns, as "im letzten Monat" or "dieses Jahres". Such a span
/// leaves no year out.
fn names_a_reckoned_span(question: &str) -> bool {
    let words = words_of(question);
    words.contains(&compared(TODAY))
        || words.windows(2).any(|pair| {
            is_a_reckoned_adjective(&pair[0])
                && RECKONED_SPANS
                    .iter()
                    .any(|[_, noun]| is_inflected(&pair[1], &compared(noun)))
        })
}

/// Whether `word` is an adjective of the spans the instructions reckon, in any ending: "letzten", "diesem".
fn is_a_reckoned_adjective(word: &str) -> bool {
    RECKONED_SPANS
        .iter()
        .any(|[adjective, _]| stem_of(word) == stem_of(&compared(adjective)))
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
