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

use crate::ollama::{Heard, LocalModel, ModelError, Talk, Think};

mod amounts;
mod answer;
pub mod breakdown;
mod calls;
mod counts;
mod depth;
mod instructions;
mod kept;
mod lookups;
pub mod parts;
mod percents;
mod readings;
mod replies;
pub mod room;
mod underway;

pub use amounts::unchecked;
pub use answer::{
    Asked, By, Choice, ChoiceSides, Choosing, Chosen, Found, Offer, Proof, Reading, Source,
    StepRun, Thing, Way,
};
pub use depth::{DETAILED_TEMPERATURE, Depth, DepthChosen};
pub use kept::{
    Chat, ChatRole, Message, add_answer, add_question, add_reply, asked_of, chats, choose, delete,
    history, messages, new_chat, rename, search, set_depth, set_pinned, set_range,
};
pub use lookups::{
    BookingHit, BookingsWanted, FoundRow, LookedUp, ROWS_KEPT, Step, contains_all, lookup,
    lookup_knowing, words,
};
pub use replies::{CardReply, CheckedReply, Unfit, checked_reply};
pub use underway::named_in;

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
/// The answer that ends a reply where the chat still does not understand what the owner meant, by the words it does
/// not understand: one question back per sentence, never a second.
pub fn still_unclear(words: &str) -> String {
    format!("Was genau du mit „{words}“ meinst, verstehe ich noch nicht.")
}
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub sources: Vec<Source>,
    /// The lookups made, as "tool(query, period)".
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
    pub choices: Vec<Choice>,
    /// Whether one of its choices may be taken or several, none for an answer that does not ask back.
    pub choosing: Option<Choosing>,
    /// The usual reading the answer took, with the others it offers, none where it took no reading.
    pub reading: Option<Reading>,
    /// The model that wrote the answer.
    pub model: String,
    /// The chat's own model, where the reader's answered in its place while the archive read (`ollama::ChatModels`).
    pub in_place_of: Option<String>,
    pub way: Way,
}

/// A turn of a chat: the owner's question and the archive's answer after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub question: String,
    pub answer: String,
    /// What the lookups of the answer returned.
    pub found: Vec<Found>,
    /// The depth the answer was given at, none for an answer kept before an answer had one.
    pub depth: Option<Depth>,
}

impl Turn {
    /// The turn a question and its answer make for the questions after it.
    pub fn of(question: &str, answer: &Answer) -> Self {
        Self {
            question: question.to_owned(),
            answer: kept::with_choices(&answer.text, &answer.choices),
            found: answer.found.clone(),
            depth: answer.way.depth,
        }
    }
}

/// A question as the owner asks it: on a day, after the turns of its chat so far, within a year where `range`
/// names one, so a lookup of another year is refused before it runs, and at a depth.
#[derive(Debug, Clone, Copy)]
pub struct Asking<'a> {
    pub question: &'a str,
    pub history: &'a [Turn],
    pub today: Date,
    pub range: Option<i32>,
    pub depth: Depth,
    /// The thinking a measurement sets in place of the depth's, none in the app.
    pub think: Option<&'a Think>,
    /// The question back this question replies to with what the owner chose, none for a question of the owner's own.
    pub reply: Option<CardReply<'a>>,
}

