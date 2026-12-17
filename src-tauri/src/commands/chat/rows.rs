//! The rows the window gets of what the chat kept: a message with its sources, its steps, their rows and its way.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::chat::{self, Choice, Chosen, FoundRow, Message, Source, StepRun, Way};
use crate::commands::{CommandError, id32};

/// A lookup of an answer as the way to it shows it: what it asked, what it found in one line and as rows, its times,
/// and what the model thought before it called it.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatStep {
    pub tool: String,
    pub asked: String,
    /// What it asked, each part apart.
    pub chips: Vec<String>,
    pub found: String,
    /// How long the lookup took.
    pub ms: u32,
    /// How long the model took to write the call before it.
    pub model_ms: u32,
    /// Empty for a later call of the same turn of the model and where the model did not think.
    pub thinking: String,
    /// The first of what it found, empty for a step kept before rows were kept.
    pub rows: Vec<ChatFoundRow>,
    /// How many it found of the kind of its rows.
    pub count: u32,
    /// Every booking it found, which "Alle in „Umsätze“" opens.
    pub bookings: Vec<u32>,
}

/// A thing a step found: a booking, a month, a document, an account, a category or a party. Empty where it has none.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatFoundRow {
    pub day: String,
    pub label: String,
    pub category: String,
    pub account: String,
    pub amount: String,
    /// The amount against the largest of the rows in percent, for a bar.
    pub share: Option<u32>,
    pub booking: Option<u32>,
    pub document: Option<u32>,
}

/// What the way to an answer held beyond its steps.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatWay {
    /// How long the question took, 0 for an answer kept before.
    pub ms: u32,
    /// How long the model took to load, none where it was loaded or for an answer kept before.
    pub loaded_ms: Option<u32>,
    /// The amounts the model was asked to write again, since no lookup returned them.
    pub corrected: Vec<String>,
    /// The amounts code took out of the answer.
    pub replaced: Vec<String>,
    /// The depth the question was answered at, none for an answer kept before an answer had one.
    pub depth: Option<chat::Depth>,
}

/// An amount of an answer, the step that returned it and the sources that prove it, as indexes into `sources`. The
/// step is none for an amount a lookup of an earlier question returned.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatProof {
    pub amount: String,
    pub step: Option<u32>,
    pub sources: Vec<u32>,
}

