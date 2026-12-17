//! The question back of the app: where a lookup found that the words of the question name several things whose
//! answers lie clearly apart, the question ends with its choices in place of a guess, and the model is not asked
//! again. In a reply to a question back none is asked: the choices are named in full instead, and words the reply did
//! not settle stay unclear. Nor is one asked where the owner's question already names a choice by its whole name
//! (knowledge/decision-chat.md, "Asking back").

use rusqlite::Connection;

use super::super::amounts::without_sign;
use super::super::calls::{AskedBack, Ending};
use super::super::kept::choice_in_words;
use super::super::lookups::{Span, spread, without_written_umlauts};
use super::super::{Choice, Thing};
use super::Underway;
use crate::money::Cents;
use crate::search::quick::fold;

/// The words of the closed classes of German as the lookup compares them: articles, pronouns, prepositions,
/// conjunctions, auxiliary verbs and the negation. A name may end before any of them.
const CLOSED_CLASSES: [&str; 89] = [
    "der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "eines",
    "ich", "mir", "mich", "mein", "meine", "du", "dir", "wir", "uns", "unser", "unsere", "es",
    "er", "sie", "ihr", "ihm", "ihn", "was", "wer", "wem", "wen", "wo", "ab", "an", "am", "auf",
    "aus", "bei", "beim", "bis", "durch", "fur", "gegen", "im", "in", "ins", "mit", "nach",
    "neben", "ohne", "pro", "seit", "statt", "uber", "um", "unter", "vom", "von", "vor", "wahrend",
    "wegen", "zu", "zum", "zur", "zwischen", "und", "oder", "sowie", "aber", "als", "wie", "wenn",
    "ob", "dass", "denn", "weil", "bzw", "ist", "sind", "war", "waren", "hat", "hatte", "haben",
    "wird", "wurde", "nicht",
];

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

/// The one thing the question names by its whole name, its words in their order and compared as the lookup compares
/// them, "Sued" as "Süd". An occurrence does not take its thing where the question goes on into another name:
/// - where it lies within that of a longer name the archive knows, "Beispiel Laden" in "Beispiel Laden Süd", be it a
///   party, a spelling of one, a category or an account, with bookings in the span or not;
/// - where the word right after it is written with a capital letter and is no word of the closed classes of German:
///   German writes nouns and names so, "Beispiel Laden West" may name a branch the archive does not know, while a
///   verb, a participle or an adjective after a name is written small ("Beispiel Laden ausgegeben"), and "Beispiel
///   Laden im Mai" and "Beispiel Laden 2026" end the name too. A question written all in small letters therefore
///   takes the name: "beispiel laden west" takes "Beispiel Laden".
///
/// None where the question names none or several, as "Beispiel Laden mit Beispiel Laden Nord" does.
fn taken_by_the_question<'a>(
    question: &str,
    candidates: &'a [Choice],
    known: &[String],
) -> Option<&'a Choice> {
    let written = written_words_of(question);
    let asked = compared_words_of(question);
    let labels: Vec<Vec<String>> = candidates
        .iter()
        .map(|choice| compared_words_of(&choice.label))
        .collect();
    let names: Vec<Vec<String>> = known.iter().map(|name| compared_words_of(name)).collect();
    let longer: Vec<(usize, usize)> = names
        .iter()
        .chain(&labels)
        .flat_map(|name| occurrences(&asked, name))
        .collect();
    let mut named: Vec<&Choice> = Vec::new();
    for (choice, label) in candidates.iter().zip(&labels) {
        for (first, end) in occurrences(&asked, label) {
            let within_a_longer = longer.iter().any(|(other_first, other_end)| {
                other_end - other_first > end - first && *other_first <= first && end <= *other_end
            });
            let extended = written
                .get(end)
                .is_some_and(|next| goes_on_a_name(next, &asked[end]));
            if !within_a_longer && !extended && !named.contains(&choice) {
                named.push(choice);
            }
        }
    }
    match named.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

