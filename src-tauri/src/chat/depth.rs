//! How much an answer says: the depth chosen for a chat, and the depth a question is answered at
//! (knowledge/decision-chat.md, "The depth of an answer").

use jiff::civil::Date;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::{Deserialize, Serialize};

use super::lookups::without_written_umlauts;
use super::{THINKING, Turn, instructions};
use crate::ollama::{Sampling, Think};
use crate::search::quick::fold;

/// The depth chosen for a chat: one of the depths for every question, or "Passend", which takes one per question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DepthChosen {
    Fitting,
    Brief,
    Detailed,
    Thorough,
}

/// The depth a question is answered at: "Knapp" names the value, "Ausführlich" places it in a few sentences,
/// "Gründlich" does so after the model thought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Depth {
    Brief,
    Detailed,
    Thorough,
}

/// The temperature an answer that places its value writes its words at, so like questions get unlike sentences
/// (knowledge/decision-chat.md, "The depth of an answer").
pub const DETAILED_TEMPERATURE: f64 = 0.3;

static THOROUGH_THINKING: Think = Think::On;

impl DepthChosen {
    /// The depth `question` is answered at after the turns of its chat. "Passend" takes "Ausführlich" for an
    /// explanation or an overview and "Knapp" for one value, in this order, so "Warum war … so hoch?" is explained
    /// and "Wie hoch war …?" is not. A question with none of these signs keeps the depth of the turn
    /// before, as a follow-up keeps its period, and is "Knapp" without one. "Passend" never takes the slow
    /// "Gründlich": after it, a follow-up is "Ausführlich".
    pub fn resolved(self, question: &str, history: &[Turn]) -> Depth {
        match self {
            DepthChosen::Brief => Depth::Brief,
            DepthChosen::Detailed => Depth::Detailed,
            DepthChosen::Thorough => Depth::Thorough,
            DepthChosen::Fitting => fitting(question, history),
        }
    }

    /// The depth as `chats.depth` stores it.
    fn code(self) -> &'static str {
        match self {
            DepthChosen::Fitting => "fitting",
            DepthChosen::Brief => "brief",
            DepthChosen::Detailed => "detailed",
            DepthChosen::Thorough => "thorough",
        }
    }
}

impl ToSql for DepthChosen {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.code()))
    }
}

impl FromSql for DepthChosen {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "fitting" => Ok(DepthChosen::Fitting),
            "brief" => Ok(DepthChosen::Brief),
            "detailed" => Ok(DepthChosen::Detailed),
            "thorough" => Ok(DepthChosen::Thorough),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

impl Depth {
    /// What the model is told on `today` at this depth.
    pub(super) fn instructions(self, today: Date) -> String {
        match self {
            Depth::Brief => instructions::on(today),
            Depth::Detailed | Depth::Thorough => instructions::detailed(today),
        }
    }

    pub(super) fn think(self) -> &'static Think {
        match self {
            Depth::Brief | Depth::Detailed => &THINKING,
            Depth::Thorough => &THOROUGH_THINKING,
        }
    }

    /// Whether an answer at this depth may name only the percents a lookup wrote. A brief answer is not held to its
    /// percents. A placing one compares, where an invented share passes most easily.
    pub(super) fn checks_percents(self) -> bool {
        self != Depth::Brief
    }

    /// How the model picks the words it writes over what the lookups returned.
    pub(super) fn sampling(self) -> Sampling {
        match self {
            Depth::Brief => Sampling::Repeatable,
            Depth::Detailed | Depth::Thorough => Sampling::Varied(DETAILED_TEMPERATURE),
        }
    }
}

/// Whether the question asks after one value, by the signs of how a German question asks it: how much, how high, how
/// often, how long, what it cost, when.
pub(super) fn asks_one_value(question: &str) -> bool {
    signed(question, &ONE_VALUE)
}

/// Whether a sign of `signs` stands in the words of the question.
fn signed(question: &str, signs: &[Sign]) -> bool {
    let compared = compared(question);
    let words: Vec<&str> = compared
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    signs.iter().any(|sign| sign.in_words(&words))
}

