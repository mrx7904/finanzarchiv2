//! The question back of the app: where a lookup found that the words of the question name several things whose
//! answers lie clearly apart, the question ends with its choices in place of a guess, and the model is not asked
//! again (knowledge/decision-chat.md, "Asking back").

use super::super::amounts::without_sign;
use super::super::calls::{AskedBack, Ending};
use super::Underway;
use crate::money::Cents;

impl Underway {
    /// Keeps the question back a lookup found, the first of the question, and notes the sum and the count of each
    /// choice as returned by that lookup, so a turn after it may name them again.
    pub(super) fn ask_back(&mut self, asked: AskedBack) {
        if let Some(returned) = self.returned.last_mut() {
            for choice in &asked.choices {
                if let Some(cents) = choice.cents {
                    returned
                        .amounts
                        .insert(without_sign(&Cents::new(cents).to_string()));
                }
                returned.counts.extend(choice.count.map(u64::from));
            }
        }
        self.asking_back.get_or_insert(asked);
    }

    /// How the question ends where a lookup found a question back: with it, before the model is asked again.
    pub(super) fn asked_back(&mut self) -> Option<Ending> {
        self.asking_back.take().map(Ending::AskBack)
    }
}