/// Where the words of `name` stand in those asked, in their order: the first word and the one after the last.
fn occurrences(asked: &[String], name: &[String]) -> Vec<(usize, usize)> {
    let length = name.len();
    (0..asked.len())
        .filter(|at| length > 0 && asked.get(*at..at + length) == Some(name))
        .map(|at| (at, at + length))
        .collect()
}

/// Whether a word after a name, as written and as compared, may go on with it: written with a capital letter, as
/// German writes a noun or a name, and no word of the closed classes, which no name goes on with.
fn goes_on_a_name(written: &str, compared: &str) -> bool {
    written.chars().next().is_some_and(char::is_uppercase) && !CLOSED_CLASSES.contains(&compared)
}

/// The words of a text as written, without the signs between them.
fn written_words_of(text: &str) -> Vec<&str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

/// The words of a text as the lookup compares them, each word of it as written: folded, without written umlauts.
fn compared_words_of(text: &str) -> Vec<String> {
    written_words_of(text)
        .into_iter()
        .map(|word| without_written_umlauts(&fold(word)))
        .collect()
}

/// Every name the archive knows a thing by: the parties and their spellings, the categories and the accounts.
fn known_names(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    conn.prepare(
        "SELECT name FROM parties UNION SELECT spelling FROM party_aliases \
         UNION SELECT name FROM categories UNION SELECT name FROM accounts",
    )?
    .query_map([], |row| row.get(0))?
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
    /// Keeps the question back a lookup found, if any, the first of the question, and notes the sums and the count of
    /// each choice as returned by that lookup, so the answer and a turn after it may name them. In a reply no question
    /// back is kept, nor where the owner's question names a choice by its whole name: gives the lines that name its
    /// choices in full for the model instead.
    pub(super) fn ask_back(
        &mut self,
        conn: &Connection,
        asked: Option<AskedBack>,
    ) -> rusqlite::Result<Option<String>> {
        let Some(mut asked) = asked else {
            return Ok(None);
        };
        let picked = match &self.replied {
            Some(replied) => picked_by_things(&asked.choices, &replied.things),
            None => {
                let question = &self.messages[self.question_at].content;
                let known = if asked.candidates.is_empty() {
                    Vec::new()
                } else {
                    known_names(conn)?
                };
                let taken = taken_by_the_question(question, &asked.candidates, &known).cloned();
                let picked = taken.iter().map(|choice| choice.label.clone()).collect();
                asked
                    .choices
                    .extend(taken.filter(|taken| !asked.choices.contains(taken)));
                picked
            }
        };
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
        if self.replied.is_none() && picked.is_empty() {
            self.asking_back.get_or_insert(asked);
            return Ok(None);
        }
        Ok(Some(self.named_in_full(asked, &picked)))
    }

    /// A question back that is not asked: the things `picked` alone, each with what it holds, since the lookup's own
    /// lines already name the others and a second list of every sum leads the model to the wrong one. Where none is
    /// picked, every choice with what it holds, and its words stay unclear, which the answer says.
    fn named_in_full(&mut self, asked: AskedBack, picked: &[String]) -> String {
        let words = asked.words.unwrap_or_default();
        let in_lines = |choice: &Choice| format!("- {}", choice_in_words(choice));
        if picked.is_empty() {
            let mut lines = vec![format!(
                "„{words}“ passt auf mehrere, nenne jeden mit seinem Betrag:"
            )];
            lines.extend(asked.choices.iter().map(in_lines));
            self.unclear.get_or_insert(words);
            return lines.join("\n");
        }
        let mut lines = vec![format!("Gemeint ist: {}", picked.join(", "))];
        lines.extend(
            asked
                .choices
                .iter()
                .filter(|choice| picked.contains(&choice.label))
                .map(in_lines),
        );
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
        self.ask_back(conn, spread(conn, query, span)?)
    }

    /// How the question ends where a lookup found a question back: with it, before the model is asked again.
    pub(super) fn asked_back(&mut self) -> Option<Ending> {
        self.asking_back.take().map(Ending::AskBack)
    }
}
