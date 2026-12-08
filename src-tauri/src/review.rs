//! "Prüfen": what waits, grouped by its first reason, as questions the owner answers mostly with yes or no. An
//! answer is a value of the owner, and the document goes through the checks again (knowledge/decision-checks.md).

use rusqlite::Connection;

use crate::checks::{
    AGREE, BALANCE, DUPLICATE, KIND, PLAUSIBLE, PRESENT, SOURCE, SUM, UNDONE, field_label,
};

mod answers;
mod questions;

pub use answers::{Answer, AnswerError, Refused, answer, delete_duplicate};
pub(crate) use answers::{OwnersValue, state_of, store_owner, typed};
pub use questions::questions;

/// The reasons in the order a document is grouped by: its first failed check in this list.
const ORDER: [&str; 9] = [
    UNDONE, KIND, BALANCE, PRESENT, SOURCE, AGREE, SUM, DUPLICATE, PLAUSIBLE,
];

/// The field under which the owner sets a document aside: it stays unfiled and leaves "Prüfen".
const HOLD: &str = "hold";

/// The group of the documents for which more than one booking fits.
pub const LINK: &str = "link:choose";
/// The group of the receipts that may belong to an invoice of another gross.
pub const PAIR: &str = "link:pair";
/// The group of the filed documents without a date.
pub const DATE: &str = "link:date";
/// The group of the overdue invoices another person may have paid.
pub const PAID_BY: &str = "link:paid-by";

/// One reading of a field, beside the others when the owner says "Nein".
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub reader: String,
    pub printed: String,
    pub value: String,
    pub page: Option<u32>,
    /// left, bottom, right, top in PDF points.
    pub rect: Option<[f64; 4]>,
    /// The width and height of the reading's own page in PDF points, so its mark is placed on that page.
    pub size: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub document: i64,
    pub name: String,
    pub key: String,
    pub field: Option<String>,
    pub text: String,
    pub readings: Vec<Reading>,
    /// The page to show first.
    pub page: u32,
    pub pages: u32,
    /// A mail kept as its text has no page to show, its text is shown.
    pub mail: bool,
}

/// The key of a group: the check, and the field for the checks of a value (`check:agree gross`).
fn key(check: &str, field: Option<&str>) -> String {
    match field {
        Some(field) => format!("{check} {field}"),
        None => check.to_owned(),
    }
}

fn check_of(key: &str) -> &str {
    key.split_once(' ').map_or(key, |(check, _)| check)
}

fn field_in(key: &str) -> Option<&str> {
    key.split_once(' ').map(|(_, field)| field)
}

/// How the owner answers a question, read from its key: a button per kind, the bookings of a payment picked by their
/// number or none, a receipt and an invoice of another gross, a person who may have paid, a date asked for, a date
/// that cannot be the document's own, a double, a filing undone or a statement that does not add up, else yes, or no
/// and the value that is right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AnswerKind {
    Kind,
    Link,
    Pair,
    PaidBy,
    MissingDate,
    Date,
    Duplicate,
    Undone,
    Check,
}

/// A key this version does not know is answered yes, or no and the value that is right.
pub fn answer_kind(key: &str) -> AnswerKind {
    match key {
        KIND => AnswerKind::Kind,
        LINK => AnswerKind::Link,
        PAIR => AnswerKind::Pair,
        PAID_BY => AnswerKind::PaidBy,
        DATE => AnswerKind::MissingDate,
        DUPLICATE => AnswerKind::Duplicate,
        UNDONE | BALANCE => AnswerKind::Undone,
        _ if key.starts_with(PLAUSIBLE) => AnswerKind::Date,
        _ => AnswerKind::Check,
    }
}

/// Whether a key is the group of the documents whose date cannot be their own.
fn is_implausible(key: &str) -> bool {
    check_of(key) == PLAUSIBLE
}

