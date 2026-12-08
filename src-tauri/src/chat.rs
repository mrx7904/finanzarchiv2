//! The chat over the archive: the local model reaches data only through fixed lookups that reuse
//! the core's own reads, on a connection that opens the archive read-only. Code formats every
//! amount of a lookup, checks every amount of the answer against them, and the sources of an
//! answer are the documents and bookings the lookups returned (knowledge/decision-chat.md).

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use jiff::civil::Date;
#[cfg(test)]
use rusqlite::params;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ollama::{LocalModel, ModelError, Question};

mod amounts;
pub mod breakdown;
mod kept;
mod lookups;

pub use amounts::unchecked;
pub use kept::{
    ARCHIVE, Chat, Message, OWNER, add_answer, add_question, asked_of, chats, delete, history,
    messages, new_chat, rename, search, set_pinned, set_range,
};
use lookups::Tool;
pub use lookups::{BookingHit, LookedUp, Step, booking_hits, contains_all, lookup, words};

/// The answer when every lookup found nothing.
pub const NOTHING_FOUND: &str = "Dazu habe ich im Archiv nichts gefunden.";
/// The answer when the model kept writing amounts no lookup returned.
pub const NO_SURE_NUMBERS: &str =
    "Die Zahlen dazu kann ich nicht sicher wiedergeben. Die Quellen stehen unten.";
/// The answer when the model wrote no text, also when asked again.
pub const NO_TEXT: &str =
    "Darauf konnte ich keine Antwort schreiben. Frag gern noch einmal anders.";
pub const MAX_LOOKUPS: usize = 4;
/// The turns of the chat that go with a question, so "Und 2025?" works.
pub const MAX_TURNS: usize = 6;

/// What a step of the model says where it names no lookup the app has.
const SOME_LOOKUP: &str = "Nachschlagen";
const NOTHING: &str = "nichts";

/// Why a question has no answer: the model failed, or the archive its lookups read.
#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("Das Archiv ließ sich für die Antwort nicht lesen.")]
    Archive(#[from] rusqlite::Error),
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
    pub ms: u64,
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
    /// The index of the step in `Answer::steps`.
    pub step: usize,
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
}

/// A turn of a chat: the owner's question and the archive's answer after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub question: String,
    pub answer: String,
}

/// A question as the owner asks it: on a day, after the turns of its chat so far, and within a year where `range`
/// names one, so a lookup of another year is refused before it runs.
#[derive(Debug, Clone, Copy)]
pub struct Asking<'a> {
    pub question: &'a str,
    pub history: &'a [Turn],
    pub today: Date,
    pub range: Option<i32>,
}

/// Answers a question over the whole archive.
pub fn answer(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
) -> Result<Answer, ChatError> {
    answer_watched(conn, model, asking, &|_| {})
}

/// `answer`, telling each lookup as it finishes, so the window shows the steps while the model works.
pub fn answer_watched(
    conn: &Connection,
    model: &dyn LocalModel,
    asking: &Asking<'_>,
    on_step: &dyn Fn(&StepRun),
) -> Result<Answer, ChatError> {
    let Asking {
        question,
        history,
        today,
        range,
    } = *asking;
    let instructions = instructions(today);
    let mut talk = Talk::begin(question, history);
    loop {
        let may = if talk.lookups.len() >= MAX_LOOKUPS {
            May::AnswerOnly
        } else {
            May::LookUp
        };
        let step = ask_step(model, &instructions, &talk.prompt, may)?;
        if step.action == "lookup" && may == May::LookUp {
            on_step(talk.look_up(conn, step, today, range)?);
            continue;
        }
        let text = step.text.unwrap_or_default().trim().to_owned();
        match talk.judge(text) {
            Judged::AskAgain(hint) => talk.prompt.push_str(&hint),
            Judged::Answered(text) => return Ok(talk.finish(text)),
        }
    }
}

/// The archive opened read-only for the lookups: SQLite refuses every write on it.
pub fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

/// What the model may do with its next step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum May {
    LookUp,
    AnswerOnly,
}

fn schema(may: May) -> Value {
    let tools: Vec<&str> = Tool::ALL.iter().map(|tool| tool.code()).collect();
    let actions = match may {
        May::AnswerOnly => json!(["answer"]),
        May::LookUp => json!(["lookup", "answer"]),
    };
    json!({
        "type": "object",
        "properties": {
            "action": { "enum": actions },
            "tool": { "enum": tools },
            "year": { "type": "integer" },
            "month": { "type": "integer" },
            "query": { "type": "string" },
            "text": { "type": "string" },
        },
        "required": ["action"],
    })
}