/// A part of an answer as the window draws it: text, a list, or a table with named columns.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ChatPart {
    Text {
        text: String,
    },
    List {
        items: Vec<String>,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

impl From<chat::parts::Part> for ChatPart {
    fn from(part: chat::parts::Part) -> Self {
        match part {
            chat::parts::Part::Text(text) => Self::Text { text },
            chat::parts::Part::List(items) => Self::List { items },
            chat::parts::Part::Table { columns, rows } => Self::Table { columns, rows },
        }
    }
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatSource {
    pub document: Option<u32>,
    pub booking: Option<u32>,
    /// What it is: the name of the document, or the party and the day of the booking.
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageRow {
    pub id: u32,
    pub role: chat::ChatRole,
    pub text: String,
    pub sources: Vec<ChatSource>,
    pub asked_at: String,
    pub steps: Vec<ChatStep>,
    pub proofs: Vec<ChatProof>,
    pub checked: u32,
    /// How many "Aufstellungen" the answer can open, each by its index.
    pub breakdowns: u32,
    /// What the model thought after its last call, before it wrote the answer, empty where it did not think. The
    /// thinking before each call stands with its step. An answer kept before that has all of its thinking here.
    pub thinking: String,
    /// The text in its parts, as the window draws it.
    pub parts: Vec<ChatPart>,
    /// The choices of an answer that asks back, empty for any other message.
    pub choices: Vec<ChatChoice>,
    /// Whether one of its choices may be taken or several, none for a message that asks nothing back.
    pub choosing: Option<chat::Choosing>,
    /// What the owner sent to a question back, none while it is open. A question back an owner message followed
    /// before its choice was kept is sent with nothing picked and no text.
    pub chosen: Option<ChatChosen>,
    /// The question back an owner's reply answers, none for any other message. A reply of choices alone has no
    /// sentence of the owner's own to show.
    pub reply_to: Option<u32>,
    /// The usual reading an answer took, with the others it offers as questions to ask.
    pub reading: Option<chat::Reading>,
    /// The model that wrote the answer, empty for a question and for an answer kept before the model was kept with it.
    pub model: String,
    /// The chat's own model the reader's answered in place of while the archive read.
    pub in_place_of: Option<String>,
    pub way: ChatWay,
}

pub(super) fn message_row(
    conn: &rusqlite::Connection,
    message: &Message,
) -> Result<ChatMessageRow, CommandError> {
    Ok(ChatMessageRow {
        id: id32(message.id)?,
        role: message.role,
        text: message.text.clone(),
        sources: message
            .sources
            .iter()
            .map(|source| source_row(conn, source))
            .collect::<Result<_, CommandError>>()?,
        asked_at: message.asked_at.clone(),
        steps: message.steps.iter().map(step_row).collect(),
        proofs: message
            .proofs
            .iter()
            .map(|proof| ChatProof {
                amount: proof.amount.clone(),
                // More steps than the type holds cannot be.
                step: proof
                    .step
                    .map(|step| u32::try_from(step).unwrap_or(u32::MAX)),
                sources: proof
                    .sources
                    .iter()
                    .filter_map(|proved| message.sources.iter().position(|source| source == proved))
                    .filter_map(|at| u32::try_from(at).ok())
                    .collect(),
            })
            .collect(),
        checked: message.checked,
        // More lookups than the type holds cannot be.
        breakdowns: u32::try_from(message.asked.len()).unwrap_or(0),
        parts: chat::parts::of(&message.text)
            .into_iter()
            .map(ChatPart::from)
            .collect(),
        choices: message.choices.iter().map(choice_row).collect(),
        choosing: message.choosing,
        chosen: message.chosen.as_ref().map(chosen_row),
        // An id beyond the window's type names no message the window has.
        reply_to: message.reply_to.and_then(|id| u32::try_from(id).ok()),
        reading: message.reading.clone(),
        model: message.model.clone(),
        in_place_of: message.in_place_of.clone(),
        way: way_row(&message.way),
        thinking: message
            .way
            .closing
            .clone()
            .unwrap_or_else(|| message.thinking.clone()),
    })
}

/// A choice of a question back as the window draws it: its label, what tells it apart, what it holds and who wrote it.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatChoice {
    pub label: String,
    /// The category of a party, the IBAN of an account, empty where nothing tells it apart.
    pub detail: String,
    /// How many bookings it holds in its period, none where it is no thing of the archive.
    pub count: Option<u32>,
    /// Its sum in its period as code writes it, "240,00 €", none where it is no thing of the archive.
    pub amount: Option<String>,
    pub by: chat::By,
    /// Ticked before the owner chooses.
    pub preselected: bool,
}

/// What the owner sent to a question back: the indices of the choices picked and the text of "Andere".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatChosen {
    pub picked: Vec<u32>,
    pub other: String,
}

fn choice_row(choice: &Choice) -> ChatChoice {
    ChatChoice {
        label: choice.label.clone(),
        detail: choice.detail.clone(),
        count: choice.count,
        amount: choice
            .cents
            .map(|cents| crate::money::Cents::new(cents.abs()).to_string()),
        by: choice.by,
        preselected: choice.preselected,
    }
}

fn chosen_row(chosen: &Chosen) -> ChatChosen {
    ChatChosen {
        picked: chosen.picked.iter().map(|at| clamped(*at)).collect(),
        other: chosen.other.clone(),
    }
}

fn way_row(way: &Way) -> ChatWay {
    ChatWay {
        ms: clamped(way.ms),
        loaded_ms: way.loaded_ms.map(clamped),
        corrected: way.corrected.clone(),
        replaced: way.replaced.clone(),
        depth: way.depth,
    }
}

/// A count or a time too large for the window's type as the largest.
pub(super) fn clamped(value: impl TryInto<u32>) -> u32 {
    value.try_into().unwrap_or(u32::MAX)
}

fn source_row(conn: &rusqlite::Connection, source: &Source) -> Result<ChatSource, CommandError> {
    Ok(match source {
        Source::Document(id) => ChatSource {
            document: Some(id32(*id)?),
            booking: None,
            label: crate::commands::money::document_line(conn, *id)?,
        },
        Source::Booking(id) => ChatSource {
            document: None,
            booking: Some(id32(*id)?),
            label: crate::commands::money::booking_line(conn, *id)?,
        },
    })
}

pub(super) fn step_row(step: &StepRun) -> ChatStep {
    ChatStep {
        tool: step.tool.clone(),
        asked: step.asked.clone(),
        chips: step.chips.clone(),
        found: step.found.clone(),
        ms: clamped(step.ms),
        model_ms: clamped(step.model_ms),
        thinking: step.thinking.clone(),
        rows: step.rows.iter().map(found_row).collect(),
        count: clamped(step.count),
        // An id beyond the window's type names no booking the window can open.
        bookings: step
            .bookings
            .iter()
            .filter_map(|id| u32::try_from(*id).ok())
            .collect(),
    }
}

fn found_row(row: &FoundRow) -> ChatFoundRow {
    ChatFoundRow {
        day: row.day.clone(),
        label: row.label.clone(),
        category: row.category.clone(),
        account: row.account.clone(),
        amount: row.amount.clone(),
        share: row.share.map(u32::from),
        booking: row.booking.and_then(|id| u32::try_from(id).ok()),
        document: row.document.and_then(|id| u32::try_from(id).ok()),
    }
}
