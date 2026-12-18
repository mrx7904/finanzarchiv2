//! The chats the archive keeps: their questions, their answers and what proves each answer.

use jiff::Timestamp;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};

use super::{
    Answer, Asked, Choice, ChoiceSides, Choosing, Chosen, DepthChosen, Found, Proof, Reading,
    Source, StepRun, Way, contains_all, words,
};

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
    pub choices: Vec<Choice>,
    /// Whether one of its choices may be taken or several, none for any other message.
    pub choosing: Option<Choosing>,
    /// What the owner sent to a question back, none while it is open. A question back an owner message followed before
    /// its choice was kept is sent with nothing picked and no text.
    pub chosen: Option<Chosen>,
    /// The question back an owner's reply answers, none for any other message.
    pub reply_to: Option<i64>,
    /// The usual reading an answer took, with the others it offers.
    pub reading: Option<Reading>,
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

/// Keeps the owner's reply to the question back `reply_to` in its chat, as a question of its own that `history` tells
/// as any other. Its text is what the answer after it reads. A question back that is gone, a message that asks nothing
/// back and a question back an owner message followed already, its reply too, are `QueryReturnedNoRows`.
pub fn add_reply(
    conn: &Connection,
    reply_to: i64,
    reply: &str,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    let added = conn.execute(
        &format!(
            "INSERT INTO chat_messages (chat_id, role, text, sources, asked_at, reply_to)
         SELECT chat_id, ?2, ?3, ?4, ?5, id FROM chat_messages card WHERE card.id = ?1 AND {OPEN}",
        ),
        params![
            reply_to,
            ChatRole::Owner,
            reply,
            sources_json(&[]),
            now.to_string()
        ],
    )?;
    if added == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(conn.last_insert_rowid())
}

/// Keeps what the owner sent to the question back `message`, once: false where the message asks nothing back, was
/// answered already or an owner message followed it, and nothing is kept then. Whether `chosen` fits its choices is
/// for the caller to check.
pub fn choose(conn: &Connection, message: i64, chosen: &Chosen) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        &format!("UPDATE chat_messages AS card SET chosen = ?2 WHERE card.id = ?1 AND {OPEN} AND card.chosen IS NULL"),
        params![message, json_of(chosen)],
    )?;
    Ok(changed == 1)
}

/// A question back `card` is open while no owner message follows it in its chat: the next question or a reply closes
/// it.
const OPEN: &str = "card.role = 'archive' AND card.choosing IS NOT NULL AND NOT EXISTS (SELECT 1 FROM chat_messages later
     WHERE later.chat_id = card.chat_id AND later.id > card.id AND later.role = 'owner')";

/// Keeps an answer with what proves it, in one row, so none is kept without it.
pub fn add_answer(
    conn: &Connection,
    chat: i64,
    answer: &Answer,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO chat_messages (chat_id, role, text, sources, asked_at, steps, proofs, checked, asked, thinking, looked_up, choices, model, in_place_of, way, choosing, reading)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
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
            serde_json::to_string(&answer.way).unwrap_or_else(|_| "{}".to_owned()),
            answer.choosing.map(Choosing::code),
            answer.reading.as_ref().map(json_of)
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
    // A question back an owner message followed before its choice was kept, by a click that asked a choice as the next
    // question or by a question of its own, is sent with nothing known of what.
    conn.prepare(&format!("SELECT id, role, text, sources, asked_at, steps, proofs, checked, asked, thinking, looked_up, choices, model, in_place_of, way, choosing,
            CASE WHEN chosen IS NULL AND choosing IS NOT NULL AND NOT ({OPEN}) THEN '{{}}' ELSE chosen END, reply_to, reading
         FROM chat_messages card WHERE chat_id = ?1 ORDER BY id"))?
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
                choosing: row
                    .get::<_, Option<String>>(15)?
                    .as_deref()
                    .and_then(Choosing::of_code),
                chosen: read_json(row.get(16)?),
                reply_to: row.get(17)?,
                reading: read_json(row.get(18)?),
            })
        })?
        .collect()
}

/// The turns of a chat as `answer` takes them: each question with the answer after it, its choices as a list, and
/// what its lookups returned. The owner's reply to a question back is a question like any other.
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

/// The text of an answer as a turn tells it again, the choices of a question back as a list after it, each with what
/// it holds where that is known: "- Beispiel Laden (Lebensmittel): 240,00 € in 3 Buchungen".
pub(super) fn with_choices(text: &str, choices: &[Choice]) -> String {
    if choices.is_empty() {
        return text.to_owned();
    }
    let list = super::parts::Part::List(choices.iter().map(choice_in_words).collect());
    format!("{}\n\n{}", text, super::parts::written(&[list]))
}

/// A choice as a turn and a lookup name it: its label, what tells it apart, and what it holds where that is known,
/// its count first where it holds both sides, so the count is not read as that of the last side.
pub(super) fn choice_in_words(choice: &Choice) -> String {
    let mut said = choice.label.clone();
    if !choice.detail.is_empty() {
        said.push_str(&format!(" ({})", choice.detail));
    }
    let amount = choice.amount();
    let count = choice.count.map(|count| match count {
        0 => "keine Buchung".to_owned(),
        1 => "1 Buchung".to_owned(),
        _ => format!("{count} Buchungen"),
    });
    let both_sides = choice.sides.is_some_and(ChoiceSides::both);
    match (amount, count) {
        (Some(amount), Some(count)) if both_sides => format!("{said}: {count}, {amount}"),
        (Some(amount), Some(count)) => format!("{said}: {amount} in {count}"),
        (Some(only), None) | (None, Some(only)) => format!("{said}: {only}"),
        (None, None) => said,
    }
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

/// A value kept as JSON in a column that may be NULL; one that cannot be written is read back as none.
fn json_of<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned())
}

/// A value of a column that may be NULL. One that cannot be read is shown as none, as an answer kept without it.
fn read_json<T: serde::de::DeserializeOwned>(text: Option<String>) -> Option<T> {
    text.and_then(|text| serde_json::from_str(&text).ok())
}
