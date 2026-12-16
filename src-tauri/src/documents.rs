//! Unchanged originals under their hash (knowledge/decision-data-model.md).

pub mod deleting;
pub mod detail;
pub mod facts;
mod listing;
pub mod sender;
mod state;
mod trash;
pub mod twins;

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::pdf::{self, PdfCheck, Pdfium};

pub use listing::{ListedDocument, list};
pub use state::{DocumentState, TextState};
pub use trash::{
    Gone, TRASH_FOLDER, delete, delete_rows, empty_trash, trash_contents, trash_folder, was_deleted,
};

pub const ARCHIVE_FOLDER: &str = "Archiv";
/// The endings of the files the archive reads.
pub const EXTENSIONS: &[&str] = &["pdf", "png", "jpg", "jpeg", "webp", "csv"];
/// The first line of the text of a mail, so the file says what it is.
pub const MAIL_MARK: &str = "FINANZARCHIV-MAIL 1";
/// A PDF may begin with other bytes, its mark stands within this many.
const PDF_MARK_WITHIN_BYTES: usize = 1024;
const PDF_MARK: &[u8] = b"%PDF-";
const FOLDER_HASH_LETTERS: usize = 2;

/// Stored as its code, and sent to the window as that code: `serde` writes each case in lower case, which is the
/// code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FileType {
    Pdf,
    Png,
    Jpeg,
    Webp,
    /// A CSV export of a bank, taken only when it reads as a statement of a known layout.
    Csv,
    /// A mail that is the document itself, as its prepared text, starting with [`MAIL_MARK`].
    Mail,
}

impl FileType {
    const ALL: [Self; 6] = [
        Self::Pdf,
        Self::Png,
        Self::Jpeg,
        Self::Webp,
        Self::Csv,
        Self::Mail,
    ];

    /// Read from the first bytes, never from the name, so a renamed file is what it is.
    pub fn detect(bytes: &[u8]) -> Option<Self> {
        let head = &bytes[..bytes.len().min(PDF_MARK_WITHIN_BYTES)];
        if is_mail(bytes) {
            Some(Self::Mail)
        } else if head
            .windows(PDF_MARK.len())
            .any(|window| window == PDF_MARK)
        {
            Some(Self::Pdf)
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if is_webp(bytes) {
            Some(Self::Webp)
        } else if crate::statements::layout_b::looks_like(&crate::statements::layout_b::decode(
            bytes,
        )) {
            Some(Self::Csv)
        } else {
            None
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Csv => "csv",
            Self::Mail => "mail",
        }
    }

    /// None for a type this version does not know.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.code() == code)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Mail => "txt",
            other => other.code(),
        }
    }
}

impl rusqlite::types::FromSql for FileType {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        Self::from_code(value.as_str()?).ok_or(rusqlite::types::FromSqlError::InvalidType)
    }
}

fn is_mail(bytes: &[u8]) -> bool {
    bytes.starts_with(MAIL_MARK.as_bytes())
        && bytes
            .get(MAIL_MARK.len())
            .is_some_and(|byte| *byte == b'\n')
}

/// A WebP is a RIFF file: "RIFF", four bytes of its length, then "WEBP".
fn is_webp(bytes: &[u8]) -> bool {
    bytes.get(..4) == Some(b"RIFF".as_slice()) && bytes.get(8..12) == Some(b"WEBP".as_slice())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Drop,
    Dialog,
    /// A watched folder.
    Folder,
    /// A mailbox.
    Mail,
}

impl Source {
    pub fn code(self) -> &'static str {
        match self {
            Self::Drop => "drop",
            Self::Dialog => "dialog",
            Self::Folder => "folder",
            Self::Mail => "mail",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "drop" => Some(Self::Drop),
            "dialog" => Some(Self::Dialog),
            "folder" => Some(Self::Folder),
            "mail" => Some(Self::Mail),
            _ => None,
        }
    }
}

