//! The commands of "Prüfen".

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::{CommandError, change_on, mark_on_page, with_archive, with_change};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::kinds::Kind;
use crate::review::{self, Answer, AnswerError};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewGroup {
    /// The reason, for example `check:agree gross`.
    pub key: String,
    pub label: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewGroups {
    pub groups: Vec<ReviewGroup>,
    /// The questions of all groups together: a document asked for two reasons counts in each.
    pub waiting: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewReading {
    /// Who read it, in German: Code, Modell, Bild, E-Rechnung, du.
    pub reader: String,
    pub printed: String,
    /// The value as the owner reads it, an amount as "1.234,56 €".
    pub shown: String,
    pub page: Option<u32>,
    /// The line on the page as fractions of its width and height from the top left: left, top, width, height.
    pub mark: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewQuestion {
    pub document: u32,
    pub name: String,
    /// The group the question stands in, which the window hands back as it came and never reads.
    pub key: String,
    pub answer: review::AnswerKind,
    pub field: Option<String>,
    pub text: String,
    pub readings: Vec<ReviewReading>,
    /// The page shown first, the page of the first reading.
    pub page: u32,
    pub pages: u32,
    /// A mail kept as its text: its text is shown in place of a page.
    pub mail: bool,
}

#[derive(Debug, Clone, Deserialize, Type, PartialEq, Eq)]
#[serde(tag = "answer", rename_all = "camelCase")]
pub enum ReviewAnswer {
    Yes,
    No,
    Reading { index: u32 },
    Typed { text: String },
    Kind { kind: Kind },
}

#[tauri::command(async)]
#[specta::specta]
pub fn review_groups(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<ReviewGroups, CommandError> {
    super::read(&reading, &archive, |conn| {
        let groups = review::groups(conn).map_err(|_| CommandError::internal())?;
        Ok(ReviewGroups {
            waiting: review::questions_waiting(&groups),
            groups: groups
                .into_iter()
                .map(|group| ReviewGroup {
                    label: review::group_label(&group.key),
                    key: group.key,
                    count: group.count,
                })
                .collect(),
        })
    })
}

/// "Der Reihe nach prüfen": the questions of every group, each document once.
#[tauri::command(async)]
#[specta::specta]
pub fn review_sequence(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<ReviewQuestion>, CommandError> {
    super::read(&reading, &archive, |conn| {
        review::sequence(conn)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(question_row)
            .collect()
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn review_questions(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    key: String,
) -> Result<Vec<ReviewQuestion>, CommandError> {
    super::read(&reading, &archive, |conn| {
        review::questions(conn, &key)
            .map_err(|_| CommandError::internal())?
            .into_iter()
            .map(question_row)
            .collect()
    })
}

/// Takes the owner's answer and returns the document's new state, `filed` or `waiting`.
#[tauri::command(async)]
#[specta::specta]
pub fn answer_question(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    key: String,
    answer: ReviewAnswer,
) -> Result<String, CommandError> {
    let answer = match answer {
        ReviewAnswer::Yes => Answer::Yes,
        ReviewAnswer::No => Answer::No,
        ReviewAnswer::Reading { index } => {
            Answer::Reading(usize::try_from(index).unwrap_or(usize::MAX))
        }
        ReviewAnswer::Typed { text } => Answer::Typed(text),
        ReviewAnswer::Kind { kind } => Answer::Kind(kind),
    };
    with_change(&archive, Actor::Window, Action::AnswerQuestion, |conn| {
        review::answer(
            conn,
            i64::from(document),
            &key,
            &answer,
            jiff::Timestamp::now(),
        )
        .map_err(refused_or_internal)
    })
}

/// "Nein, das ist ein Doppel": deletes the document, its original goes to the `Papierkorb` beside
/// the archive. The documents that waited as its duplicate are checked again.
#[tauri::command(async)]
#[specta::specta]
pub fn delete_duplicate(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    with_archive(&archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        // The file goes to the Papierkorb only once the rows are gone for good.
        let (_, gone) = change_on(
            ready.connection(),
            Actor::Window,
            Action::DeleteDuplicate,
            |conn| {
                review::delete_duplicate(conn, &root, i64::from(document), jiff::Timestamp::now())
                    .map_err(refused_or_internal)
            },
        )?;
        gone.to_trash(&root);
        Ok(())
    })
}

fn question_row(question: review::Question) -> Result<ReviewQuestion, CommandError> {
    // A booking, an invoice or a transfer asked about is shown as its line, its value is its id.
    let names_a_row = matches!(
        question.field.as_deref(),
        Some("booking" | "invoice" | "transfer")
    );
    Ok(ReviewQuestion {
        document: u32::try_from(question.document).map_err(|_| CommandError::internal())?,
        readings: question
            .readings
            .iter()
            .map(|reading| ReviewReading {
                reader: reading.reader.clone(),
                printed: reading.printed.clone(),
                shown: if names_a_row {
                    reading.printed.clone()
                } else {
                    shown(question.field.as_deref(), &reading.value)
                },
                page: reading.page,
                mark: reading
                    .rect
                    .zip(reading.size)
                    .map(|(rect, size)| mark_on_page(rect, size)),
            })
            .collect(),
        name: question.name,
        answer: review::answer_kind(&question.key),
        key: question.key,
        field: question.field,
        text: question.text,
        page: question.page,
        pages: question.pages,
        mail: question.mail,
    })
}

fn shown(field: Option<&str>, value: &str) -> String {
    // A date offered for a document reads as a date is written.
    if matches!(field, Some("invoice_date" | "date"))
        && let Ok(day) = value.parse::<jiff::civil::Date>()
    {
        return crate::days::german(day);
    }
    let amount = !matches!(
        field,
        Some("sender" | "employer" | "invoice_number" | "period" | "iban")
    );
    match value.parse::<i64>() {
        Ok(cents) if amount => crate::money::Cents::new(cents).to_string(),
        _ => value.to_owned(),
    }
}

fn refused_or_internal(error: AnswerError) -> CommandError {
    match error {
        AnswerError::Refused(refused) => CommandError::refused(refused.to_string()),
        AnswerError::Database(_) => CommandError::internal(),
    }
}