/// German, for the owner.
pub fn group_label(key: &str) -> String {
    let name = field_in(key).map(field_label).unwrap_or("Wert");
    match check_of(key) {
        UNDONE => "Ablegen rückgängig gemacht".into(),
        KIND => "Art unklar".into(),
        PRESENT => format!("{name} fehlt"),
        SOURCE => format!("{name} nur aus dem Bild"),
        AGREE => format!("{name} ungleich gelesen"),
        SUM => "Summe geht nicht auf".into(),
        BALANCE => "Kontostand geht nicht auf".into(),
        DUPLICATE => "Mögliches Doppel".into(),
        PLAUSIBLE => "Datum unplausibel".into(),
        LINK => "Zahlung zuordnen".into(),
        PAIR => "Beleg und Rechnung".into(),
        DATE => "Datum fehlt".into(),
        PAID_BY => "Von jemand anderem bezahlt?".into(),
        _ => "Sonstiges".into(),
    }
}

/// A group of Prüfen by its key, with how many questions wait in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingGroup {
    pub key: String,
    pub count: u32,
}

/// The groups with how many documents wait in each, in the order of `ORDER`, then the questions about links.
pub fn groups(conn: &Connection) -> rusqlite::Result<Vec<WaitingGroup>> {
    let mut counts: Vec<WaitingGroup> = Vec::new();
    for document in waiting(conn)? {
        let Some(key) = first_reason(conn, document)? else {
            continue;
        };
        match counts.iter_mut().find(|group| group.key == key) {
            Some(group) => group.count += 1,
            None => counts.push(WaitingGroup { key, count: 1 }),
        }
    }
    counts.sort_by_key(|group| {
        ORDER
            .iter()
            .position(|check| check_of(&group.key) == *check)
    });
    let mut add = |key: &str, asked: usize| {
        if asked > 0 {
            counts.push(WaitingGroup {
                key: key.to_owned(),
                // More questions than the type holds are counted as its most.
                count: u32::try_from(asked).unwrap_or(u32::MAX),
            });
        }
    };
    add(LINK, crate::links::asked(conn)?.len());
    add(PAIR, crate::payments::pair_questions(conn)?.len());
    add(DATE, crate::dates::undated(conn)?.len());
    add(
        PAID_BY,
        crate::paid_by::questions(conn, crate::days::local_today())?.len(),
    );
    Ok(counts)
}

/// How many questions wait in all the groups: a document asked for two reasons counts in each.
pub fn questions_waiting(groups: &[WaitingGroup]) -> u32 {
    groups
        .iter()
        .fold(0, |sum, group| sum.saturating_add(group.count))
}

/// The questions in the order "Der Reihe nach prüfen" goes: the groups in their order, inside a group its documents in
/// theirs, each document once, where it is asked first.
pub fn sequence(conn: &Connection) -> rusqlite::Result<Vec<Question>> {
    let mut asked = std::collections::HashSet::new();
    let mut order = Vec::new();
    for group in groups(conn)? {
        for question in questions(conn, &group.key)? {
            if asked.insert(question.document) {
                order.push(question);
            }
        }
    }
    Ok(order)
}

/// The documents that wait for the owner, those set aside excepted.
fn waiting(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT id FROM documents d WHERE state = 'waiting' AND NOT EXISTS (
             SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')
         ORDER BY imported_at, id",
    )?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// The key of the group a waiting document waits in.
fn first_reason(conn: &Connection, document: i64) -> rusqlite::Result<Option<String>> {
    let failed: Vec<(String, Option<String>)> = conn
        .prepare("SELECT check_id, field FROM field_checks WHERE document_id = ?1 AND passed = 0 AND check_id LIKE 'check:%'")?
        .query_map([document], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ORDER.iter().find_map(|check| {
        failed
            .iter()
            .find(|(id, _)| id == check)
            .map(|(id, field)| key(id, field.as_deref()))
    }))
}

#[cfg(test)]
mod tests;
