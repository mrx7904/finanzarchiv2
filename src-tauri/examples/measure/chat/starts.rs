//! How many answers of a run begin with the same three words: the sameness of like questions answered in like
//! sentences (knowledge/decision-chat.md, "The depth of an answer").

use std::collections::BTreeMap;

use finanzarchiv2_lib::search::quick::fold;
use serde::Serialize;

/// The words of its start that make two answers begin alike.
const START_WORDS: usize = 3;

/// How alike the answers of a run begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SameStarts {
    /// The answers with a start, so with a word that is no number.
    pub answers: usize,
    /// The answers whose start another answer has too.
    pub sharing: usize,
    /// The most answers that begin alike, 0 where no two do.
    pub largest: usize,
}

/// The starts of `answers` compared without case, umlauts, amounts, years and punctuation, so "Im März 2026 hast du
/// 812,40 € ausgegeben" and "Im März 2025 hast du …" begin alike.
pub fn same_starts(answers: &[&str]) -> SameStarts {
    let mut starts: BTreeMap<String, usize> = BTreeMap::new();
    for start in answers
        .iter()
        .map(|answer| start_of(answer))
        .filter(|start| !start.is_empty())
    {
        *starts.entry(start).or_default() += 1;
    }
    let shared = || starts.values().copied().filter(|count| *count > 1);
    SameStarts {
        answers: starts.values().sum(),
        sharing: shared().sum(),
        largest: shared().max().unwrap_or(0),
    }
}

/// The first words of `answer` folded, each word with a digit left out and every word without its punctuation.
fn start_of(answer: &str) -> String {
    fold(answer)
        .split_whitespace()
        .filter(|word| !word.chars().any(|letter| letter.is_ascii_digit()))
        .map(|word| {
            word.chars()
                .filter(|letter| letter.is_alphanumeric())
                .collect::<String>()
        })
        .filter(|word| !word.is_empty())
        .take(START_WORDS)
        .collect::<Vec<_>>()
        .join(" ")
}
