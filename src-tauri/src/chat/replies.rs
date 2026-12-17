//! The owner's reply to a question back: the choices picked and the text of "Andere", as a question is asked with
//! them (knowledge/decision-chat.md, "Asking back").

use super::{Choice, Chosen};

/// A reply as a question is asked with it: the choices of the question back it answers, as kept, and what the owner
/// sent. The question itself is the sentence the reply is kept as.
#[derive(Debug, Clone, Copy)]
pub struct CardReply<'a> {
    pub choices: &'a [Choice],
    pub chosen: &'a Chosen,
}

impl CardReply<'_> {
    /// The choices picked, in the order of the question back. An index beyond its choices picks none.
    pub(super) fn picked(&self) -> impl Iterator<Item = &Choice> {
        self.choices
            .iter()
            .enumerate()
            .filter(|(at, _)| self.chosen.picked.contains(at))
            .map(|(_, choice)| choice)
    }

    /// What the owner meant in words: the text of "Andere" where one was written, else the labels picked.
    pub(super) fn words(&self) -> String {
        let other = self.chosen.other.trim();
        if !other.is_empty() {
            return other.to_owned();
        }
        self.picked()
            .map(|choice| choice.label.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}
