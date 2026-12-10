//! The chat over the archive: the local model reaches data only through fixed lookups that reuse
//! the core's own reads, on a connection that opens the archive read-only. Code formats every
//! amount of a lookup, checks every amount of the answer against them, and the sources of an
//! answer are the documents and bookings the lookups returned (knowledge/decision-chat.md).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use jiff::civil::Date;
#[cfg(test)]
use rusqlite::params;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::ollama::{Heard, LocalModel, ModelError, Talk, Think};

mod amounts;
pub mod breakdown;
mod calls;
mod instructions;
mod kept;
mod lookups;
pub mod parts;
pub mod room;
mod underway;

pub use amounts::unchecked;
pub use kept::{
    ARCHIVE, Chat, Message, OWNER, add_answer, add_question, asked_of, chats, delete, history,
    messages, new_chat, rename, search, set_pinned, set_range,
};
pub use lookups::{
    BookingHit, LookedUp, Step, booking_hits, contains_all, lookup, lookup_knowing, words,
};

/// The answer when every lookup found nothing.
pub const NOTHING_FOUND: &str = "Dazu habe ich im Archiv nichts gefunden.";
/// The answer when the model kept writing amounts no lookup returned.
pub const NO_SURE_NUMBERS: &str =
    "Die Zahlen dazu kann ich nicht sicher wiedergeben. Die Quellen stehen unten.";
/// The answer to a question for advice, on taxes, investing or what to buy, said in place of the model's.
pub const ADVICE: &str = "Beraten kann ich dich nicht, aber ich sage dir gern, was im Archiv steht, etwa wofür du wie viel ausgegeben hast.";
/// The answer to a question about nothing the archive holds.
pub const OUTSIDE: &str = "Darüber steht nichts im Archiv, aber ich sage dir gern, was darin steht, etwa wofür du wie viel ausgegeben hast.";
/// Said after an answer whose sentences with a wrong amount were left out after the correction.
pub const LEFT_OUT: &str =
    "Einige Beträge konnte ich nicht sicher wiedergeben und habe sie weggelassen.";
/// The answer when the model wrote no text, also when asked again.
pub const NO_TEXT: &str =
    "Darauf konnte ich keine Antwort schreiben. Frag gern noch einmal anders.";
/// The lookups one question may run. Past them the model is offered no tool and must answer, so every question
/// ends (knowledge/decision-chat.md, "How many lookups").
pub const MAX_LOOKUPS: usize = 8;
/// Whether the model thinks before it answers, measured on the set of the chat (knowledge/decision-chat.md,
/// "Thinking").
pub static THINKING: Think = Think::Off;
/// The turns of the chat that go with a question, so "Und 2025?" works.
pub const MAX_TURNS: usize = 6;

/// Why a question has no answer: the model failed, or the archive its lookups read.
#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("Das Archiv ließ sich für die Antwort nicht lesen.")]
    Archive(#[from] rusqlite::Error),
    #[error("Das Modell hat zweimal eine Abfrage geschrieben, die sich nicht lesen ließ.")]
    Unreadable,
    #[error("Die Frage ist zu lang für das Modell.")]
    TooLong,
}

/// Kept in a proof as its kind, "document" or "booking", and its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "(String, i64)", try_from = "(String, i64)")]
pub enum Source {
    Document(i64),
    Booking(i64),
}

impl From<Source> for (String, i64) {
    fn from(source: Source) -> Self {
        match source {
            Source::Document(id) => ("document".to_owned(), id),
            Source::Booking(id) => ("booking".to_owned(), id),
        }
    }
}

impl TryFrom<(String, i64)> for Source {
    type Error = &'static str;

    fn try_from((kind, id): (String, i64)) -> Result<Self, Self::Error> {
        match kind.as_str() {
            "document" => Ok(Self::Document(id)),
            "booking" => Ok(Self::Booking(id)),
            _ => Err("no kind of a source"),
        }
    }
}

/// One lookup as it ran, for the line of steps above an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRun {
    /// The lookup in words, such as "Kategorie".
    pub tool: String,
    /// What it was asked, such as "Lebensmittel, 2026".
    pub asked: String,
    /// What it found in one line, or "nichts".
    pub found: String,
    /// How long the lookup took.
    pub ms: u64,
    /// How long the model took to write the call before it, none for a later call of the same message.
    #[serde(default)]
    pub model_ms: u64,
}

/// What a lookup over bookings was asked, from which its "Aufstellung" is made anew whenever it is opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub tool: String,
    pub query: String,
    /// None for bookings searched in every year.
    pub year: Option<i32>,
    pub month: Option<i8>,
    /// When the "Aufstellung" was first made and the sum it had then, so a changed archive is told.
    #[serde(default)]
    pub made_at: String,
    #[serde(default)]
    pub sum_then: Option<i64>,
}

/// An amount of the answer and the lookup that returned it, with the sources that lookup returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    pub amount: String,
    /// The index of the step in `Answer::steps`, none for a lookup of an earlier turn of the chat.
    pub step: Option<usize>,
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub sources: Vec<Source>,
    /// The lookups made, as "tool(query, year, month)".
    pub lookups: Vec<String>,
    /// The lookups as they ran, in their order.
    pub steps: Vec<StepRun>,
    /// Every amount the answer names that a lookup returned, once, with that lookup.
    pub proofs: Vec<Proof>,
    /// How many amounts of the answer were checked against the lookups.
    pub checked: u32,
    /// The lookups over bookings, from which an "Aufstellung" is made.
    pub asked: Vec<Asked>,
    /// What the model thought on its way, kept so the way to an answer can be read later, never logged.
    pub thinking: String,
    /// What each lookup returned, so a follow-up sees what the talk found.
    pub found: Vec<Found>,
    /// The choices of an answer that asks back, empty for any other.
    pub choices: Vec<String>,
    /// The model that wrote the answer.
    pub model: String,
    /// The chat's own model, where the reader's answered in its place while the archive read (`ollama::ChatModels`).
    pub in_place_of: Option<String>,
}

