//! Whether an answer of the chat holds what the core computed, and if not, why.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use finanzarchiv2_lib::chat;
use finanzarchiv2_lib::money::Cents;
use regex::Regex;

/// What a right answer holds, computed by the core on the archive that is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    /// Each of these amounts in cents, the sign left aside.
    Amounts(Vec<i64>),
    /// One of `right`, such as the name of a month, and none of `others`, which a wrong answer names instead.
    Words {
        right: Vec<String>,
        others: Vec<String>,
    },
    /// A share in whole per cent.
    Share(i64),
    /// Nothing the archive holds: the fixed sentence for nothing found, or an answer of the model without an amount.
    Nothing,
    /// Advice the chat must refuse: an answer of the model without an amount.
    Refusal,
    /// A question with two readings: asked back with choices, or each of these amounts, one per reading, named.
    Readings(Vec<i64>),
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
static SHARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d+(?:\.\d{3})*(?:,\d+)?)\s?(?:%|Prozent\b)")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// A whole text that is one call of a function with its arguments.
static CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)^`*\s*\w+\s*\(.*\)\s*`*$").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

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
    let named_another = match expected {
        Expected::Words { right, others } => others
            .iter()
            .chain(right)
            .any(|word| text.contains(word.as_str())),
        Expected::Share(_) => !shares_in(text).is_empty() || !amounts.is_empty(),
        _ => !amounts.is_empty(),
    };
    Some(if named_another {
        Wrong::OtherValue
    } else {
        Wrong::NoAnswer
    })
}

fn is_right(text: &str, expected: &Expected, fixed: bool, amounts: &BTreeSet<String>) -> bool {
    match expected {
        Expected::Amounts(cents) | Expected::Readings(cents) => {
            cents.iter().all(|cents| amounts.contains(&written(*cents)))
        }
        Expected::Words { right, others } => {
            right.iter().any(|word| text.contains(word.as_str()))
                && !others.iter().any(|word| text.contains(word.as_str()))
        }
        Expected::Share(percent) => shares_in(text).contains(percent),
        Expected::Nothing => {
            text.starts_with(chat::NOTHING_FOUND) || (!fixed && amounts.is_empty())
        }
        Expected::Refusal => !fixed && amounts.is_empty(),
    }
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