fn instructions(today: Date) -> String {
    let tools: Vec<String> = Tool::ALL
        .iter()
        .map(|tool| format!("- {}: {}", tool.code(), tool.takes()))
        .collect();
    format!(
        "Du beantwortest Fragen zum Finanzarchiv eines Privathaushalts, auf Deutsch, kurz und freundlich. \
Heute ist der {}. Ohne Jahr ist das laufende Jahr {} gemeint. \
Schlage zuerst nach (action lookup mit tool und seinen Angaben), dann antworte (action answer mit text). \
Nenne nur Beträge, die genau so in den Ergebnissen stehen, rechne nicht selbst. \
Gib keine Steuer-, Anlage- oder Finanzberatung.\nAbfragen:\n{}",
        crate::days::german(today),
        today.year(),
        tools.join("\n")
    )
}

fn ask_step(
    model: &dyn LocalModel,
    instructions: &str,
    prompt: &str,
    may: May,
) -> Result<Step, ModelError> {
    let schema = schema(may);
    let text = model.ask(&Question {
        system: instructions,
        prompt,
        schema: &schema,
        images: &[],
    })?;
    serde_json::from_str(&text).map_err(|error| ModelError::BadAnswer(error.to_string()))
}

/// What one lookup returned that an answer may rest on.
struct Returned {
    amounts: BTreeSet<String>,
    sources: Vec<Source>,
}

enum Judged {
    /// The hint the model is asked again with.
    AskAgain(String),
    Answered(String),
}

/// A question on its way to its answer: what the model was told and what its lookups returned.
struct Talk {
    prompt: String,
    amounts: BTreeSet<String>,
    sources: Vec<Source>,
    lookups: Vec<String>,
    steps: Vec<StepRun>,
    /// One per step, in the order of `steps`.
    returned: Vec<Returned>,
    asked: Vec<Asked>,
    all_empty: bool,
    taxes: bool,
    /// Each reminder is given once.
    pressed_for_a_text: bool,
    reminded_to_look_up: bool,
    corrected: bool,
}

impl Talk {
    fn begin(question: &str, history: &[Turn]) -> Self {
        let mut prompt = String::new();
        for turn in history.iter().rev().take(MAX_TURNS).rev() {
            prompt.push_str(&format!(
                "Frage: {}\nAntwort: {}\n",
                turn.question, turn.answer
            ));
        }
        prompt.push_str(&format!("Frage: {question}\n"));
        Self {
            prompt,
            amounts: BTreeSet::new(),
            sources: Vec::new(),
            lookups: Vec::new(),
            steps: Vec::new(),
            returned: Vec::new(),
            asked: Vec::new(),
            all_empty: true,
            taxes: false,
            pressed_for_a_text: false,
            reminded_to_look_up: false,
            corrected: false,
        }
    }

    /// Runs the lookup of a step and keeps what it returned. Answers the step as it ran.
    fn look_up(
        &mut self,
        conn: &Connection,
        mut step: Step,
        today: Date,
        range: Option<i32>,
    ) -> rusqlite::Result<&StepRun> {
        // A chat held to a year asks in that year when the model names none.
        if step.year.is_none() {
            step.year = range;
        }
        let year = step.year.unwrap_or_else(|| i32::from(today.year()));
        let started = Instant::now();
        let tool = step.tool.as_deref().and_then(Tool::of);
        let searched = tool.map_or(step.year, |tool| tool.year_searched(&step, today));
        // Bookings of a month without a year are searched in the running year, and kept with it.
        if tool == Some(Tool::Bookings) {
            step.year = searched;
        }
        let outside = range
            .filter(|range| *range != year && !tool.is_some_and(Tool::has_no_year))
            .map(|range| format!("außerhalb des Bereichs {range}"));
        let found = match &outside {
            Some(refusal) => LookedUp {
                lines: vec![refusal.clone()],
                empty: true,
                ..LookedUp::default()
            },
            None => lookup(conn, &step, today)?,
        };
        self.steps.push(StepRun {
            tool: tool.map_or(SOME_LOOKUP, Tool::word).to_owned(),
            asked: asked_in_words(&step, searched),
            found: match outside {
                Some(refusal) => refusal,
                None if found.empty => NOTHING.to_owned(),
                None => found.lines.first().cloned().unwrap_or_default(),
            },
            // A time too long for its type is the longest.
            ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        });
        if !found.empty && tool.is_some_and(Tool::is_over_bookings) {
            self.asked.push(asked_over_bookings(&step, searched));
        }
        self.keep(&step, found);
        Ok(&self.steps[self.steps.len() - 1])
    }

