//! What an answer may name: the amounts the lookups returned, those they wrote with a minus or for a figure below
//! nought, the counts they wrote, at a depth that places a value the percents they wrote, and the numbers of the
//! question (knowledge/decision-chat.md, "The check of the amounts").

use std::collections::BTreeSet;

use crate::chat::amounts::{negative_in, wrong_amounts};
use crate::chat::counts::unchecked_counts;
use crate::chat::percents::{percents_in, unchecked_percents};
use crate::chat::{Depth, Found, LookedUp};

#[derive(Debug, Default)]
pub(super) struct Known {
    pub(super) amounts: BTreeSet<String>,
    signed: BTreeSet<String>,
    counts: BTreeSet<u64>,
    /// The percents the lookups wrote and the question named, in hundredths of a percent. None at a depth that does
    /// not check them.
    percents: Option<BTreeSet<u64>>,
    question: String,
}

impl Known {
    /// What the question and the lookups of the earlier turns of the chat let an answer at `depth` name.
    pub(super) fn of<'a>(
        question: &str,
        earlier: impl Iterator<Item = &'a Found>,
        depth: Depth,
    ) -> Self {
        let mut known = Self {
            question: question.to_owned(),
            percents: depth
                .checks_percents()
                .then(|| percents_in(question).collect()),
            ..Self::default()
        };
        for found in earlier {
            known.amounts.extend(found.amounts.iter().cloned());
            known.signed.extend(negative_in(&found.result));
            known.signed.extend(found.signed.iter().cloned());
            known.counts.extend(found.counts.iter().copied());
            known.add_percents(&found.result);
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
        for line in &found.lines {
            self.add_percents(line);
        }
    }

    fn add_percents(&mut self, written: &str) {
        if let Some(percents) = &mut self.percents {
            percents.extend(percents_in(written));
        }
    }

    /// Every amount, count and checked percent of the text that no lookup returned as the text writes it.
    pub(super) fn wrong_in(&self, text: &str) -> Vec<String> {
        let mut wrong = wrong_amounts(text, &self.amounts, &self.signed);
        wrong.extend(unchecked_counts(text, &self.counts, &self.question));
        if let Some(percents) = &self.percents {
            wrong.extend(unchecked_percents(text, percents));
        }
        wrong
    }
}