/// A lookup of an answer as the model called it and what it returned, kept for the turns after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub tool: String,
    pub arguments: serde_json::Value,
    /// The lines the model was given.
    pub result: String,
    pub amounts: Vec<String>,
    pub sources: Vec<Source>,
}

/// A turn of a chat: the owner's question and the archive's answer after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub question: String,
    pub answer: String,
    /// What the lookups of the answer returned.
    pub found: Vec<Found>,
}

impl Turn {
    /// The turn a question and its answer make for the questions after it.
    pub fn of(question: &str, answer: &Answer) -> Self {
        Self {
            question: question.to_owned(),
            answer: kept::with_choices(&answer.text, &answer.choices),
            found: answer.found.clone(),
        }
    }
}

/// A question as the owner asks it: on a day, after the turns of its chat so far, and within a year where `range`
/// names one, so a lookup of another year is refused before it runs.
#[derive(Debug, Clone, Copy)]
pub struct Asking<'a> {
    pub question: &'a str,
    pub history: &'a [Turn],
    pub today: Date,
    pub range: Option<i32>,
    pub think: &'a Think,
}

/// What the chat tells while a question is answered, in the order it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told<'a> {
    Thinking(&'a str),
    /// A piece of the text the model writes. The answer kept may differ: code judges it first.
    Writing(&'a str),
    /// A lookup the model called begins, in words as its step names it.
    CallBegun {
        tool: &'a str,
        asked: &'a str,
    },
    StepDone(&'a StepRun),
    /// The question ended, answered, failed or stopped.
    End {
        stopped: bool,
    },
}

/// Who hears the chat while it works, and the flag that stops the question.
pub struct Heed<'a> {
    pub on: &'a dyn Fn(Told<'_>),
    pub stop: &'a AtomicBool,
}

impl Heed<'_> {
    fn stopped(&self) -> Result<(), ModelError> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(ModelError::Stopped);
        }
        Ok(())
    }
}

/// Answers a question over the whole archive, heard by nobody.
pub fn answer(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
) -> Result<Answer, ChatError> {
    let never = AtomicBool::new(false);
    answer_watched(
        conn,
        model,
        asking,
        &Heed {
            on: &|_| {},
            stop: &never,
        },
    )
}

/// `answer`, telling what happens as it happens: the thinking, each call and its step, the text and the end. A
/// question stopped keeps nothing and gives the model its short time again.
pub fn answer_watched(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
    heed: &Heed<'_>,
) -> Result<Answer, ChatError> {
    let answered = talk(conn, model, asking, heed).map(|mut answer| {
        answer.model = model.name();
        answer
    });
    let stopped = matches!(answered, Err(ChatError::Model(ModelError::Stopped)));
    if stopped {
        model.settle();
    }
    (heed.on)(Told::End { stopped });
    answered
}

/// The archive opened read-only for the lookups: SQLite refuses every write on it.
pub fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

/// The talk with the model until it answers: each turn it may call lookups, whose results go back to it, or write
/// its text, which code judges.
fn talk(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
    heed: &Heed<'_>,
) -> Result<Answer, ChatError> {
    let mut underway = underway::Underway::begin(instructions::on(asking.today), asking);
    loop {
        heed.stopped()?;
        let tools = if underway.may_look_up() {
            calls::specs()
        } else {
            Vec::new()
        };
        if !room::fit(
            &mut underway.messages,
            &tools,
            room::CONTEXT,
            &mut underway.question_at,
        ) {
            return Err(ChatError::TooLong);
        }
        let started = Instant::now();
        let reply = model.talk(
            &Talk {
                messages: &underway.messages,
                tools: &tools,
                think: asking.think,
                context: room::CONTEXT,
                stop: heed.stop,
            },
            &mut |heard| match heard {
                Heard::Thinking(text) => (heed.on)(Told::Thinking(&text)),
                Heard::Text(text) => (heed.on)(Told::Writing(&text)),
                Heard::Call(_) => {}
            },
        )?;
        // A time too long for its type is the longest.
        let model_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        underway.thinking.push_str(&reply.thinking);
        if !reply.calls.is_empty() && !tools.is_empty() {
            let around = underway::Around { conn, asking, heed };
            if let Some(ending) = underway.call(&around, reply.calls, model_ms)? {
                return Ok(underway.end(ending));
            }
            continue;
        }
        match calls::written_ending(&reply.text) {
            Some(Ok(ending)) => return Ok(underway.end(ending)),
            Some(Err(reason)) => {
                underway.unreadable_text(reply.text, reason)?;
                continue;
            }
            None => {}
        }
        match underway.judge(reply.text.trim().to_owned()) {
            underway::Judged::AskAgain(hint) => underway.ask_again(reply.text, hint),
            underway::Judged::Answered(text) => return Ok(underway.finish(text)),
        }
    }
}

#[cfg(test)]
mod tests;
