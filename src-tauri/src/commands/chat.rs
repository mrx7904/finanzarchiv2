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
#[cfg(test)]
use crate::chat::Way;
use crate::chat::{self, Answer, Told};
use crate::commands::id32;
use crate::evaluations::{Part, Side};
use crate::intake::Intake;
use crate::ollama::LocalModel;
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
    /// When its last question was asked, which groups it under "Heute", "Letzte 7 Tage" or "Früher".
    pub last_asked: String,
}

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
    /// What the model thought after its last call, before it wrote the answer, empty where it did not think. The
    /// thinking before each call stands with its step. An answer kept before that has all of its thinking here.
    pub thinking: String,
    /// The text in its parts, as the window draws it.
    pub parts: Vec<ChatPart>,
    /// The choices of an answer that asks back, each asked as the next question when clicked.
    pub choices: Vec<String>,
    /// The model that wrote the answer, empty for a question and for an answer kept before the model was kept with it.
    pub model: String,
    /// The chat's own model the reader's answered in place of while the archive read.
    pub in_place_of: Option<String>,
    pub way: ChatWay,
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

/// Asks the archive, in a new chat or one that exists. The answer is checked before it is kept. Refused for an empty
/// question and while the model is not ready.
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
    } = asked;
    let question = question.trim().to_owned();
    if question.is_empty() {
        return Err(CommandError::refused("Die Frage ist leer.".into()));
    }
    let reader = intake.model().ok_or_else(|| {
        CommandError::refused("Das Modell ist nicht bereit. Läuft Ollama?".into())
    })?;
    let (path, history, own) = with_archive(&archive, |ready| {
        let conn = ready.connection();
        let history = match chat {
            Some(chat) => {
                chat::history(conn, i64::from(chat)).map_err(|_| CommandError::internal())?
            }
            None => Vec::new(),
        };
        let own = crate::readers::model::chat_own(conn).map_err(|_| CommandError::internal())?;
        Ok((ready.path().to_path_buf(), history, own))
    })?;
    // A chat model chosen is read at each question, so a new choice counts from the next.
    let own =
        crate::ollama::own_model(own).map_err(|error| CommandError::refused(error.to_string()))?;
    let asking = ToAsk {
        path,
        question,
        history,
        range,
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
/// named.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct ChatQuestion {
    pub chat: Option<u32>,
    pub question: String,
    pub range: Option<i32>,
}

/// What a question is asked with, away from the archive.
struct ToAsk {
    path: std::path::PathBuf,
    question: String,
    history: Vec<chat::Turn>,
    range: Option<i32>,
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
        think: &chat::THINKING,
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
    let tx = conn
        .unchecked_transaction()
        .map_err(|_| CommandError::internal())?;
    let kept = keep_in(&tx, chat, asked, answer)?;
    tx.commit().map_err(|_| CommandError::internal())?;
    Ok(kept)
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
    chat::add_question(conn, kept_in, question, now).map_err(|_| CommandError::internal())?;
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
mod tests {
    use super::*;

    #[test]
    fn a_question_whose_answer_cannot_be_kept_is_not_kept_either() {
        let (_dir, ready) = crate::testing::ready_archive();
        let conn = ready.connection();
        conn.execute_batch(
            "CREATE TEMP TRIGGER no_answer BEFORE INSERT ON chat_messages WHEN NEW.role = 'archive'
             BEGIN SELECT RAISE(ABORT, 'voll'); END;",
        )
        .unwrap();
        let asking = ToAsk {
            path: std::path::PathBuf::new(),
            question: "Was kostet der Strom?".into(),
            history: Vec::new(),
            range: Some(2026),
        };
        let answer = Answer {
            text: "Nichts gefunden.".into(),
            sources: Vec::new(),
            lookups: Vec::new(),
            steps: Vec::new(),
            proofs: Vec::new(),
            checked: 0,
            asked: Vec::new(),
            thinking: String::new(),
            found: Vec::new(),
            choices: Vec::new(),
            model: String::new(),
            in_place_of: None,
            way: Way::default(),
        };
        assert!(keep(conn, None, &asking, answer).is_err());
        let kept: (i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM chats), (SELECT count(*) FROM chat_messages)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(kept, (0, 0));
    }
}
