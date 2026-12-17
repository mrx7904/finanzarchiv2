//! The question back of the app: where a lookup found that the words of the question name several things whose
//! answers lie clearly apart, the question ends with its choices in place of a guess, and the model is not asked
//! again. In a reply to a question back none is asked: the choices are named in full instead, and words the reply did
//! not settle stay unclear (knowledge/decision-chat.md, "Asking back").

use rusqlite::Connection;

use super::super::amounts::without_sign;
use super::super::calls::{AskedBack, Ending};
use super::super::kept::choice_in_words;
use super::super::lookups::{Span, spread};
use super::Underway;
use crate::money::Cents;

impl Underway {
    /// Keeps the question back a lookup found, the first of the question, and notes the sum and the count of each
    /// choice as returned by that lookup, so the answer and a turn after it may name them. In a reply no question back
    /// is kept: gives the lines that name its choices in full for the model instead.
    pub(super) fn ask_back(&mut self, asked: AskedBack) -> Option<String> {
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
        if self.replied.is_none() {
            self.asking_back.get_or_insert(asked);
            return None;
        }
        Some(self.named_in_full(asked))
    }

    /// The choices of a question back found again in a reply, each with what it holds. Where the reply picked none of
    /// them, its words stay unclear, and the answer says so.
    fn named_in_full(&mut self, asked: AskedBack) -> String {
        let words = asked.words.unwrap_or_default();
        let picked: Vec<&str> = match &self.replied {
            Some(replied) => asked
                .choices
                .iter()
                .filter(|choice| {
                    choice
                        .thing
                        .is_some_and(|thing| replied.things.contains(&thing))
                })
                .map(|choice| choice.label.as_str())
                .collect(),
            None => Vec::new(),
        };
        let head = if picked.is_empty() {
            format!("„{words}“ passt auf mehrere, nenne jeden mit seinem Betrag:")
        } else {
            format!("„{words}“ passt auf mehrere:")
        };
        let mut lines = vec![head];
        lines.extend(
            asked
                .choices
                .iter()
                .map(|choice| format!("- {}", choice_in_words(choice))),
        );
        if picked.is_empty() {
            self.unclear.get_or_insert(words);
        } else {
            lines.push(format!("Gemeint ist: {}", picked.join(", ")));
        }
        lines.join("\n")
    }

    /// Asks back where the words of a category or a party the archive does not have stand in bookings of several
    /// categories, else several parties, whose sums lie clearly apart: a subject the archive keeps under no one name.
    /// Gives what `ask_back` gives.
    pub(super) fn ask_back_where_spread(
        &mut self,
        conn: &Connection,
        query: Option<&str>,
        span: Option<Span>,
    ) -> rusqlite::Result<Option<String>> {
        let Some(query) = query else {
            return Ok(None);
        };
        Ok(spread(conn, query, span)?.and_then(|asked| self.ask_back(asked)))
    }

    /// How the question ends where a lookup found a question back: with it, before the model is asked again.
    pub(super) fn asked_back(&mut self) -> Option<Ending> {
        self.asking_back.take().map(Ending::AskBack)
    }
}
