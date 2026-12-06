//! The list of documents as the window shows it, each with why it came in by itself.

use std::collections::HashMap;

use rusqlite::Connection;

use crate::mail::reader::FOLDER_LETTERS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedDocument {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub file_type: String,
    pub pages: Option<i64>,
    pub imported_at: String,
    /// text, scan or image, None until the stage text ran.
    pub text_state: Option<String>,
    pub state: String,
    pub original_name: String,
    pub name_by_owner: bool,
    /// Why the downloads folder or a mailbox took it, None for every other way in.
    pub arrival: Option<String>,
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<ListedDocument>> {
    let mut statement = conn.prepare(
        "SELECT id, coalesce(name, original_name), kind, file_type, pages, imported_at, text_state,
                CASE WHEN state = 'waiting' AND EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = documents.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1') THEN 'held' ELSE state END,
                original_name, name_by_owner,
                (SELECT s.verdict FROM intake_jobs j JOIN seen_files s ON s.path = j.path
                  JOIN watched_folders w ON w.id = s.folder_id AND w.is_downloads = 1
                  WHERE j.document_id = documents.id AND j.source = 'folder' ORDER BY j.id DESC LIMIT 1)
         FROM documents ORDER BY imported_at DESC, id DESC",
    )?;
    let from_mail = mail_arrivals(conn)?;
    let listed: Vec<ListedDocument> = statement
        .query_map([], |row| {
            Ok(ListedDocument {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                file_type: row.get(3)?,
                pages: row.get(4)?,
                imported_at: row.get(5)?,
                text_state: row.get(6)?,
                state: row.get(7)?,
                original_name: row.get(8)?,
                name_by_owner: row.get(9)?,
                arrival: row.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(listed
        .into_iter()
        .map(|mut row| {
            if row.arrival.is_none() {
                row.arrival = from_mail
                    .get(&row.id)
                    .map(|verdict| format!("Aus einem Postfach. {verdict}"));
            }
            row
        })
        .collect())
}

/// Why a mailbox took each document that came from a mail, by document: the verdict of the mail whose hash begins the
/// name of the folder of the job's file. Matched in memory, since a join of every job with every mail is slow on an
/// archive of a year (`knowledge/decision-archive-file.md`, "The reading connection").
fn mail_arrivals(conn: &Connection) -> rusqlite::Result<HashMap<i64, String>> {
    let verdicts: HashMap<String, String> = conn
        .prepare(&format!(
            "SELECT substr(message_hash, 1, {FOLDER_LETTERS}), verdict FROM mail_messages ORDER BY rowid"
        ))?
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .rev()
        .collect();
    let jobs: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, path FROM intake_jobs WHERE source = 'mail' AND document_id IS NOT NULL ORDER BY id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = HashMap::new();
    for (document, path) in jobs {
        if found.contains_key(&document) {
            continue;
        }
        let letters: Vec<char> = path.chars().collect();
        let verdict = letters
            .windows(FOLDER_LETTERS)
            .find_map(|window| verdicts.get(&window.iter().collect::<String>()));
        if let Some(verdict) = verdict {
            found.insert(document, verdict.clone());
        }
    }
    Ok(found)
}
