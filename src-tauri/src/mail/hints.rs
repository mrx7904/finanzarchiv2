//! What a mail tells of the documents that came from it, and the repairs of a start that rest on it.

use std::path::Path;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use super::reader::FOLDER_LETTERS;
use super::round::TAKEN_AS_TEXT;
use crate::kinds::Kind;

/// The signal a kind from the mail's verdict is stored with.
pub const HINT_SIGNAL: &str = "mail:model";

/// The kind the model gave the mail a file of the intake came from, as a hint for when code
/// cannot tell: always for the text of a mail, for an attachment only when it was the mail's only
/// file, so terms or a revocation sent beside an invoice do not become one.
pub fn hint_for(conn: &Connection, staged: &Path) -> rusqlite::Result<Option<Kind>> {
    let Some(prefix) = staged
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .filter(|name| name.len() == FOLDER_LETTERS)
    else {
        return Ok(None);
    };
    let found: Option<(Option<String>, i64, String)> = conn
        .query_row(
            &format!(
                "SELECT kind, taken, verdict FROM mail_messages WHERE substr(message_hash, 1, {FOLDER_LETTERS}) = ?1"
            ),
            [prefix],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    Ok(found.and_then(|(kind, taken, verdict)| {
        let text = verdict.starts_with(TAKEN_AS_TEXT);
        (text || taken == 1)
            .then(|| kind.map(|kind| Kind::from_code(&kind)))
            .flatten()
            .filter(|kind| crate::downloads::is_of_money(*kind))
    }))
}

/// Documents from mail whose kind code could not tell, read again with the kind of their mail.
/// Runs at start, so documents taken by a version without the hint get it too. Returns how many.
pub fn apply_hints(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let candidates: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT d.id, j.path, d.original_name FROM documents d
             JOIN intake_jobs j ON j.document_id = d.id AND j.source = 'mail'
             WHERE d.source = 'mail' AND d.kind IN ('other', 'unknown') AND d.state <> 'filed'
             AND (d.kind_signals IS NULL OR d.kind_signals NOT LIKE '%\"owner\"%')
             AND NOT EXISTS (SELECT 1 FROM intake_jobs a WHERE a.document_id = d.id AND a.stage NOT IN ('filed', 'waiting', 'failed'))
             GROUP BY d.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut changed = 0;
    for (id, path, name) in candidates {
        let Some(kind) = hint_for(conn, Path::new(&path))? else {
            continue;
        };
        let tx = conn.unchecked_transaction()?;
        crate::documents::set_kind(&tx, id, kind, &[HINT_SIGNAL])?;
        tx.execute(
            "INSERT INTO intake_jobs (source, path, name, stage, document_id, known, created_at, updated_at) VALUES ('mail', ?1, ?2, 'classified', ?3, 1, ?4, ?4)",
            params![path, name, id, now.to_string()],
        )?;
        tx.commit()?;
        changed += 1;
    }
    Ok(changed)
}

/// The mails an older version took as a PDF of their text are taken again as their text
/// (knowledge/decision-mail.md): their documents go to the Papierkorb beside the archive, their staged
/// files and jobs go, and the mail is forgotten. The mailboxes then read from the start of their
/// reach again, where every other mail is known by its hash. Returns how many mails.
pub fn replace_mail_pdfs(conn: &Connection, root: &Path) -> rusqlite::Result<usize> {
    let mails: Vec<String> = conn
        .prepare(
            "SELECT message_hash FROM mail_messages WHERE verdict LIKE 'Übernommen als PDF der Mail%'",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for hash in &mails {
        let jobs = jobs_of_mail(conn, hash)?;
        let gone = crate::documents::in_savepoint(conn, || forget_mail(conn, root, hash, &jobs))?;
        for document in gone {
            // An original that cannot be moved stays where it was, its rows are gone all the same.
            let _ = document.to_trash(root);
        }
        for job in &jobs {
            let path = Path::new(&job.path);
            // A staged file that stays is removed by the next round, which finds no job for it.
            let _ = std::fs::remove_file(path);
            if let Some(dir) = path.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }
    Ok(mails.len())
}

/// A job of the intake for a file of a mail.
struct MailJob {
    id: i64,
    path: String,
    document: Option<i64>,
}

fn jobs_of_mail(conn: &Connection, hash: &str) -> rusqlite::Result<Vec<MailJob>> {
    conn.prepare("SELECT id, path, document_id FROM intake_jobs WHERE source = 'mail' AND instr(path, ?1) > 0")?
        .query_map([&hash[..FOLDER_LETTERS]], |row| {
            Ok(MailJob {
                id: row.get(0)?,
                path: row.get(1)?,
                document: row.get(2)?,
            })
        })?
        .collect()
}

/// The rows of one mail go together with the mailboxes set to read from the start, so a mail is never forgotten
/// without being read again. Returns the documents whose files are to follow once the change holds.
fn forget_mail(
    conn: &Connection,
    root: &Path,
    hash: &str,
    jobs: &[MailJob],
) -> rusqlite::Result<Vec<crate::documents::Gone>> {
    let mut gone = Vec::new();
    for job in jobs {
        if let Some(document) = job.document {
            gone.push(crate::documents::delete_rows(conn, root, document)?);
        }
        conn.execute("DELETE FROM intake_jobs WHERE id = ?1", [job.id])?;
    }
    conn.execute("DELETE FROM mail_messages WHERE message_hash = ?1", [hash])?;
    conn.execute("UPDATE mailboxes SET last_uid = 0", [])?;
    Ok(gone)
}