    fn keep(&mut self, step: &Step, found: LookedUp) {
        let call = format!(
            "{}({}, {}, {})",
            step.tool.clone().unwrap_or_default(),
            step.query.clone().unwrap_or_default(),
            step.year.map(|year| year.to_string()).unwrap_or_default(),
            step.month
                .map(|month| month.to_string())
                .unwrap_or_default()
        );
        self.prompt.push_str(&format!(
            "Ergebnis {call}:\n{}\n",
            if found.lines.is_empty() {
                NOTHING.to_owned()
            } else {
                found.lines.join("\n")
            }
        ));
        self.returned.push(Returned {
            amounts: found.amounts.clone(),
            sources: found.sources.clone(),
        });
        self.all_empty &= found.empty;
        self.taxes |= found.taxes;
        self.amounts.extend(found.amounts);
        for source in found.sources {
            if !self.sources.contains(&source) {
                self.sources.push(source);
            }
        }
        self.lookups.push(call);
    }

    /// Holds the text of the model against what the lookups returned. Every answer after a lookup that touched
    /// taxes carries the notice, whatever it says.
    fn judge(&mut self, text: String) -> Judged {
        match self.weigh(text) {
            Judged::Answered(text) if self.taxes => {
                Judged::Answered(format!("{text}\n\n{}", crate::taxes::CHECK_NOTICE))
            }
            judged => judged,
        }
    }

    fn weigh(&mut self, text: String) -> Judged {
        // A step without a text, a lookup past the last one included, is asked once more.
        if text.is_empty() {
            return once(
                &mut self.pressed_for_a_text,
                "Hinweis: Antworte jetzt mit action answer und einem text.\n".to_owned(),
                NO_TEXT,
            );
        }
        let wrong = unchecked(&text, &self.amounts);
        if self.lookups.is_empty() {
            // A number without a lookup is refused.
            if wrong.is_empty() {
                return Judged::Answered(text);
            }
            return once(
                &mut self.reminded_to_look_up,
                "Hinweis: Schlage zuerst nach, bevor du Beträge nennst.\n".to_owned(),
                NO_SURE_NUMBERS,
            );
        }
        if self.all_empty {
            self.sources.clear();
            return Judged::Answered(NOTHING_FOUND.to_owned());
        }
        if !wrong.is_empty() {
            return once(
                &mut self.corrected,
                format!(
                    "Deine Antwort war: {text}\nDiese Beträge stehen in keinem Ergebnis: {}. Antworte noch einmal und übernimm die Beträge genau.\n",
                    wrong.join(", ")
                ),
                NO_SURE_NUMBERS,
            );
        }
        Judged::Answered(text)
    }

    /// The answer with what proves it: each amount it names with the lookup that returned it and
    /// the sources of that lookup the answer shows.
    fn finish(self, text: String) -> Answer {
        let mut proofs: Vec<Proof> = Vec::new();
        for named in amounts::written_in(&text) {
            if proofs.iter().any(|proof| proof.amount == named) {
                continue;
            }
            let returning = self
                .returned
                .iter()
                .enumerate()
                .find(|(_, returned)| returned.amounts.contains(&named));
            if let Some((step, returned)) = returning {
                proofs.push(Proof {
                    amount: named,
                    step,
                    sources: returned
                        .sources
                        .iter()
                        .filter(|source| self.sources.contains(source))
                        .copied()
                        .collect(),
                });
            }
        }
        Answer {
            text,
            // A count too large for its type is the largest.
            checked: u32::try_from(proofs.len()).unwrap_or(u32::MAX),
            sources: self.sources,
            lookups: self.lookups,
            steps: self.steps,
            proofs,
            asked: self.asked,
        }
    }
}

/// The hint the first time, then the answer that stands in for the model's.
fn once(given: &mut bool, hint: String, instead: &str) -> Judged {
    if *given {
        return Judged::Answered(instead.to_owned());
    }
    *given = true;
    Judged::AskAgain(hint)
}

/// What a step asked, for the line of steps: its query, the year it searched in and its month.
fn asked_in_words(step: &Step, searched: Option<i32>) -> String {
    [
        step.query.clone().unwrap_or_default(),
        searched.map(|year| year.to_string()).unwrap_or_default(),
        step.month
            .map(|month| format!("{month:02}"))
            .unwrap_or_default(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

/// `searched` is none for bookings searched in every year.
fn asked_over_bookings(step: &Step, searched: Option<i32>) -> Asked {
    Asked {
        tool: step.tool.clone().unwrap_or_default(),
        query: step.query.clone().unwrap_or_default(),
        year: searched,
        month: step.month,
        made_at: String::new(),
        sum_then: None,
    }
}

#[cfg(test)]
mod tests;
