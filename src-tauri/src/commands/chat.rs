//! The commands of the chat: the chats, their messages, asking, deleting. The model works on a read-only connection
//! of its own, the archive is locked only to read the history and to keep the question and the answer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;
use tauri_specta::Event as _;

use super::{CommandError, with_archive, with_ready};
use crate::archive::Opened;
use crate::chat::{self, Answer, Told};
use crate::commands::id32;
use crate::evaluations::{Part, Side};
use crate::intake::Intake;
use crate::ollama::LocalModel;
pub use rows::{
    ChatChoice, ChatChosen, ChatFoundRow, ChatMessageRow, ChatPart, ChatProof, ChatSource,
    ChatStep, ChatWay,
};
use rows::{clamped, message_row, step_row};

mod rows;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatRow {
    pub id: u32,
    pub title: String,
    pub created_at: String,
    pub pinned: bool,
    /// The year its lookups are held to, none for the whole archive.
    pub range: Option<i32>,
    /// How much its answers say.
    pub depth: chat::DepthChosen,
    /// When its last question was asked, which groups it under "Heute", "Letzte 7 Tage" or "Früher".
    pub last_asked: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatAnswer {
    pub chat: u32,
    pub answer: ChatMessageRow,
}

/// The model is not in memory and is loaded for the question.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatLoading;

/// The model gave its first sign after it was loaded, so long after `ChatLoading`.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatLoaded {
    pub ms: u32,
}

/// The model is asked to write its text again: what it wrote so far goes. `amounts` are those of its text no lookup
/// returned, empty where it is asked again for another reason.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatAgain {
    pub amounts: Vec<String>,
}

/// A lookup of the answer being made, sent as it finishes.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct ChatStepDone {
    pub step: ChatStep,
}

/// A piece of the thinking of the model, sent as it is written.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatThinking {
    pub text: String,
}

/// A lookup the model called, sent as it begins: the lookup in words and what it asks, whole and each part apart.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatCallBegun {
    pub tool: String,
    pub asked: String,
    pub chips: Vec<String>,
}

/// A piece of the text the model writes, sent as it is written. The answer the window gets may differ: code checks
/// it first.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatWriting {
    pub text: String,
}

/// The question ended: answered, failed, or stopped by `stop_chat`.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ChatEnded {
    pub stopped: bool,
}

/// The flag that stops the question that runs. The window asks one question at a time.
static STOP: AtomicBool = AtomicBool::new(false);

const STARTERS: usize = 3;

