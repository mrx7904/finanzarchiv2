//! The commands of the chat (#42): the chats, their messages, asking, deleting. The model works on
//! a read-only connection of its own, the archive is locked only to read the history and to keep
//! the question and the answer.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;
use tauri_specta::Event as _;

use super::CommandError;
use crate::archive::Opened;
use crate::chat::{self, Message, Source};
use crate::intake::Intake;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatRow {
    pub id: u32,
    pub title: String,
    pub created_at: String,
    pub pinned: bool,
    /// The year its lookups are held to, none for the whole archive (#90).
    pub range: Option<i32>,
    /// When its last question was asked, which groups it under "Heute", "Letzte 7 Tage" or "Früher".
    pub last_asked: String,
}

/// A lookup of an answer as it ran (#90).
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatStep {
    pub tool: String,
    pub asked: String,
    pub found: String,
    pub ms: u32,
}

/// An amount of an answer, the step that returned it and the sources that prove it, as indexes into `sources`.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatProof {
    pub amount: String,
    pub step: u32,
    pub sources: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatSource {
    pub document: Option<u32>,
    pub booking: Option<u32>,
    /// What it is: the name of the document, or the party and the day of the booking (#58).
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageRow {
    pub id: u32,
    /// "owner" or "archive".
    pub role: String,
    pub text: String,
    pub sources: Vec<ChatSource>,
    pub asked_at: String,
    pub steps: Vec<ChatStep>,
    pub proofs: Vec<ChatProof>,
    pub checked: u32,
    /// How many "Aufstellungen" the answer can open, each by its index.
    pub breakdowns: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatAnswer {
    pub chat: u32,
    pub answer: ChatMessageRow,
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

fn message_row(
    conn: &rusqlite::Connection,
    message: &Message,
) -> Result<ChatMessageRow, CommandError> {
    Ok(ChatMessageRow {
        id: id32(message.id)?,
        role: message.role.clone(),
        text: message.text.clone(),
        sources: message
            .sources
            .iter()
            .map(|source| {
                Ok(match source {
                    Source::Document(id) => ChatSource {
                        document: Some(id32(*id)?),
                        booking: None,
                        label: super::money::document_line(conn, *id)?,
                    },
                    Source::Booking(id) => ChatSource {
                        document: None,
                        booking: Some(id32(*id)?),
                        label: super::money::booking_line(conn, *id)?,
                    },
                })
            })
            .collect::<Result<_, CommandError>>()?,
        asked_at: message.asked_at.clone(),
        steps: message
            .steps
            .iter()
            .map(|step| ChatStep {
                tool: step.tool.clone(),
                asked: step.asked.clone(),
                found: step.found.clone(),
                ms: u32::try_from(step.ms).unwrap_or(u32::MAX),
            })
            .collect(),
        proofs: message
            .proofs
            .iter()
            .map(|proof| ChatProof {
                amount: proof.amount.clone(),
                step: u32::try_from(proof.step).unwrap_or(u32::MAX),
                sources: proof
                    .sources
                    .iter()
                    .filter_map(|(kind, id)| {
                        message.sources.iter().position(|source| match source {
                            Source::Document(own) => kind == "document" && own == id,
                            Source::Booking(own) => kind == "booking" && own == id,
                        })
                    })
                    .filter_map(|at| u32::try_from(at).ok())
                    .collect(),
            })
            .collect(),
        checked: message.checked,
        breakdowns: u32::try_from(message.asked.len()).unwrap_or(0),
    })
}

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&crate::archive::Archive) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    run(ready)
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_chats(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<ChatRow>, CommandError> {
    with_ready(&archive, |ready| {
        chat::chats(ready.connection())
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|one| {
                Ok(ChatRow {
                    id: id32(one.id)?,
                    title: one.title,
                    created_at: one.created_at,
                    pinned: one.pinned,
                    range: one.range,
                    last_asked: one.last_asked,
                })
            })
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn chat_messages(
    archive: State<'_, Arc<Mutex<Opened>>>,
    chat: u32,
) -> Result<Vec<ChatMessageRow>, CommandError> {
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        chat::messages(conn, i64::from(chat))
            .map_err(|_| CommandError::internal())?
            .iter()
            .map(|message| message_row(conn, message))
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn delete_chat(archive: State<'_, Arc<Mutex<Opened>>>, chat: u32) -> Result<(), CommandError> {
    with_ready(&archive, |ready| {
        chat::delete(ready.connection(), i64::from(chat)).map_err(|_| CommandError::internal())
    })
}

/// A lookup of the answer being made, sent as it finishes (#90).
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct ChatStepDone {
    pub step: ChatStep,
}

/// Asks the archive, in a new chat or one that exists. The answer is checked before it is kept.
#[tauri::command]
#[specta::specta]
pub async fn ask_chat(
    app: tauri::AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    intake: State<'_, Arc<Intake>>,
    chat: Option<u32>,
    question: String,
    range: Option<i32>,
) -> Result<ChatAnswer, CommandError> {
    let question = question.trim().to_owned();
    if question.is_empty() {
        return Err(CommandError::refused("Die Frage ist leer.".into()));
    }
    let model = intake.model().ok_or_else(|| {
        CommandError::refused("Das Modell ist nicht bereit. Läuft Ollama?".into())
    })?;
    let (path, history) = with_ready(&archive, |ready| {
        let history = match chat {
            Some(chat) => chat::history(ready.connection(), i64::from(chat))
                .map_err(|_| CommandError::internal())?,
            None => Vec::new(),
        };
        Ok((ready.path().to_path_buf(), history))
    })?;
    let asked = question.clone();
    let answer = tauri::async_runtime::spawn_blocking(move || {
        let conn = chat::read_only(&path).map_err(|_| CommandError::internal())?;
        let today = jiff::tz::Offset::UTC
            .to_datetime(jiff::Timestamp::now())
            .date();
        // Each lookup is told to the window as it finishes (#90).
        let on_step = |step: &chat::StepRun| {
            let _ = ChatStepDone {
                step: ChatStep {
                    tool: step.tool.clone(),
                    asked: step.asked.clone(),
                    found: step.found.clone(),
                    ms: u32::try_from(step.ms).unwrap_or(u32::MAX),
                },
            }
            .emit(&app);
        };
        chat::answer_watched(
            &conn,
            model.as_ref(),
            &asked,
            &history,
            today,
            range,
            &on_step,
        )
        .map_err(|error| CommandError::refused(error.to_string()))
    })
    .await
    .map_err(|_| CommandError::internal())??;
    let archive = Arc::clone(&archive);
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        let now = jiff::Timestamp::now();
        let chat = match chat {
            Some(chat) => i64::from(chat),
            None => chat::new_chat(conn, &question, now).map_err(|_| CommandError::internal())?,
        };
        chat::set_range(conn, chat, range).map_err(|_| CommandError::internal())?;
        chat::add(conn, chat, "owner", &question, &[], now)
            .map_err(|_| CommandError::internal())?;
        // Each "Aufstellung" keeps the day it was made and its sum then, so a changed archive is told later.
        let mut answer = answer;
        for asked in &mut answer.asked {
            asked.made_at = now.to_string();
            asked.sum_then = super::breakdown::of(conn, asked)?.map(|made| i64::from(made.sum));
        }
        let id =
            chat::add_answer(conn, chat, &answer, now).map_err(|_| CommandError::internal())?;
        let kept = chat::messages(conn, chat)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .find(|message| message.id == id)
            .ok_or_else(CommandError::internal)?;
        Ok(ChatAnswer {
            chat: id32(chat)?,
            answer: message_row(conn, &kept)?,
        })
    })
}

/// The chats whose title, questions or answers hold the words (#90).
#[tauri::command(async)]
#[specta::specta]
pub fn search_chats(
    archive: State<'_, Arc<Mutex<Opened>>>,
    text: String,
) -> Result<Vec<u32>, CommandError> {
    with_ready(&archive, |ready| {
        chat::search(ready.connection(), &text)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(id32)
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn pin_chat(
    archive: State<'_, Arc<Mutex<Opened>>>,
    chat: u32,
    pinned: bool,
) -> Result<(), CommandError> {
    with_ready(&archive, |ready| {
        chat::set_pinned(ready.connection(), i64::from(chat), pinned)
            .map_err(|_| CommandError::internal())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn rename_chat(
    archive: State<'_, Arc<Mutex<Opened>>>,
    chat: u32,
    title: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |ready| {
        chat::rename(ready.connection(), i64::from(chat), &title)
            .map_err(|_| CommandError::internal())
    })
}

/// The "Aufstellung" of an answer, made anew from the bookings (#90).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_breakdown(
    archive: State<'_, Arc<Mutex<Opened>>>,
    message: u32,
    index: u32,
) -> Result<Option<super::breakdown::Breakdown>, CommandError> {
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        let asked =
            chat::asked_of(conn, i64::from(message)).map_err(|_| CommandError::internal())?;
        match asked.get(usize::try_from(index).unwrap_or(usize::MAX)) {
            Some(asked) => super::breakdown::of(conn, asked),
            None => Ok(None),
        }
    })
}

/// Three questions the archive can answer, taken from what it holds, for an empty chat (#90).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_starters(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<String>, CommandError> {
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        let mut out = Vec::new();
        let years = crate::evaluations::years(conn).map_err(|_| CommandError::internal())?;
        if let Some(year) = years.first().copied() {
            let evaluated =
                crate::evaluations::year(conn, year).map_err(|_| CommandError::internal())?;
            let largest = |side| {
                evaluated
                    .categories
                    .iter()
                    .filter(|part| part.side == side && part.name.is_some())
                    .max_by_key(|part| part.sum.cents)
            };
            if let Some(name) =
                largest(crate::evaluations::Side::Spending).and_then(|part| part.name.clone())
            {
                out.push(format!("Wie viel ging {year} für {name} weg?"));
            }
            if let Some(name) = evaluated
                .parties
                .iter()
                .filter(|part| part.side == crate::evaluations::Side::Income && part.name.is_some())
                .max_by_key(|part| part.sum.cents)
                .and_then(|part| part.name.clone())
            {
                out.push(format!("Was kam {year} von {name}?"));
            }
            out.push(format!("Was habe ich {year} eingenommen und ausgegeben?"));
        }
        out.push("Welche Rechnungen sind noch offen?".to_owned());
        out.truncate(3);
        Ok(out)
    })
}