/// What the chat tells while a question is answered, in the order it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told<'a> {
    /// The model is not in memory and is loaded for the question.
    Loading,
    /// The model gave its first sign after it was loaded, so long after `Loading`.
    Loaded {
        ms: u64,
    },
    Thinking(&'a str),
    /// A piece of the text the model writes. The answer kept may differ: code judges it first.
    Writing(&'a str),
    /// A lookup the model called begins, in words as its step names it.
    CallBegun {
        tool: &'a str,
        asked: &'a str,
        chips: &'a [String],
    },
    StepDone(&'a StepRun),
    /// The model is asked to write again: what it wrote so far goes. `amounts` are those no lookup returned, empty
    /// where it is asked again for another reason.
    Again {
        amounts: &'a [String],
    },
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
/// question stopped keeps nothing and gives the model its short time again. On a model that cannot think, a question
/// at "Gründlich" is answered "Ausführlich", which its way then names.
pub fn answer_watched(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
    heed: &Heed<'_>,
) -> Result<Answer, ChatError> {
    let asking = &as_the_model_can(asking, model);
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

/// The question as the model can answer it: a model that cannot think answers "Gründlich" as "Ausführlich", since
/// Ollama refuses thinking to it. A thinking a measurement set is sent as set.
fn as_the_model_can<'a>(asking: &Asking<'a>, model: &dyn LocalModel) -> Asking<'a> {
    if asking.depth == Depth::Thorough && asking.think.is_none() && !model.thinks() {
        return Asking {
            depth: Depth::Detailed,
            ..*asking
        };
    }
    *asking
}

/// The archive opened read-only for the lookups: SQLite refuses every write on it.
pub fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

/// What the model is told where Ollama could not read its call.
const UNREADABLE_CALL: &str =
    "Dein Aufruf war nicht lesbar. Rufe die Werkzeuge noch einmal auf, eines nach dem anderen.";

/// The talk with the model until it answers: each turn it may call lookups, whose results go back to it, or write
/// its text, which code judges.
fn talk(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
    heed: &Heed<'_>,
) -> Result<Answer, ChatError> {
    let mut underway = underway::Underway::begin(asking.depth.instructions(asking.today), asking);
    underway.look_up_chosen(&underway::Around { conn, asking, heed })?;
    let mut loading = Loading::begun(model, heed);
    loop {
        heed.stopped()?;
        let tools = offered(&mut underway)?;
        let started = Instant::now();
        let replied = model.talk(
            &Talk {
                messages: &underway.messages,
                tools: &tools,
                think: asking.think.unwrap_or(asking.depth.think()),
                sampling: underway.sampling(asking.depth),
                context: room::CONTEXT,
                stop: heed.stop,
            },
            &mut |heard| {
                loading.ended(heed);
                tell(heed, &heard);
            },
        );
        let reply = match replied {
            // Ollama could not read the call the model wrote. Asked the same again it would write the same.
            Err(ModelError::BadAnswer(_)) if underway.unreadable().is_ok() => {
                (heed.on)(Told::Again { amounts: &[] });
                underway.ask_again(String::new(), UNREADABLE_CALL.to_owned());
                continue;
            }
            replied => replied?,
        };
        // A turn that told no piece still ends the loading.
        loading.ended(heed);
        underway.way.loaded_ms = loading.ms;
        underway.thought(&reply.thinking);
        let (around, model_ms) = (
            underway::Around { conn, asking, heed },
            millis_since(started),
        );
        if !reply.calls.is_empty() && !tools.is_empty() {
            if let Some(ending) = underway.call(&around, reply.calls, model_ms)? {
                return Ok(underway.end(ending));
            }
            continue;
        }
        if let Some(closing) = written(&mut underway, reply.text, &around, model_ms)? {
            return Ok(underway.close(closing, asking));
        }
    }
}

/// The tools the model is offered, none past the last lookup and no question back in a reply, with the talk cut to
/// fit the context beside them.
fn offered(underway: &mut underway::Underway) -> Result<Vec<crate::ollama::ToolSpec>, ChatError> {
    let tools = if !underway.may_look_up() {
        Vec::new()
    } else if underway.replies() {
        calls::specs_of_a_reply()
    } else {
        calls::specs()
    };
    if !room::fit(
        &mut underway.messages,
        &tools,
        room::CONTEXT,
        &mut underway.question_at,
    ) {
        return Err(ChatError::TooLong);
    }
    Ok(tools)
}

/// Tells what the model thinks and writes as it comes. A call is told when it runs.
fn tell(heed: &Heed<'_>, heard: &Heard) {
    match heard {
        Heard::Thinking(text) => (heed.on)(Told::Thinking(text)),
        Heard::Text(text) => (heed.on)(Told::Writing(text)),
        Heard::Call(_) => {}
    }
}

/// What a text the model wrote leads to: how the question closes, or none where the model is asked again or the
/// lookups it wrote as its text ran, as calls of their tools would.
fn written(
    underway: &mut underway::Underway,
    text: String,
    around: &underway::Around<'_>,
    model_ms: u64,
) -> Result<Option<underway::Closing>, ChatError> {
    let (hint, amounts) = match calls::written(&text) {
        Some(calls::Written::Ending(Ok(ending))) => {
            return Ok(Some(underway::Closing::Ended(ending)));
        }
        Some(calls::Written::Ending(Err(reason))) => {
            underway.unreadable()?;
            (reason, Vec::new())
        }
        Some(calls::Written::Lookups(calls)) if underway.may_look_up() => {
            let ending = underway.call(around, calls, model_ms)?;
            return Ok(ending.map(underway::Closing::Ended));
        }
        // Past the last lookup a call is no answer either: the model is told so once, as a call would be.
        Some(calls::Written::Lookups(_)) => {
            underway.unreadable()?;
            (underway::no_more_lookups(), Vec::new())
        }
        _ => match underway.judge(text.trim().to_owned()) {
            underway::Judged::AskAgain { hint, amounts } => (hint, amounts),
            underway::Judged::LookUpFirst => {
                (around.heed.on)(Told::Again { amounts: &[] });
                underway.only_look_up(instructions::to_look_up(around.asking.today));
                return Ok(None);
            }
            underway::Judged::Answered(answer) => {
                return Ok(Some(underway::Closing::Text(answer)));
            }
        },
    };
    (around.heed.on)(Told::Again { amounts: &amounts });
    underway.ask_again(text, hint);
    Ok(None)
}

/// A time in milliseconds, a time too long for its type the longest.
fn millis_since(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The loading of a model that is not in memory when the question is asked, ended by its first sign.
struct Loading {
    since: Option<Instant>,
    /// How long it took, once it ended.
    ms: Option<u64>,
}

impl Loading {
    fn begun(model: &dyn LocalModel, heed: &Heed<'_>) -> Self {
        if model.loaded() {
            return Self {
                since: None,
                ms: None,
            };
        }
        (heed.on)(Told::Loading);
        Self {
            since: Some(Instant::now()),
            ms: None,
        }
    }

    fn ended(&mut self, heed: &Heed<'_>) {
        if let Some(since) = self.since.take() {
            let ms = millis_since(since);
            self.ms = Some(ms);
            (heed.on)(Told::Loaded { ms });
        }
    }
}

#[cfg(test)]
mod tests;