fn fitting(question: &str, history: &[Turn]) -> Depth {
    let signed = |signs: &[Sign]| signed(question, signs);
    if signed(&EXPLAINING) {
        return Depth::Detailed;
    }
    if signed(&ONE_VALUE) {
        return Depth::Brief;
    }
    if signed(&OVERVIEW) {
        return Depth::Detailed;
    }
    match history.last().and_then(|turn| turn.depth) {
        Some(Depth::Detailed | Depth::Thorough) => Depth::Detailed,
        Some(Depth::Brief) | None => Depth::Brief,
    }
}

/// A text as a question and a sign are compared: folded and without written umlauts, so "Erklärung", "Erklaerung"
/// and "erklärung" are one word, and "teuer" is "teur" on both sides.
fn compared(text: &str) -> String {
    without_written_umlauts(&fold(text))
}

/// The endings of a German verb after its stem in a question: "erklär", "erkläre", "erklärst", "erklärt", "erklären",
/// "erklärte". A noun made of the verb ends otherwise, so "Erklärung" is no request to explain.
const VERB_ENDINGS: [&str; 8] = ["", "e", "en", "st", "t", "te", "ten", "et"];

/// A sign in the words of a question of what kind of answer it asks for, written as German is written and compared as
/// the question is ([`compared`]).
#[derive(Debug, Clone, Copy)]
enum Sign {
    /// A word that begins so, a verb or a noun.
    Starts(&'static str),
    /// A form of the verb of this stem, never a noun made of it.
    Verb(&'static str),
    /// A word, and the next word begins so: "wie viel".
    Next(&'static str, &'static str),
    /// A word that begins so, and later a word: a verb split as "fällt … auf".
    Later(&'static str, &'static str),
}

impl Sign {
    fn in_words(self, words: &[&str]) -> bool {
        match self {
            Sign::Starts(start) => {
                let start = compared(start);
                words.iter().any(|word| word.starts_with(&start))
            }
            Sign::Verb(stem) => {
                let stem = compared(stem);
                words.iter().any(|word| {
                    word.strip_prefix(stem.as_str())
                        .is_some_and(|ending| VERB_ENDINGS.contains(&ending))
                })
            }
            Sign::Next(first, second) => {
                let (first, second) = (compared(first), compared(second));
                words
                    .windows(2)
                    .any(|pair| pair[0] == first && pair[1].starts_with(&second))
            }
            Sign::Later(first, last) => {
                let (first, last) = (compared(first), compared(last));
                words
                    .iter()
                    .position(|word| word.starts_with(&first))
                    .is_some_and(|at| words[at + 1..].contains(&last.as_str()))
            }
        }
    }
}

/// Signs of a question after a reason or an account: question words of why, and verbs that ask to explain, tell or sum
/// up. Words of how a German question asks, never of what it asks about, so they choose a depth for any archive. A
/// verb that names a thing of the archive as a noun counts only as a verb: an "Erklärung" is mostly the tax return.
const EXPLAINING: [Sign; 14] = [
    Sign::Starts("warum"),
    Sign::Starts("wieso"),
    Sign::Starts("weshalb"),
    Sign::Starts("weswegen"),
    Sign::Next("woran", "lieg"),
    Sign::Next("wie", "kommt"),
    Sign::Verb("erklär"),
    Sign::Verb("beschreib"),
    Sign::Verb("erzähl"),
    Sign::Starts("zusammenfass"),
    Sign::Later("fass", "zusammen"),
    Sign::Starts("überblick"),
    Sign::Starts("einordn"),
    Sign::Later("ordn", "ein"),
];

/// Signs of a question after one value: how much, how high, how often, how long, what it cost, when.
const ONE_VALUE: [Sign; 8] = [
    Sign::Next("wie", "viel"),
    Sign::Starts("wieviel"),
    Sign::Next("wie", "hoch"),
    Sign::Next("wie", "teuer"),
    Sign::Next("wie", "oft"),
    Sign::Next("wie", "lang"),
    Sign::Next("was", "kost"),
    Sign::Starts("wann"),
];

/// Signs of a question after how something went: how it was, ran or looks, what stands out, how it developed.
const OVERVIEW: [Sign; 10] = [
    Sign::Next("wie", "war"),
    Sign::Next("wie", "lief"),
    Sign::Next("wie", "sieht"),
    Sign::Later("sieht", "aus"),
    Sign::Later("sah", "aus"),
    Sign::Later("fällt", "auf"),
    Sign::Later("fiel", "auf"),
    Sign::Starts("auffall"),
    Sign::Starts("aufgefall"),
    Sign::Starts("entwick"),
];
