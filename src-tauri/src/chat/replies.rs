//! The owner's reply to a question back: the choices picked and the text of "Andere", checked against the question
//! back before it is asked, and the sentence it is kept and asked as (knowledge/decision-chat.md, "Asking back").

use rusqlite::Connection;

use super::{ChatRole, Choice, Choosing, Chosen, messages};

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

/// Why a reply cannot be sent, in German as the window says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("Die Auswahl ist schon gesendet.")]
    Sent,
    #[error("Diese Nachricht ist keine Rückfrage dieses Chats.")]
    NoQuestionBack,
    #[error("Diese Auswahl gibt es nicht.")]
    NoSuchChoice,
    #[error("Hier lässt sich nur eine Antwort wählen.")]
    MoreThanOne,
    #[error("Wähle eine Antwort oder schreibe unter „Andere“.")]
    Empty,
}

/// A reply checked against the question back it answers, to be asked and kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedReply {
    /// The message of the question back.
    pub card: i64,
    pub choices: Vec<Choice>,
    /// The picks in the order of the choices, each once, and the text of "Andere" trimmed.
    pub chosen: Chosen,
}

impl CheckedReply {
    /// The reply as a question is asked with it.
    pub fn asking(&self) -> CardReply<'_> {
        CardReply {
            choices: &self.choices,
            chosen: &self.chosen,
        }
    }

    /// The sentence the reply is kept and asked as: the text of "Andere" as written, "Gemeint: A, B" for the choices
    /// picked, and "Gemeint: A, B. <text>" for both. A label two choices share is told apart by its detail.
    pub fn sentence(&self) -> String {
        let meant: Vec<String> = self
            .asking()
            .picked()
            .map(|choice| self.named(choice))
            .collect();
        let other = self.chosen.other.as_str();
        match (meant.is_empty(), other.is_empty()) {
            (true, _) => other.to_owned(),
            (false, true) => format!("Gemeint: {}", meant.join(", ")),
            (false, false) => format!("Gemeint: {}. {other}", meant.join(", ")),
        }
    }

    fn named(&self, choice: &Choice) -> String {
        let shared = self
            .choices
            .iter()
            .filter(|other| other.label == choice.label)
            .count()
            > 1;
        if shared && !choice.detail.is_empty() {
            return format!("{} ({})", choice.label, choice.detail);
        }
        choice.label.clone()
    }
}

/// Checks what was `sent` to the message `card` of `chat`: the indices of its choices picked and the text of "Andere".
/// Refused where the message is no question back of the chat, is sent already, an index names no choice, more than
/// one is picked where one is asked, or nothing is picked and no text written.
pub fn checked_reply(
    conn: &Connection,
    chat: i64,
    card: i64,
    sent: Chosen,
) -> rusqlite::Result<Result<CheckedReply, Unfit>> {
    let kept = messages(conn, chat)?;
    let Some(message) = kept.into_iter().find(|message| message.id == card) else {
        return Ok(Err(Unfit::NoQuestionBack));
    };
    let Some(choosing) = message
        .choosing
        .filter(|_| message.role == ChatRole::Archive)
    else {
        return Ok(Err(Unfit::NoQuestionBack));
    };
    if message.chosen.is_some() {
        return Ok(Err(Unfit::Sent));
    }
    let mut picked = sent.picked;
    picked.sort_unstable();
    picked.dedup();
    let other = sent.other.trim().to_owned();
    let unfit = if picked.is_empty() && other.is_empty() {
        Some(Unfit::Empty)
    } else if picked.iter().any(|at| *at >= message.choices.len()) {
        Some(Unfit::NoSuchChoice)
    } else if choosing == Choosing::One && picked.len() > 1 {
        Some(Unfit::MoreThanOne)
    } else {
        None
    };
    Ok(match unfit {
        Some(unfit) => Err(unfit),
        None => Ok(CheckedReply {
            card,
            choices: message.choices,
            chosen: Chosen { picked, other },
        }),
    })
}