#[tauri::command(async)]
#[specta::specta]
pub fn list_chats(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<ChatRow>, CommandError> {
    with_ready(&archive, |conn| {
        chat::chats(conn)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|one| {
                Ok(ChatRow {
                    id: id32(one.id)?,
                    title: one.title,
                    created_at: one.created_at,
                    pinned: one.pinned,
                    range: one.range,
                    depth: one.depth,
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
    with_ready(&archive, |conn| {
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
    with_ready(&archive, |conn| {
        chat::delete(conn, i64::from(chat)).map_err(|_| CommandError::internal())
    })
}

/// Asks the archive, in a new chat or one that exists, or sends the owner's reply to a question back of the chat. The
/// answer is checked before it is kept, a reply with it and with what it chose, or nothing of them. Refused for an
/// empty question, a reply that does not fit its question back, and while the model is not ready.
#[tauri::command]
#[specta::specta]
pub async fn ask_chat(
    app: tauri::AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    intake: State<'_, Arc<Intake>>,
    asked: ChatQuestion,
) -> Result<ChatAnswer, CommandError> {
    let ChatQuestion {
        chat,
        question,
        range,
        depth,
        reply,
    } = asked;
    let question = question.trim().to_owned();
    if question.is_empty() && reply.is_none() {
        return Err(CommandError::refused("Die Frage ist leer.".into()));
    }
    let reader = intake.model().ok_or_else(|| {
        CommandError::refused("Das Modell ist nicht bereit. Läuft Ollama?".into())
    })?;
    let (path, history, own, reply) = with_archive(&archive, |ready| {
        let conn = ready.connection();
        let history = match chat {
            Some(chat) => {
                chat::history(conn, i64::from(chat)).map_err(|_| CommandError::internal())?
            }
            None => Vec::new(),
        };
        let reply = reply_of(conn, chat, reply)?;
        let own = crate::readers::model::chat_own(conn).map_err(|_| CommandError::internal())?;
        Ok((ready.path().to_path_buf(), history, own, reply))
    })?;
    // A chat model chosen is read at each question, so a new choice counts from the next.
    let own =
        crate::ollama::own_model(own).map_err(|error| CommandError::refused(error.to_string()))?;
    let asking = ToAsk {
        path,
        question: reply
            .as_ref()
            .map_or(question, chat::CheckedReply::sentence),
        history,
        range,
        depth,
        reply,
    };
    STOP.store(false, Ordering::SeqCst);
    let (asked, answer) = tauri::async_runtime::spawn_blocking(move || {
        // Who answers asks Ollama what it has loaded, so it is settled away from the async runtime.
        let answering = crate::ollama::answering(&reader, own);
        answer_of(&app, answering.model, &asking).map(|mut answer| {
            answer.in_place_of = answering.in_place_of;
            (asking, answer)
        })
    })
    .await
    .map_err(|_| CommandError::internal())??;
    with_ready(&archive, |conn| {
        keep(conn, chat.map(i64::from), &asked, answer)
    })
}

/// Stops the question that runs: the model's work is cut and nothing of it is kept.
#[tauri::command(async)]
#[specta::specta]
pub fn stop_chat() {
    STOP.store(true, Ordering::SeqCst);
}

/// The chats whose title, questions or answers hold the words.
#[tauri::command(async)]
#[specta::specta]
pub fn search_chats(
    archive: State<'_, Arc<Mutex<Opened>>>,
    text: String,
) -> Result<Vec<u32>, CommandError> {
    with_ready(&archive, |conn| {
        chat::search(conn, &text)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(|id| id32(id))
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
    with_ready(&archive, |conn| {
        chat::set_pinned(conn, i64::from(chat), pinned).map_err(|_| CommandError::internal())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn rename_chat(
    archive: State<'_, Arc<Mutex<Opened>>>,
    chat: u32,
    title: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        chat::rename(conn, i64::from(chat), &title).map_err(|_| CommandError::internal())
    })
}

/// The "Aufstellung" of an answer, made anew from the bookings. None for an answer that has none at `index`.
#[tauri::command(async)]
#[specta::specta]
pub fn chat_breakdown(
    archive: State<'_, Arc<Mutex<Opened>>>,
    message: u32,
    index: u32,
) -> Result<Option<super::breakdown::Breakdown>, CommandError> {
    with_ready(&archive, |conn| {
        let asked =
            chat::asked_of(conn, i64::from(message)).map_err(|_| CommandError::internal())?;
        // An index beyond the type names no "Aufstellung".
        match asked.get(usize::try_from(index).unwrap_or(usize::MAX)) {
            Some(asked) => super::breakdown::of(conn, asked),
            None => Ok(None),
        }
    })
}

/// Three questions the archive can answer, taken from what it holds, for an empty chat.
#[tauri::command(async)]
#[specta::specta]
pub fn chat_starters(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<String>, CommandError> {
    with_ready(&archive, |conn| {
        let mut starters = Vec::new();
        let years = crate::evaluations::years(conn).map_err(|_| CommandError::internal())?;
        if let Some(year) = years.first().copied() {
            let evaluated =
                crate::evaluations::year(conn, year).map_err(|_| CommandError::internal())?;
            if let Some(name) = largest(&evaluated.categories, Side::Spending) {
                starters.push(format!("Wie viel ging {year} für {name} weg?"));
            }
            if let Some(name) = largest(&evaluated.parties, Side::Income) {
                starters.push(format!("Was kam {year} von {name}?"));
            }
            starters.push(format!("Was habe ich {year} eingenommen und ausgegeben?"));
        }
        starters.push("Welche Rechnungen sind noch offen?".to_owned());
        starters.truncate(STARTERS);
        Ok(starters)
    })
}

/// The name of the largest part of a side that has a name.
fn largest(parts: &[Part], side: Side) -> Option<String> {
    parts
        .iter()
        .filter(|part| part.side == side && part.name.is_some())
        .max_by_key(|part| part.sum.cents)
        .and_then(|part| part.name.clone())
}

/// A question as the window asks it: in the chat `chat`, a new one where none, within the year `range` where one is
/// named, answered at the depth chosen for the chat. With `reply` it is the owner's reply to a question back of the
/// chat, and `question` is not read: the reply is asked and kept as the sentence the core makes of it.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct ChatQuestion {
    pub chat: Option<u32>,
    pub question: String,
    pub range: Option<i32>,
    pub depth: chat::DepthChosen,
    pub reply: Option<ChatReply>,
}

/// What the owner sends to a question back: its message, the indices of the choices picked and the text of
/// "Andere", empty where none was written.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct ChatReply {
    pub message: u32,
    pub chosen: Vec<u32>,
    pub other: String,
}

/// What a question is asked with, away from the archive.
struct ToAsk {
    path: std::path::PathBuf,
    question: String,
    history: Vec<chat::Turn>,
    range: Option<i32>,
    depth: chat::DepthChosen,
    /// The reply checked against its question back, none for a question of the owner's own.
    reply: Option<chat::CheckedReply>,
}

/// The reply checked against the question back it answers in `chat`, or refused with why. None where none was sent.
fn reply_of(
    conn: &rusqlite::Connection,
    chat: Option<u32>,
    reply: Option<ChatReply>,
) -> Result<Option<chat::CheckedReply>, CommandError> {
    let Some(reply) = reply else {
        return Ok(None);
    };
    let Some(chat) = chat else {
        return Err(CommandError::refused(
            chat::Unfit::NoQuestionBack.to_string(),
        ));
    };
    // An index beyond the core's type names no choice, as one beyond the choices does.
    let picked: Vec<usize> = reply
        .chosen
        .iter()
        .map(|at| usize::try_from(*at).unwrap_or(usize::MAX))
        .collect();
    chat::checked_reply(
        conn,
        i64::from(chat),
        i64::from(reply.message),
        chat::Chosen {
            picked,
            other: reply.other,
        },
    )
    .map_err(|_| CommandError::internal())?
    .map(Some)
    .map_err(|unfit| CommandError::refused(unfit.to_string()))
}

fn answer_of(
    app: &tauri::AppHandle,
    model: Arc<dyn LocalModel>,
    asking: &ToAsk,
) -> Result<Answer, CommandError> {
    let conn = chat::read_only(&asking.path).map_err(|_| CommandError::internal())?;
    let on = |told: Told<'_>| tell(app, told);
    let asked = chat::Asking {
        question: &asking.question,
        history: &asking.history,
        today: crate::days::local_today(),
        range: asking.range,
        depth: asking.depth.resolved(&asking.question, &asking.history),
        think: None,
        reply: asking.reply.as_ref().map(chat::CheckedReply::asking),
    };
    chat::answer_watched(
        &conn,
        model.as_ref(),
        &asked,
        &chat::Heed {
            on: &on,
            stop: &STOP,
        },
    )
    .map_err(|error| match error {
        chat::ChatError::Model(failed) => CommandError::refused(failed.to_string()),
        chat::ChatError::Archive(_) => CommandError::internal(),
        refused @ (chat::ChatError::Unreadable | chat::ChatError::TooLong) => {
            CommandError::refused(refused.to_string())
        }
    })
}

/// Tells the window what the chat does. What the window does not hear of is still part of the answer it gets.
fn tell(app: &tauri::AppHandle, told: Told<'_>) {
    let _ = match told {
        Told::Loading => ChatLoading.emit(app),
        Told::Loaded { ms } => ChatLoaded { ms: clamped(ms) }.emit(app),
        Told::Again { amounts } => ChatAgain {
            amounts: amounts.to_vec(),
        }
        .emit(app),
        Told::Thinking(text) => ChatThinking {
            text: text.to_owned(),
        }
        .emit(app),
        Told::Writing(text) => ChatWriting {
            text: text.to_owned(),
        }
        .emit(app),
        Told::CallBegun { tool, asked, chips } => ChatCallBegun {
            tool: tool.to_owned(),
            asked: asked.to_owned(),
            chips: chips.to_vec(),
        }
        .emit(app),
        Told::StepDone(step) => ChatStepDone {
            step: step_row(step),
        }
        .emit(app),
        Told::End { stopped } => ChatEnded { stopped }.emit(app),
    };
}

/// Keeps the question and its answer together, in a new chat where `chat` is none.
fn keep(
    conn: &rusqlite::Connection,
    chat: Option<i64>,
    asked: &ToAsk,
    answer: Answer,
) -> Result<ChatAnswer, CommandError> {
    let tx = crate::archive::atomic(conn).map_err(|_| CommandError::internal())?;
    let kept = keep_in(&tx, chat, asked, answer)?;
    tx.commit().map_err(|_| CommandError::internal())?;
    Ok(kept)
}

/// Keeps the owner's question, or the reply with what it chose on its question back. A question back that was sent
/// since the reply was checked, by a second click, refuses the reply.
fn keep_question(
    conn: &rusqlite::Connection,
    chat: i64,
    asked: &ToAsk,
    now: jiff::Timestamp,
) -> Result<(), CommandError> {
    let internal = |_| CommandError::internal();
    let Some(reply) = &asked.reply else {
        return chat::add_question(conn, chat, &asked.question, now)
            .map(|_| ())
            .map_err(internal);
    };
    if !chat::choose(conn, reply.card, &reply.chosen).map_err(internal)? {
        return Err(CommandError::refused(chat::Unfit::Sent.to_string()));
    }
    chat::add_reply(conn, reply.card, &asked.question, now)
        .map(|_| ())
        .map_err(internal)
}

fn keep_in(
    conn: &rusqlite::Connection,
    chat: Option<i64>,
    asked: &ToAsk,
    mut answer: Answer,
) -> Result<ChatAnswer, CommandError> {
    let now = jiff::Timestamp::now();
    let question = asked.question.as_str();
    let kept_in = match chat {
        Some(chat) => chat,
        None => chat::new_chat(conn, question, now).map_err(|_| CommandError::internal())?,
    };
    chat::set_range(conn, kept_in, asked.range).map_err(|_| CommandError::internal())?;
    chat::set_depth(conn, kept_in, asked.depth).map_err(|_| CommandError::internal())?;
    keep_question(conn, kept_in, asked, now)?;
    // Each "Aufstellung" keeps the day it was made and its sum then, so a changed archive is told later.
    for lookup in &mut answer.asked {
        lookup.made_at = now.to_string();
        lookup.sum_then = super::breakdown::of(conn, lookup)?.map(|made| i64::from(made.sum));
    }
    let id = chat::add_answer(conn, kept_in, &answer, now).map_err(|_| CommandError::internal())?;
    let kept = chat::messages(conn, kept_in)
        .map_err(|_| CommandError::internal())?
        .into_iter()
        .find(|message| message.id == id)
        .ok_or_else(CommandError::internal)?;
    Ok(ChatAnswer {
        chat: id32(kept_in)?,
        answer: message_row(conn, &kept)?,
    })
}

#[cfg(test)]
mod replies;
#[cfg(test)]
mod tests;
