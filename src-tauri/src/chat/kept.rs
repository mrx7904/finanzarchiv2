//! The chats the archive keeps: their questions, their answers and what proves each answer.

use jiff::Timestamp;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};

use super::{Answer, Asked, DepthChosen, Found, Proof, Source, StepRun, Way, contains_all, words};

/// Who wrote a message of a chat, spelled as `chat_messages.role` stores it and as the window gets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    /// The owner's question.
    Owner,
    /// The answer of the chat.
    Archive,
}

impl ChatRole {
    fn code(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Archive => "archive",
        }
    }
}

impl ToSql for ChatRole {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.code()))
    }
}

impl FromSql for ChatRole {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "owner" => Ok(Self::Owner),
            "archive" => Ok(Self::Archive),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

const MAX_LETTERS_OF_A_FIRST_TITLE: usize = 60;
const MAX_LETTERS_OF_A_TITLE: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub created_at: String,
    pub pinned: bool,
    /// The year the lookups of the chat are held to, none for the whole archive.
    pub range: Option<i32>,
    /// How much its answers say, "Passend" for a chat kept before it was chosen.
    pub depth: DepthChosen,
    /// When its last question was asked, which groups it by time.
    pub last_asked: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    pub role: ChatRole,
    pub text: String,
    pub sources: Vec<Source>,
    pub asked_at: String,
    /// What proves an answer, empty for a question and for an answer kept without it.
    pub steps: Vec<StepRun>,
    pub proofs: Vec<Proof>,
    pub checked: u32,
    pub asked: Vec<Asked>,
    /// What the model thought on its way to an answer.
    pub thinking: String,
    /// What the lookups of an answer returned, for the turns after it.
    pub found: Vec<Found>,
    /// The choices of an answer that asks back.
    pub choices: Vec<String>,
    /// The model that wrote an answer, empty for a question and for an answer kept before the model was kept with it.
    pub model: String,
    /// The chat's own model the reader's answered in place of.
    pub in_place_of: Option<String>,
    pub way: Way,
}

