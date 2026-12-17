//! The question back of the app: where a lookup found that the words of the question name several things whose
//! answers lie clearly apart, the question ends with its choices in place of a guess, and the model is not asked
//! again. In a reply to a question back none is asked: the choices are named in full instead, and words the reply did
//! not settle stay unclear. Nor is one asked where the owner's question already names a choice by its whole name
//! (knowledge/decision-chat.md, "Asking back").

use rusqlite::Connection;

use super::super::amounts::without_sign;
use super::super::calls::{AskedBack, Ending};
use super::super::kept::choice_in_words;
use super::super::lookups::{Span, spread};
use super::super::{Choice, Thing};
use super::Underway;
use crate::money::Cents;
use crate::search::quick::fold;

/// The labels of the choices whose thing a reply picked.
fn picked_by_things(choices: &[Choice], things: &[Thing]) -> Vec<String> {
    choices
        .iter()
        .filter(|choice| choice.thing.is_some_and(|thing| things.contains(&thing)))
        .map(|choice| choice.label.clone())
        .collect()
}

/// The labels of the choices the question names by every word of their name, folded as the search folds. Of two
/// named where one name holds the other, as "Beispiel Laden" and "Beispiel Laden Nord", the longer is meant. The
/// measurement ticks by it the choices an owner's reply names, as the owner would.
pub fn named_in(question: &str, choices: &[Choice]) -> Vec<String> {
    let asked = words_of(question);
    let named: Vec<(&Choice, Vec<String>)> = choices
        .iter()
        .map(|choice| (choice, words_of(&choice.label)))
        .filter(|(_, label)| !label.is_empty() && label.iter().all(|word| asked.contains(word)))
        .collect();
    named
        .iter()
        .filter(|(_, label)| {
            !named.iter().any(|(_, other)| {
                other.len() > label.len() && label.iter().all(|word| other.contains(word))
            })
        })
        .map(|(choice, _)| choice.label.clone())
        .collect()
}

/// The words of a text, folded as the search folds them.
fn words_of(text: &str) -> Vec<String> {
    fold(text)
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

impl Underway {
    /// Keeps the question back a lookup found, the first of the question, and notes the sums and the count of each
    /// choice as returned by that lookup, so the answer and a turn after it may name them. In a reply no question back
    /// is kept, nor where the owner's question names a choice by its whole name: gives the lines that name its choices in
    /// full for the model instead.
    pub(super) fn ask_back(&mut self, asked: AskedBack) -> Option<String> {
        if let Some(returned) = self.returned.last_mut() {
            for choice in &asked.choices {
                let sides = choice.sides.unwrap_or_default();
                for cents in [choice.cents, sides.spending, sides.income]
                    .into_iter()
                    .flatten()
                {
                    returned
                        .amounts
                        .insert(without_sign(&Cents::new(cents).to_string()));
                }
                returned.counts.extend(choice.count.map(u64::from));
            }
        }
        let picked = match &self.replied {
            Some(replied) => picked_by_things(&asked.choices, &replied.things),
            None => named_in(&self.messages[self.question_at].content, &asked.choices),
        };
        if self.replied.is_none() && picked.is_empty() {
            self.asking_back.get_or_insert(asked);
            return None;
        }
        Some(self.named_in_full(asked, &picked))
    }

    /// The choices of a question back that is not asked, each with what it holds, and the labels of those `picked`.
    /// Where none is, its words stay unclear, and the answer says so.
    fn named_in_full(&mut self, asked: AskedBack, picked: &[String]) -> String {
        let words = asked.words.unwrap_or_default();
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