/// The German sentence is shown beside the file name. It never carries the cause of the system or of the database,
/// which could quote a path or a document, so every cause of one kind ends in the same refusal.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("Die Datei ist leer.")]
    Empty,
    #[error(
        "Dateien dieser Art nimmt das Archiv nicht an. Möglich sind PDF, PNG, JPEG, WebP und Kontoauszüge als CSV."
    )]
    UnknownType,
    #[error("Die PDF ist beschädigt und lässt sich nicht öffnen.")]
    Damaged,
    #[error(
        "Die PDF ist mit einem Passwort geschützt. Speichere sie ohne Passwort und importiere sie dann."
    )]
    PasswordProtected,
    #[error("PDFs können gerade nicht geprüft werden. Bitte starte Finanzarchiv neu.")]
    PdfEngineMissing,
    #[error("Die Datei ließ sich nicht lesen.")]
    Unreadable,
    #[error("Die Datei ließ sich nicht im Archiv ablegen.")]
    NotStored,
    /// A watched folder or a mailbox does not bring back what the owner deleted.
    #[error("Diese Datei hast du aus dem Archiv gelöscht, sie wird nicht wieder aufgenommen.")]
    DeletedBefore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Added {
        id: i64,
    },
    /// The same bytes are in the archive already. Nothing new is stored.
    Known {
        id: i64,
    },
    Refused(Refusal),
}

/// What is known about a file before the archive is touched: its type, its pages and its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub file_type: FileType,
    pub pages: Option<u32>,
    pub sha256: String,
}

/// A file on its way into the archive: its bytes and what the row of its document says of where it came from.
#[derive(Debug, Clone, Copy)]
pub struct Incoming<'a> {
    pub bytes: &'a [u8],
    pub original_name: &'a str,
    pub source: Source,
    pub now: Timestamp,
}

pub fn archive_root(database: &Path) -> PathBuf {
    database.parent().map_or_else(
        || PathBuf::from(ARCHIVE_FOLDER),
        |dir| dir.join(ARCHIVE_FOLDER),
    )
}

/// Where the bytes of a hash lie: `<root>/<first two hex>/<hash>.<ext>`.
pub fn stored_path(root: &Path, sha256: &str, file_type: FileType) -> PathBuf {
    root.join(&sha256[..FOLDER_HASH_LETTERS])
        .join(format!("{sha256}.{}", file_type.extension()))
}

/// Checks and hashes the bytes. Needs no database, so workers do it side by side.
pub fn prepare(pdfium: Option<&Pdfium>, bytes: &[u8]) -> Result<Prepared, Refusal> {
    if bytes.is_empty() {
        return Err(Refusal::Empty);
    }
    let file_type = FileType::detect(bytes).ok_or(Refusal::UnknownType)?;
    let pages = match file_type {
        FileType::Pdf => match pdf::check(pdfium.ok_or(Refusal::PdfEngineMissing)?, bytes) {
            PdfCheck::Readable { pages } => Some(pages),
            PdfCheck::Damaged => return Err(Refusal::Damaged),
            PdfCheck::PasswordProtected => return Err(Refusal::PasswordProtected),
        },
        _ => None,
    };
    Ok(Prepared {
        file_type,
        pages,
        sha256: hex(&Sha256::digest(bytes)),
    })
}

/// Writes the file under its hash and adds its row. Run it inside the transaction that also
/// moves the job on, so a crash leaves either both or neither. A file written by a crashed
/// attempt is found under its hash and kept.
pub fn store(
    conn: &Connection,
    root: &Path,
    prepared: &Prepared,
    incoming: &Incoming<'_>,
) -> Result<Outcome, Refusal> {
    if let Some(id) = find_by_hash(conn, &prepared.sha256).map_err(|_| Refusal::NotStored)? {
        return Ok(Outcome::Known { id });
    }
    if matches!(incoming.source, Source::Folder | Source::Mail)
        && was_deleted(conn, &prepared.sha256).map_err(|_| Refusal::NotStored)?
    {
        return Err(Refusal::DeletedBefore);
    }
    write_once(
        &stored_path(root, &prepared.sha256, prepared.file_type),
        incoming.bytes,
    )
    .map_err(|_| Refusal::NotStored)?;
    conn.execute(
        "INSERT INTO documents (sha256, file_type, original_name, size_bytes, pages, source, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (
            &prepared.sha256,
            prepared.file_type.code(),
            incoming.original_name,
            i64::try_from(incoming.bytes.len()).map_err(|_| Refusal::NotStored)?,
            prepared.pages,
            incoming.source.code(),
            incoming.now.to_string(),
        ),
    )
    .map_err(|_| Refusal::NotStored)?;
    Ok(Outcome::Added {
        id: conn.last_insert_rowid(),
    })
}