/// A new chat, titled by its first question.
pub fn new_chat(conn: &Connection, question: &str, now: Timestamp) -> rusqlite::Result<i64> {
    let title: String = question
        .chars()
        .take(MAX_LETTERS_OF_A_FIRST_TITLE)
        .collect();
    conn.execute(
        "INSERT INTO chats (title, created_at) VALUES (?1, ?2)",
        params![title, now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Keeps the owner's question.
pub fn add_question(
    conn: &Connection,
    chat: i64,
    question: &str,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO chat_messages (chat_id, role, text, sources, asked_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![chat, ChatRole::Owner, question, sources_json(&[]), now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Keeps an answer with what proves it, in one row, so none is kept without it.
pub fn add_answer(
    conn: &Connection,
    chat: i64,
    answer: &Answer,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO chat_messages (chat_id, role, text, sources, asked_at, steps, proofs, checked, asked, thinking, looked_up, choices, model, in_place_of, way)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            chat,
            ChatRole::Archive,
            answer.text,
            sources_json(&answer.sources),
            now.to_string(),
            json_list(&answer.steps),
            json_list(&answer.proofs),
            answer.checked,
            json_list(&answer.asked),
            answer.thinking,
            json_list(&answer.found),
            json_list(&answer.choices),
            answer.model,
            answer.in_place_of.as_deref().unwrap_or_default(),
            serde_json::to_string(&answer.way).unwrap_or_else(|_| "{}".to_owned())
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The range of a chat: a year, or none for the whole archive.
pub fn set_range(conn: &Connection, chat: i64, range: Option<i32>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE chats SET range_year = ?2 WHERE id = ?1",
        params![chat, range],
    )
    .map(|_| ())
}

/// The depth chosen for the answers of a chat.
pub fn set_depth(conn: &Connection, chat: i64, depth: DepthChosen) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE chats SET depth = ?2 WHERE id = ?1",
        params![chat, depth],
    )
    .map(|_| ())
}

pub fn set_pinned(conn: &Connection, chat: i64, pinned: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE chats SET pinned = ?2 WHERE id = ?1",
        params![chat, pinned],
    )
    .map(|_| ())
}

/// Renames a chat; an empty title keeps the one it had.
pub fn rename(conn: &Connection, chat: i64, title: &str) -> rusqlite::Result<()> {
    let title: String = title.trim().chars().take(MAX_LETTERS_OF_A_TITLE).collect();
    if title.is_empty() {
        return Ok(());
    }
    conn.execute(
        "UPDATE chats SET title = ?2 WHERE id = ?1",
        params![chat, title],
    )
    .map(|_| ())
}

/// The chats whose title, questions or answers hold every word of `text`, the last asked first.
pub fn search(conn: &Connection, text: &str) -> rusqlite::Result<Vec<i64>> {
    let wanted = words(Some(text));
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for chat in chats(conn)? {
        let said = messages(conn, chat.id)?
            .into_iter()
            .map(|message| message.text)
            .collect::<Vec<_>>()
            .join(" ");
        if contains_all(&format!("{} {said}", chat.title), &wanted) {
            found.push(chat.id);
        }
    }
    Ok(found)
}

/// The chats, the last asked first.
pub fn chats(conn: &Connection) -> rusqlite::Result<Vec<Chat>> {
    conn.prepare(
        "SELECT c.id, c.title, c.created_at, c.pinned, c.range_year, c.depth,
            coalesce((SELECT max(m.asked_at) FROM chat_messages m WHERE m.chat_id = c.id AND m.role = 'owner'), c.created_at) AS last
         FROM chats c ORDER BY last DESC, c.id DESC",
    )?
    .query_map([], |row| {
        Ok(Chat {
            id: row.get(0)?,
            title: row.get(1)?,
            created_at: row.get(2)?,
            pinned: row.get(3)?,
            range: row.get(4)?,
            depth: row.get(5)?,
            last_asked: row.get(6)?,
        })
    })?
    .collect()
}

pub fn messages(conn: &Connection, chat: i64) -> rusqlite::Result<Vec<Message>> {
    conn.prepare("SELECT id, role, text, sources, asked_at, steps, proofs, checked, asked, thinking, looked_up, choices, model, in_place_of, way FROM chat_messages WHERE chat_id = ?1 ORDER BY id")?
        .query_map([chat], |row| {
            Ok(Message {
                id: row.get(0)?,
                role: row.get(1)?,
                text: row.get(2)?,
                sources: sources_of(&row.get::<_, String>(3)?),
                asked_at: row.get(4)?,
                // A list that cannot be read is shown as an answer kept without it.
                steps: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                proofs: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                checked: row.get(7)?,
                asked: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
                thinking: row.get(9)?,
                found: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or_default(),
                choices: serde_json::from_str(&row.get::<_, String>(11)?).unwrap_or_default(),
                model: row.get(12)?,
                in_place_of: Some(row.get::<_, String>(13)?).filter(|name| !name.is_empty()),
                way: serde_json::from_str(&row.get::<_, String>(14)?).unwrap_or_default(),
            })
        })?
        .collect()
}

/// The turns of a chat as `answer` takes them: each question with the answer after it, its choices as a list, and
/// what its lookups returned.
pub fn history(conn: &Connection, chat: i64) -> rusqlite::Result<Vec<super::Turn>> {
    let kept = messages(conn, chat)?;
    Ok(kept
        .windows(2)
        .filter(|pair| pair[0].role == ChatRole::Owner && pair[1].role == ChatRole::Archive)
        .map(|pair| super::Turn {
            question: pair[0].text.clone(),
            answer: with_choices(&pair[1].text, &pair[1].choices),
            found: pair[1].found.clone(),
            depth: pair[1].way.depth,
        })
        .collect())
}

/// The text of an answer as a turn tells it again, the choices of a question back as a list after it.
pub(super) fn with_choices(text: &str, choices: &[String]) -> String {
    if choices.is_empty() {
        return text.to_owned();
    }
    let list = super::parts::Part::List(choices.to_vec());
    format!("{}\n\n{}", text, super::parts::written(&[list]))
}

/// What a kept answer asked over bookings, for its "Aufstellung". Empty for a message that is gone, and for a list
/// that cannot be read.
pub fn asked_of(conn: &Connection, message: i64) -> rusqlite::Result<Vec<Asked>> {
    let text: Option<String> = conn
        .query_row(
            "SELECT asked FROM chat_messages WHERE id = ?1",
            [message],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// Deletes a chat with its messages, or nothing of it.
pub fn delete(conn: &Connection, chat: i64) -> rusqlite::Result<()> {
    let tx = crate::archive::atomic(conn)?;
    tx.execute("DELETE FROM chat_messages WHERE chat_id = ?1", [chat])?;
    tx.execute("DELETE FROM chats WHERE id = ?1", [chat])?;
    tx.commit()
}

fn sources_json(sources: &[Source]) -> String {
    let list: Vec<Value> = sources
        .iter()
        .map(|source| match source {
            Source::Document(id) => json!({ "document": id }),
            Source::Booking(id) => json!({ "booking": id }),
        })
        .collect();
    Value::Array(list).to_string()
}

fn sources_of(text: &str) -> Vec<Source> {
    // Sources that cannot be read are no sources.
    serde_json::from_str::<Vec<Value>>(text)
        .unwrap_or_default()
        .iter()
        .filter_map(|value| {
            value["document"]
                .as_i64()
                .map(Source::Document)
                .or_else(|| value["booking"].as_i64().map(Source::Booking))
        })
        .collect()
}

/// A list kept with an answer as JSON; one that cannot be written is kept empty.
fn json_list<T: Serialize>(value: &[T]) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_owned())
}
