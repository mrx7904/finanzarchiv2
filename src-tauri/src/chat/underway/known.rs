//! What an answer may name: the amounts the lookups returned, those they wrote with a minus or for a figure below
//! nought, the counts they wrote, and the numbers of the question (knowledge/decision-chat.md, "The check of the amounts").

use std::collections::BTreeSet;

use crate::chat::amounts::{negative_in, wrong_amounts};
use crate::chat::counts::unchecked_counts;
use crate::chat::{Found, LookedUp};

#[derive(Debug, Default)]
pub(super) struct Known {
    pub(super) amounts: BTreeSet<String>,
    signed: BTreeSet<String>,
    counts: BTreeSet<u64>,
    question: String,
}

impl Known {
    /// What the question and the lookups of the earlier turns of the chat let an answer name.
    pub(super) fn of<'a>(question: &str, earlier: impl Iterator<Item = &'a Found>) -> Self {
        let mut known = Self {
            question: question.to_owned(),
            ..Self::default()
        };
        for found in earlier {
            known.amounts.extend(found.amounts.iter().cloned());
            known.signed.extend(negative_in(&found.result));
            known.signed.extend(found.signed.iter().cloned());
            known.counts.extend(found.counts.iter().copied());
        }
        known
    }

    /// Adds what a lookup of this question returned.
    pub(super) fn add(&mut self, found: &LookedUp) {
        self.amounts.extend(found.amounts.iter().cloned());
        for line in &found.lines {
            self.signed.extend(negative_in(line));
        }
        self.signed.extend(found.signed.iter().cloned());
        self.counts.extend(found.counts.iter().copied());
    }

    /// Every amount and count of the text that no lookup returned as the text writes it.
    pub(super) fn wrong_in(&self, text: &str) -> Vec<String> {
        let mut wrong = wrong_amounts(text, &self.amounts, &self.signed);
        wrong.extend(unchecked_counts(text, &self.counts, &self.question));
        wrong
    }
}
