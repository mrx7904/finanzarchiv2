//! Which chains of a set one run asks, so a set longer than the budget of a run is asked in parts.

use super::set::Chain;

/// Which of the chains a run asks: every `of`th, starting with the `index`th, counted from 1. A long set is asked in
/// parts, each a run within its own budget, and each part holds every kind, since the chains are interleaved by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub index: usize,
    pub of: usize,
}

impl Part {
    pub const WHOLE: Part = Part { index: 1, of: 1 };

    /// "2/3" as the second of three parts. `None` for anything else.
    pub fn parsed(written: &str) -> Option<Part> {
        let (index, of) = written.split_once('/')?;
        let part = Part {
            index: index.trim().parse().ok()?,
            of: of.trim().parse().ok()?,
        };
        (1..=part.of).contains(&part.index).then_some(part)
    }

    /// The chains of this part, in their order.
    pub fn of_chains(self, chains: Vec<Chain>) -> Vec<Chain> {
        chains
            .into_iter()
            .enumerate()
            .filter(|(at, _)| at % self.of == self.index - 1)
            .map(|(_, chain)| chain)
            .collect()
    }

    /// What the result file of the part carries behind its name, nothing for the whole set.
    pub(super) fn suffix(self) -> String {
        if self.of == 1 {
            String::new()
        } else {
            format!("-part{}of{}", self.index, self.of)
        }
    }
}