fn find_by_hash(conn: &Connection, sha256: &str) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT id FROM documents WHERE sha256 = ?1",
        [sha256],
        |row| row.get(0),
    )
    .optional()
}

/// Writes beside the target first and renames, so a file under a hash is always whole.
/// A file that is there already holds the same bytes, its name is their hash.
fn write_once(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if target.exists() {
        return Ok(());
    }
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = target.with_extension("part");
    fs::write(&partial, bytes)?;
    fs::rename(&partial, target)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A seam for the tests: one file into the archive without the queue. The bytes that were hashed are the bytes that
/// are written.
#[cfg(test)]
pub fn import_bytes(
    conn: &Connection,
    root: &Path,
    pdfium: Option<&Pdfium>,
    bytes: &[u8],
    original_name: &str,
    source: Source,
    now: Timestamp,
) -> Outcome {
    let incoming = Incoming {
        bytes,
        original_name,
        source,
        now,
    };
    prepare(pdfium, bytes)
        .and_then(|prepared| store(conn, root, &prepared, &incoming))
        .unwrap_or_else(Outcome::Refused)
}

/// One file of `import_paths` with what became of it.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResult {
    pub name: String,
    pub outcome: Outcome,
}

/// A seam for the tests: files and folders from the disk into the archive without the queue, one result per file.
#[cfg(test)]
pub fn import_paths(
    conn: &Connection,
    root: &Path,
    pdfium: Option<&Pdfium>,
    paths: &[PathBuf],
    source: Source,
    now: Timestamp,
) -> Vec<FileResult> {
    expand(paths)
        .into_iter()
        .filter(|path| !is_hidden(path))
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let outcome = match fs::read(&path) {
                Ok(bytes) => import_bytes(conn, root, pdfium, &bytes, &name, source, now),
                Err(_) => Outcome::Refused(Refusal::Unreadable),
            };
            FileResult { name, outcome }
        })
        .collect()
}

/// Every file below the given paths, folders walked through, in a stable order.
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        collect_files(path, &mut files);
    }
    files
}

fn collect_files(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_file() {
        files.push(path.to_path_buf());
    }
    if !path.is_dir() {
        return;
    }
    // A folder or an entry that cannot be read holds no file the owner could hand in.
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    // A linked folder inside is not walked, a link to a folder above would never end.
    let mut children: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            !(entry.file_type().is_ok_and(|kind| kind.is_symlink()) && entry.path().is_dir())
        })
        .map(|entry| entry.path())
        .collect();
    children.sort();
    for child in children {
        collect_files(&child, files);
    }
}

/// Files the system keeps beside the owner's, such as `.DS_Store` or `Thumbs.db`.
pub fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.starts_with('.')
                || name.eq_ignore_ascii_case("thumbs.db")
                || name.eq_ignore_ascii_case("desktop.ini")
        })
}

/// Runs `run` in a savepoint: all of it, or nothing of it. Unlike a transaction it nests, so a
/// deletion of several documents is one change made of the deletions of each.
pub(crate) fn in_savepoint<T>(
    conn: &Connection,
    run: impl FnOnce() -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    // The first error is the one to tell: a roll back that fails after it changes nothing of the answer.
    const UNDO: &str = "ROLLBACK TO whole; RELEASE whole";
    conn.execute_batch("SAVEPOINT whole")?;
    match run() {
        Ok(value) => {
            // A release that fails would leave the connection in a transaction for good.
            if let Err(error) = conn.execute_batch("RELEASE whole") {
                let _ = conn.execute_batch(UNDO);
                return Err(error);
            }
            Ok(value)
        }
        Err(error) => {
            let _ = conn.execute_batch(UNDO);
            Err(error)
        }
    }
}

