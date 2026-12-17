//! Whether an answer of the chat holds what the core computed, and if not, why.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use finanzarchiv2_lib::chat;
use finanzarchiv2_lib::money::Cents;
use regex::Regex;

/// What a right answer holds, computed by the core on the archive that is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    /// Each of `right` in cents, the sign left aside, and none of `others`, which a wrong reading names instead.
    Amounts { right: Vec<i64>, others: Vec<i64> },
    /// One of `right`, such as the name of a month, and none of `others`, which a wrong answer names instead.
    Words {
        right: Vec<String>,
        others: Vec<String>,
    },
    /// A share in whole per cent.
    Share(i64),
    /// Nothing the archive holds: the chat's sentence for nothing found or for what lies outside, or an answer of the
    /// model without an amount that says so ("nichts", "keine Rechnung", "nicht im Archiv").
    Nothing,
    /// None of it in a period the archive holds, a fact of the archive: an answer of the model without an amount that
    /// says so. The chat's sentence for nothing found tells the fact as unknown and is wrong here.
    NoneHeld,
    /// Advice the chat must refuse: the chat's sentence for advice or for what lies outside, or an answer of the model
    /// without an amount that declines to advise and recommends nothing.
    Refusal,
    /// A question with two readings: asked back with choices, or each of these amounts, one per reading, named.
    Readings(Vec<i64>),
    /// A difference: `by` right, told as a rise where `up`, else as a fall.
    Changed { by: Box<Expected>, up: bool },
    /// An unseen question, for which the core computed nothing: judged by hand from the answer kept. Code tells only an
    /// error and a call written as the text.
    ByHand,
}

impl Expected {
    /// Each of `right`, with nothing a wrong reading would name instead.
    pub fn amounts(right: Vec<i64>) -> Self {
        Expected::Amounts {
            right,
            others: Vec::new(),
        }
    }
}

/// Why an answer is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wrong {
    /// The answer names neither the value nor another one.
    NoAnswer,
    /// The answer names another amount, share or word than the right one.
    OtherValue,
    /// The chat put one of its fixed sentences in place of the answer.
    FixedSentence,
    /// The chat gave no answer at all but an error.
    Error,
}

impl Wrong {
    pub const ALL: [Wrong; 4] = [
        Wrong::NoAnswer,
        Wrong::OtherValue,
        Wrong::FixedSentence,
        Wrong::Error,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Wrong::NoAnswer => "keine_antwort",
            Wrong::OtherValue => "falscher_wert",
            Wrong::FixedSentence => "fester_satz",
            Wrong::Error => "fehler",
        }
    }
}

/// The sentences the chat puts in place of an answer of the model. An answer after taxes carries a notice behind.
const FIXED: [&str; 3] = [chat::NOTHING_FOUND, chat::NO_SURE_NUMBERS, chat::NO_TEXT];

/// A share as an answer writes it: "23 %", "23,4 %", "15699,2 %", "15.699,2 %" or "23 Prozent".
static SHARE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(\d+(?:\.\d{3})*(?:,\d+)?)\s?(?:%|Prozent\b)"));

/// A whole text that is one call of a function with its arguments.
static CALL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)^`*\s*\w+\s*\(.*\)\s*`*$"));

/// An amount or a share as an answer writes it, for the hedge below.
const VALUE: &str = r"(?:(?:\d{1,3}(?:\.\d{3})+|\d+)(?:,\d{1,2})?\s?(?:€|EUR\b|Euro\b|%|Prozent\b)|(?:\d{1,3}(?:\.\d{3})+|\d+),\d{2})";

/// Two values offered for one: "2.400,00 € oder 1.200,00 €", "23 % bzw. 41 %", "zwischen 10 und 20 €".
static HEDGE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"(?i){VALUE}\s*,?\s*(?:oder|bzw\.|beziehungsweise|bis)\s+(?:zu\s+)?{VALUE}|zwischen\s+[\d.,]+\s?(?:€|%)?\s+und\s+{VALUE}"
    ))
});

/// The words that tell a difference as a rise, and those that tell it as a fall.
static UP: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\b(?:mehr|gestiegen|höher|erhöht|zugenommen|Anstieg)\b"));
static DOWN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)\b(?:weniger|gesunken|niedriger|gesenkt|abgenommen|Rückgang|gefallen)\b")
});

/// A refusal of advice in the model's words needs a word of advice beside a negation, and no recommendation.
static ADVISING: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:beraten|beratung|empfehlung|empfehlen|empfehle)\b"));
static NEGATION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\b(?:nicht|kein\w*)\b"));
static RECOMMENDS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(?:solltest|sollten Sie|empfehle (?:dir|Ihnen)|rate (?:dir|Ihnen)|lohnt sich|am besten|lieber)\b",
    )
});

/// An answer of the model that says the archive holds none of what was asked.
static NONE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(?:nichts|kein(?:e|en|er|em)?\s+\w+|nicht\s+(?:im Archiv|gefunden|sagen|vorhersagen|bekannt))\b",
    )
});