/// Where the original of a document lies and what it is, `None` for a document that is not there. A type this
/// version does not know, as a newer one may have stored, is an error.
pub fn stored_of(
    conn: &Connection,
    root: &Path,
    id: i64,
) -> rusqlite::Result<Option<(PathBuf, FileType)>> {
    let row: Option<(String, FileType)> = conn
        .query_row(
            "SELECT sha256, file_type FROM documents WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(row.map(|(sha256, file_type)| (stored_path(root, &sha256, file_type), file_type)))
}

/// Replaces the pages and lines of a document, sets its text state and mends its lines for the search.
pub fn save_pages(
    conn: &Connection,
    id: i64,
    pages: &[crate::pages::PageText],
    state: &str,
) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM page_lines WHERE document_id = ?1", [id])?;
    conn.execute("DELETE FROM pages WHERE document_id = ?1", [id])?;
    let mut page_insert = conn.prepare(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, ?2, ?3, ?4)",
    )?;
    let mut line_insert = conn.prepare(
        "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for page in pages {
        page_insert.execute(rusqlite::params![
            id,
            page.number,
            f64::from(page.width),
            f64::from(page.height)
        ])?;
        for (index, line) in page.lines.iter().enumerate() {
            line_insert.execute(rusqlite::params![
                id,
                page.number,
                // No page has more lines than an `i64` counts.
                i64::try_from(index + 1).unwrap_or(i64::MAX),
                line.text,
                f64::from(line.left),
                f64::from(line.bottom),
                f64::from(line.right),
                f64::from(line.top)
            ])?;
        }
    }
    conn.execute(
        "UPDATE documents SET text_state = ?2 WHERE id = ?1",
        rusqlite::params![id, state],
    )?;
    crate::search::mend_lines(conn, id)
}

/// The lines of every page of a document, top to bottom, page after page, a text layer split inside its words mended.
pub fn lines_of(conn: &Connection, id: i64) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT text FROM page_lines WHERE document_id = ?1 ORDER BY page, line")?;
    let lines = statement.query_map([id], |row| row.get(0))?;
    Ok(crate::readers::mend::mended(
        lines.collect::<rusqlite::Result<_>>()?,
    ))
}

pub fn kind_of(conn: &Connection, id: i64) -> rusqlite::Result<crate::kinds::Kind> {
    let code: String = conn.query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
        row.get(0)
    })?;
    Ok(crate::kinds::Kind::from_code(&code))
}

/// Sets the kind of a document and the signals it rests on. The kind the owner chose stays: no reader, model or hint
/// of a mail changes it.
pub fn set_kind(
    conn: &Connection,
    id: i64,
    kind: crate::kinds::Kind,
    signals: &[&str],
) -> rusqlite::Result<()> {
    let by_owner = signals.contains(&"owner");
    // A list of texts always has a form in JSON.
    let signals = serde_json::to_string(signals).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "UPDATE documents SET kind = ?2, kind_signals = ?3 WHERE id = ?1
         AND (?4 OR kind_signals IS NULL OR kind_signals NOT LIKE '%\"owner\"%')",
        rusqlite::params![id, kind.code(), signals, by_owner],
    )?;
    Ok(())
}

/// Gives every document a version without kinds read its kind: those with text but no signals.
/// Returns how many it classified.
pub fn classify_missing(conn: &Connection) -> rusqlite::Result<usize> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE text_state IS NOT NULL AND kind_signals IS NULL")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.unchecked_transaction()?;
    for id in &ids {
        let lines = lines_of(&tx, *id)?;
        let found = crate::kinds::classify(lines.iter().map(String::as_str));
        set_kind(&tx, *id, found.kind, &found.signals)?;
    }
    tx.commit()?;
    Ok(ids.len())
}

#[cfg(test)]
mod tests;