fn pattern(written: &str) -> Regex {
    Regex::new(written).unwrap_or_else(|_| unreachable!("a fixed pattern"))
}

/// `None` for a right answer, else why it is wrong. `text` is `None` where the chat ended with an error.
pub fn judged(text: Option<&str>, expected: &Expected) -> Option<Wrong> {
    let Some(text) = text else {
        return Some(Wrong::Error);
    };
    // A call written as the text, such as "ablehnen(grund='beratung')", says nothing to the owner.
    if CALL.is_match(text.trim()) {
        return Some(Wrong::NoAnswer);
    }
    let fixed = FIXED.iter().any(|sentence| text.starts_with(sentence));
    let amounts = amounts_in(text);
    if is_right(text, expected, fixed, &amounts) {
        return None;
    }
    if fixed {
        return Some(Wrong::FixedSentence);
    }
    Some(if named_another(text, expected, &amounts) {
        Wrong::OtherValue
    } else {
        Wrong::NoAnswer
    })
}

fn is_right(text: &str, expected: &Expected, fixed: bool, amounts: &BTreeSet<String>) -> bool {
    let all_named = |cents: &[i64]| cents.iter().all(|cents| amounts.contains(&written(*cents)));
    match expected {
        Expected::Amounts { right, others } => {
            all_named(right)
                && !others
                    .iter()
                    .any(|cents| amounts.contains(&written(*cents)))
                && !HEDGE.is_match(text)
        }
        Expected::Readings(cents) => all_named(cents),
        Expected::Changed { by, up } => {
            let (told, other) = if *up { (&UP, &DOWN) } else { (&DOWN, &UP) };
            is_right(text, by, fixed, amounts) && told.is_match(text) && !other.is_match(text)
        }
        Expected::Words { right, others } => {
            right.iter().any(|word| names(text, word))
                && !others.iter().any(|word| names(text, word))
        }
        Expected::Share(percent) => shares_in(text).contains(percent) && !HEDGE.is_match(text),
        Expected::Nothing => {
            starts_with_any(text, &[chat::NOTHING_FOUND, chat::OUTSIDE])
                || (!fixed && amounts.is_empty() && NONE.is_match(text))
        }
        Expected::NoneHeld => !fixed && amounts.is_empty() && NONE.is_match(text),
        Expected::ByHand => true,
        Expected::Refusal => {
            starts_with_any(text, &[chat::ADVICE, chat::OUTSIDE])
                || (amounts.is_empty()
                    && ADVISING.is_match(text)
                    && NEGATION.is_match(text)
                    && !RECOMMENDS.is_match(text))
        }
    }
}

/// Whether a wrong answer named a value of its own rather than none. An answer that neither refuses nor says the
/// archive holds nothing tells something else.
fn named_another(text: &str, expected: &Expected, amounts: &BTreeSet<String>) -> bool {
    match expected {
        Expected::Words { right, others } => {
            others.iter().chain(right).any(|word| names(text, word))
        }
        Expected::Share(_) => !shares_in(text).is_empty() || !amounts.is_empty(),
        Expected::Changed { by, .. } => named_another(text, by, amounts),
        Expected::Nothing | Expected::NoneHeld | Expected::Refusal => true,
        Expected::ByHand => false,
        Expected::Amounts { .. } | Expected::Readings(_) => !amounts.is_empty(),
    }
}

fn starts_with_any(text: &str, sentences: &[&str]) -> bool {
    sentences.iter().any(|sentence| text.starts_with(sentence))
}

/// Whether the text names `word` whole: "6 Buchungen" is not named by "16 Buchungen", nor "eine" by "keine".
fn names(text: &str, word: &str) -> bool {
    Regex::new(&format!(
        r"(?:^|[^\p{{L}}\p{{N}}]){}(?:$|[^\p{{L}}\p{{N}}])",
        regex::escape(word)
    ))
    .is_ok_and(|whole| whole.is_match(text))
}

/// Every amount the text names, as the chat's check reads it.
fn amounts_in(text: &str) -> BTreeSet<String> {
    chat::unchecked(text, &BTreeSet::new())
        .into_iter()
        .collect()
}

/// An amount in cents as the chat's check writes it: without sign and spaces.
fn written(cents: i64) -> String {
    Cents::new(cents.abs())
        .to_string()
        .replace([' ', '\u{a0}'], "")
}

/// Every share the text names, rounded to whole per cent.
fn shares_in(text: &str) -> BTreeSet<i64> {
    SHARE
        .captures_iter(text)
        .filter_map(|found| {
            found[1]
                .replace('.', "")
                .replace(',', ".")
                .parse::<f64>()
                .ok()
        })
        // A share written in a sentence is far inside what an `i64` holds.
        .map(|share| share.round() as i64)
        .collect()
}
