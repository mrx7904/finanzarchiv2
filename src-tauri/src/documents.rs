//! Unchanged originals under their hash (FA-07, FA-08, knowledge/decision-data-model.md).

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::pdf::{self, PdfCheck, Pdfium};

pub const ARCHIVE_FOLDER: &str = "Archiv";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    Pdf,
    Png,
    Jpeg,
    Webp,
    /// A CSV export of a bank, taken only when it reads as a statement of a known layout (#21).
    Csv,
    /// A mail that is the document itself, as its prepared text (#31), starting with [`MAIL_MARK`].
    Mail,
}

/// The first line of the text of a mail (#31), so the file says what it is.
pub const MAIL_MARK: &str = "FINANZARCHIV-MAIL 1";

impl FileType {
    /// Read from the first bytes, never from the name, so a renamed file is what it is.
    pub fn detect(bytes: &[u8]) -> Option<Self> {
        let head = &bytes[..bytes.len().min(1024)];
        if bytes.starts_with(MAIL_MARK.as_bytes())
            && bytes
                .get(MAIL_MARK.len())
                .is_some_and(|byte| *byte == b'\n')
        {
            Some(Self::Mail)
        } else if head.windows(5).any(|window| window == b"%PDF-") {
            Some(Self::Pdf)
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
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

    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Mail => "txt",
            other => other.code(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Drop,
    Dialog,
    /// A watched folder (#27).
    Folder,
    /// A mailbox (#31).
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

/// Why a file was not taken. The German sentence is shown beside the file name.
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
    /// A watched folder or a mailbox does not bring back what the owner deleted (#27).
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

/// One file of an import with what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResult {
    pub name: String,
    pub outcome: Outcome,
}

pub fn archive_root(database: &Path) -> PathBuf {
    database.parent().map_or_else(
        || PathBuf::from(ARCHIVE_FOLDER),
        |dir| dir.join(ARCHIVE_FOLDER),
    )
}

/// Where the bytes of a hash lie: `<root>/<first two hex>/<hash>.<ext>`.
pub fn stored_path(root: &Path, sha256: &str, file_type: FileType) -> PathBuf {
    root.join(&sha256[..2])
        .join(format!("{sha256}.{}", file_type.extension()))
}

/// Imports the bytes of one file. The bytes that were hashed are the bytes that are written.
pub fn import_bytes(
    conn: &Connection,
    root: &Path,
    pdfium: Option<&Pdfium>,
    bytes: &[u8],
    original_name: &str,
    source: Source,
    now: Timestamp,
) -> Outcome {
    match import_checked(conn, root, pdfium, bytes, original_name, source, now) {
        Ok(outcome) => outcome,
        Err(refusal) => Outcome::Refused(refusal),
    }
}

fn import_checked(
    conn: &Connection,
    root: &Path,
    pdfium: Option<&Pdfium>,
    bytes: &[u8],
    original_name: &str,
    source: Source,
    now: Timestamp,
) -> Result<Outcome, Refusal> {
    let prepared = prepare(pdfium, bytes)?;
    store(conn, root, &prepared, bytes, original_name, source, now)
}

/// What is known about a file before the archive is touched: its type, its pages and its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub file_type: FileType,
    pub pages: Option<u32>,
    pub sha256: String,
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
    bytes: &[u8],
    original_name: &str,
    source: Source,
    now: Timestamp,
) -> Result<Outcome, Refusal> {
    if let Some(id) = find_by_hash(conn, &prepared.sha256).map_err(|_| Refusal::NotStored)? {
        return Ok(Outcome::Known { id });
    }
    if matches!(source, Source::Folder | Source::Mail)
        && was_deleted(conn, &prepared.sha256).map_err(|_| Refusal::NotStored)?
    {
        return Err(Refusal::DeletedBefore);
    }
    write_once(
        &stored_path(root, &prepared.sha256, prepared.file_type),
        bytes,
    )
    .map_err(|_| Refusal::NotStored)?;
    conn.execute(
        "INSERT INTO documents (sha256, file_type, original_name, size_bytes, pages, source, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (
            &prepared.sha256,
            prepared.file_type.code(),
            original_name,
            i64::try_from(bytes.len()).map_err(|_| Refusal::NotStored)?,
            prepared.pages,
            source.code(),
            now.to_string(),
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

/// Every file below the given paths, folders walked through, in a stable order.
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        collect(path, &mut files);
    }
    files
}

fn collect(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        // A linked folder inside is not walked (#143), a link to a folder above would never end.
        let mut children: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|entry| {
                !(entry.file_type().is_ok_and(|kind| kind.is_symlink()) && entry.path().is_dir())
            })
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for child in children {
            collect(&child, files);
        }
    } else if path.is_file() {
        files.push(path.to_path_buf());
    }
}

/// Imports files and folders from the disk, one result per file.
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

/// A row of the list of documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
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
    /// Why the downloads folder took it (#28), None for every other way in.
    pub arrival: Option<String>,
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Listed>> {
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
    let listed: Vec<Listed> = statement
        .query_map([], |row| {
            Ok(Listed {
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

/// Why a mailbox took each document that came from a mail, by document (#31): the verdict of the mail whose hash
/// begins the name of the job's file. Matched in memory by the first 16 letters of the hash, not by a join of every job
/// with every mail, which took 111 ms on the owner's archive (#60).
fn mail_arrivals(conn: &Connection) -> rusqlite::Result<std::collections::HashMap<i64, String>> {
    let verdicts: std::collections::HashMap<String, String> = conn
        .prepare("SELECT substr(message_hash, 1, 16), verdict FROM mail_messages ORDER BY rowid")?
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
    let mut found = std::collections::HashMap::new();
    for (document, path) in jobs {
        if found.contains_key(&document) {
            continue;
        }
        let letters: Vec<char> = path.chars().collect();
        let verdict = letters
            .windows(16)
            .find_map(|window| verdicts.get(&window.iter().collect::<String>()));
        if let Some(verdict) = verdict {
            found.insert(document, verdict.clone());
        }
    }
    Ok(found)
}

/// The folder beside the archive where the original of a deleted document goes, so a wrong click
/// can be undone by hand until the owner empties it (#17).
pub const TRASH_FOLDER: &str = "Papierkorb";

/// Runs `run` in a savepoint: all of it, or nothing of it. Unlike a transaction it nests, so a
/// deletion of several documents is one change made of the deletions of each (#129).
pub(crate) fn in_savepoint<T>(
    conn: &Connection,
    run: impl FnOnce() -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    conn.execute_batch("SAVEPOINT whole")?;
    match run() {
        Ok(value) => {
            // A release that fails would leave the connection in a transaction for good (#151).
            if let Err(error) = conn.execute_batch("RELEASE whole") {
                let _ = conn.execute_batch("ROLLBACK TO whole; RELEASE whole");
                return Err(error);
            }
            Ok(value)
        }
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK TO whole; RELEASE whole");
            Err(error)
        }
    }
}

/// What is left of a deleted document once its rows are gone: its original and its hash, for the
/// Papierkorb and the previews.
pub struct Gone {
    sha256: String,
    original: String,
    stored: Option<PathBuf>,
}

/// Removes a document from the archive: its row and every row about it, in one transaction. The
/// original moves to `Papierkorb` beside the archive folder under its hash and original name.
/// Returns where the original went, `None` when it was already missing or could not be moved.
pub fn delete(conn: &Connection, root: &Path, id: i64) -> rusqlite::Result<Option<PathBuf>> {
    let gone = delete_rows(conn, root, id)?;
    Ok(gone.to_trash(root))
}

/// The rows of `delete`, in a savepoint, leaving the files to `Gone::to_trash` once the change holds.
pub fn delete_rows(conn: &Connection, root: &Path, id: i64) -> rusqlite::Result<Gone> {
    let (sha256, original): (String, String) = conn.query_row(
        "SELECT sha256, original_name FROM documents WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let stored = stored_of(conn, root, id)?.map(|(path, _)| path);
    in_savepoint(conn, || {
        for table in [
            "field_values",
            "field_checks",
            "page_lines",
            "page_lines_mended",
            "pages",
            "decisions",
            "e_invoices",
            "links",
            "paid_by",
            "paid_outside",
            "link_questions",
            "intake_jobs",
            "tax_assignments",
        ] {
            conn.execute(&format!("DELETE FROM {table} WHERE document_id = ?1"), [id])?;
        }
        conn.execute(
            "DELETE FROM receipts_of WHERE receipt_id = ?1 OR invoice_id = ?1",
            [id],
        )?;
        conn.execute(
            "UPDATE orders SET document_id = NULL WHERE document_id = ?1",
            [id],
        )?;
        conn.execute("DELETE FROM documents WHERE id = ?1", [id])?;
        // A watched folder or a mailbox does not bring it back (#27).
        conn.execute(
            "INSERT OR IGNORE INTO deleted_sources (sha256, deleted_at) VALUES (?1, ?2)",
            rusqlite::params![sha256, Timestamp::now().to_string()],
        )?;
        Ok(())
    })?;
    Ok(Gone {
        sha256,
        original,
        stored,
    })
}

/// The longest original name kept in the Papierkorb, so the name with its hash fits every file system.
const TRASH_NAME_MOST: usize = 120;

impl Gone {
    /// Moves the original to the Papierkorb and removes its page images (#129): they are the pages
    /// of a document the owner deleted. Returns where the original went.
    pub fn to_trash(self, root: &Path) -> Option<PathBuf> {
        if let Some(cache) = root.parent().map(|dir| dir.join(crate::previews::FOLDER))
            && let Ok(images) = std::fs::read_dir(cache)
        {
            let prefix = format!("{}-", self.sha256);
            for image in images.flatten() {
                if image.file_name().to_string_lossy().starts_with(&prefix) {
                    let _ = std::fs::remove_file(image.path());
                }
            }
        }
        let path = self.stored.filter(|path| path.exists())?;
        let trash = trash_folder(root);
        let safe_name: String = self
            .original
            .chars()
            .map(|c| {
                if "/\\:*?\"<>|".contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .take(TRASH_NAME_MOST)
            .collect();
        let short = &self.sha256[..self.sha256.len().min(12)];
        // A name taken by an earlier file of the same hash gets a number, never overwrites it.
        let target = (1..)
            .map(|n| {
                trash.join(if n == 1 {
                    format!("{short}_{safe_name}")
                } else {
                    format!("{short}_{n}_{safe_name}")
                })
            })
            .find(|candidate| !candidate.exists())?;
        // The rows are gone. A file that cannot be moved stays where it was, unused, and says so.
        if std::fs::create_dir_all(&trash).is_ok() && std::fs::rename(&path, &target).is_ok() {
            return Some(target);
        }
        crate::log::problem("Ein gelöschtes Dokument kam nicht in den Papierkorb");
        None
    }
}

/// The Papierkorb beside the archive folder `root`.
pub fn trash_folder(root: &Path) -> PathBuf {
    root.parent()
        .map_or_else(|| PathBuf::from(TRASH_FOLDER), |dir| dir.join(TRASH_FOLDER))
}

/// What lies in the Papierkorb (#67): the files and their bytes, none when it does not exist yet.
pub fn trash_contents(root: &Path) -> std::io::Result<(u32, u64)> {
    let folder = trash_folder(root);
    if !folder.exists() {
        return Ok((0, 0));
    }
    let mut files = 0_u32;
    let mut bytes = 0_u64;
    for entry in std::fs::read_dir(&folder)? {
        let meta = entry?.metadata()?;
        if meta.is_file() {
            files = files.saturating_add(1);
            bytes = bytes.saturating_add(meta.len());
        }
    }
    Ok((files, bytes))
}

/// "Papierkorb leeren …" (#67): deletes the files in it for good. Returns how many went.
pub fn empty_trash(root: &Path) -> std::io::Result<u32> {
    let folder = trash_folder(root);
    if !folder.exists() {
        return Ok(0);
    }
    let mut removed = 0_u32;
    for entry in std::fs::read_dir(&folder)? {
        let entry = entry?;
        if entry.metadata()?.is_file() {
            std::fs::remove_file(entry.path())?;
            removed = removed.saturating_add(1);
        }
    }
    Ok(removed)
}

/// Whether the owner deleted a document of this hash before.
pub fn was_deleted(conn: &Connection, sha256: &str) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM deleted_sources WHERE sha256 = ?1",
            [sha256],
            |_| Ok(true),
        )
        .optional()?
        .is_some())
}

/// Where the original of a document lies and what it is.
pub fn stored_of(
    conn: &Connection,
    root: &Path,
    id: i64,
) -> rusqlite::Result<Option<(PathBuf, FileType)>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT sha256, file_type FROM documents WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(sha256, code)| {
        let file_type = [
            FileType::Pdf,
            FileType::Png,
            FileType::Jpeg,
            FileType::Webp,
            FileType::Csv,
            FileType::Mail,
        ]
        .into_iter()
        .find(|t| t.code() == code)?;
        Some((stored_path(root, &sha256, file_type), file_type))
    }))
}

/// Replaces the pages and lines of a document and sets its text state.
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

/// The lines of every page of a document, top to bottom, page after page.
pub fn lines_of(conn: &Connection, id: i64) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT text FROM page_lines WHERE document_id = ?1 ORDER BY page, line")?;
    let lines = statement.query_map([id], |row| row.get(0))?;
    // A text layer split inside its words is read mended (#155).
    Ok(crate::readers::mend::mended(
        lines.collect::<rusqlite::Result<_>>()?,
    ))
}

/// Sets the kind of a document and the signals it rests on.
pub fn set_kind(
    conn: &Connection,
    id: i64,
    kind: crate::kinds::Kind,
    signals: &[&str],
) -> rusqlite::Result<()> {
    let by_owner = signals.contains(&"owner");
    let signals = serde_json::to_string(signals).unwrap_or_else(|_| "[]".into());
    // The kind the owner chose stays (#145): no reader, model or hint of a mail changes it.
    conn.execute(
        "UPDATE documents SET kind = ?2, kind_signals = ?3 WHERE id = ?1
         AND (?4 OR kind_signals IS NULL OR kind_signals NOT LIKE '%\"owner\"%')",
        rusqlite::params![id, kind.code(), signals, by_owner],
    )?;
    Ok(())
}

/// Gives every document read by an older version its kind (#10): those with text but no signals.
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
mod tests {
    use super::*;
    use crate::archive::{self, Opened};
    use crate::testing;

    struct Fixture {
        _dir: tempfile::TempDir,
        archive: archive::Archive,
        root: PathBuf,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(archive::FILE_NAME);
        let Opened::Ready(archive) = archive::open(&path, testing::t0()).unwrap() else {
            panic!("archive not ready")
        };
        let root = archive_root(&path);
        Fixture {
            _dir: dir,
            archive,
            root,
        }
    }

    fn import(fixture: &Fixture, bytes: &[u8], name: &str) -> Outcome {
        import_bytes(
            fixture.archive.connection(),
            &fixture.root,
            Some(testing::pdfium()),
            bytes,
            name,
            Source::Dialog,
            testing::t0(),
        )
    }

    #[test]
    fn documents_read_before_the_kind_existed_get_it_once() {
        let fixture = fixture();
        let conn = fixture.archive.connection();
        let Outcome::Added { id } = import(
            &fixture,
            &testing::pdf(&["Rechnungsnummer 1", "Umsatzsteuer 1,00"]),
            "r.pdf",
        ) else {
            panic!("not added")
        };
        let read = crate::pages::read(
            testing::pdfium(),
            &testing::pdf(&["Rechnungsnummer 1", "Umsatzsteuer 1,00"]),
        )
        .unwrap();
        save_pages(conn, id, &read, "text").unwrap();
        assert_eq!(classify_missing(conn).unwrap(), 1);
        let kind: String = conn
            .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kind, "invoice");
        assert_eq!(
            classify_missing(conn).unwrap(),
            0,
            "a second start classifies nothing again"
        );
    }

    #[test]
    fn detects_the_type_from_the_bytes() {
        assert_eq!(
            FileType::detect(&testing::pdf(&["Rechnung"])),
            Some(FileType::Pdf)
        );
        assert_eq!(FileType::detect(testing::PNG), Some(FileType::Png));
        assert_eq!(
            FileType::detect(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
            Some(FileType::Jpeg)
        );
        assert_eq!(
            FileType::detect(b"RIFF\x24\0\0\0WEBPVP8 "),
            Some(FileType::Webp)
        );
        assert_eq!(FileType::detect(b"Hallo"), None);
    }

    #[test]
    fn stores_the_bytes_unchanged_under_their_hash() {
        let fixture = fixture();
        let bytes = testing::pdf(&["Rechnung 2026-001", "Summe 49,99 EUR"]);
        let Outcome::Added { id } = import(&fixture, &bytes, "rechnung.pdf") else {
            panic!("not added")
        };
        let sha256 = hex(&Sha256::digest(&bytes));
        let stored = stored_path(&fixture.root, &sha256, FileType::Pdf);
        assert_eq!(
            stored
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            &sha256[..2]
        );
        assert_eq!(hex(&Sha256::digest(fs::read(&stored).unwrap())), sha256);
        let listed = list(fixture.archive.connection()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, id);
        assert_eq!(listed[0].name, "rechnung.pdf");
        assert_eq!(listed[0].kind, "unknown");
        assert_eq!(listed[0].pages, Some(1));
    }

    #[test]
    fn the_same_file_twice_is_stored_once() {
        let fixture = fixture();
        let bytes = testing::pdf(&["Gehaltsabrechnung"]);
        let Outcome::Added { id } = import(&fixture, &bytes, "a.pdf") else {
            panic!("not added")
        };
        assert_eq!(import(&fixture, &bytes, "kopie.pdf"), Outcome::Known { id });
        assert_eq!(list(fixture.archive.connection()).unwrap().len(), 1);
    }

    #[test]
    fn refuses_empty_unknown_damaged_and_protected_files() {
        let fixture = fixture();
        assert_eq!(
            import(&fixture, b"", "leer.pdf"),
            Outcome::Refused(Refusal::Empty)
        );
        assert_eq!(
            import(&fixture, b"nur Text", "notiz.txt"),
            Outcome::Refused(Refusal::UnknownType)
        );
        let whole = testing::pdf(&["Rechnung"]);
        let damaged = &whole[..whole.len() / 3];
        assert_eq!(
            import(&fixture, damaged, "kaputt.pdf"),
            Outcome::Refused(Refusal::Damaged)
        );
        let protected = testing::protected_pdf(&["Geheim"], "passwort");
        assert_eq!(
            import(&fixture, &protected, "geschuetzt.pdf"),
            Outcome::Refused(Refusal::PasswordProtected)
        );
        assert!(list(fixture.archive.connection()).unwrap().is_empty());
        assert!(
            !fixture.root.exists(),
            "a refused file leaves nothing in the archive folder"
        );
    }

    #[test]
    fn a_pdf_cannot_be_taken_without_the_engine() {
        let fixture = fixture();
        let outcome = import_bytes(
            fixture.archive.connection(),
            &fixture.root,
            None,
            &testing::pdf(&["Rechnung"]),
            "r.pdf",
            Source::Drop,
            testing::t0(),
        );
        assert_eq!(outcome, Outcome::Refused(Refusal::PdfEngineMissing));
    }

    #[test]
    fn a_folder_is_walked_through_and_system_files_are_left_out() {
        let fixture = fixture();
        let source = tempfile::tempdir().unwrap();
        let nested = source.path().join("2026").join("März");
        fs::create_dir_all(&nested).unwrap();
        fs::write(source.path().join("a.pdf"), testing::pdf(&["A"])).unwrap();
        fs::write(nested.join("b.png"), testing::PNG).unwrap();
        fs::write(nested.join("notiz.txt"), b"Notiz").unwrap();
        fs::write(nested.join(".DS_Store"), b"x").unwrap();
        let results = import_paths(
            fixture.archive.connection(),
            &fixture.root,
            Some(testing::pdfium()),
            &[source.path().to_path_buf()],
            Source::Drop,
            testing::t0(),
        );
        let names: Vec<&str> = results.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["b.png", "notiz.txt", "a.pdf"]);
        let added = results
            .iter()
            .filter(|r| matches!(r.outcome, Outcome::Added { .. }))
            .count();
        let refused = results
            .iter()
            .filter(|r| r.outcome == Outcome::Refused(Refusal::UnknownType))
            .count();
        assert_eq!((added, refused), (2, 1));
    }

    #[test]
    fn the_kind_the_owner_chose_stays() {
        let fixture = fixture();
        let conn = fixture.archive.connection();
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 3), 'pdf', 'unknown', 'a.pdf', 1, 'dialog', 'x')",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        set_kind(conn, id, crate::kinds::Kind::Invoice, &["owner"]).unwrap();
        // A reader, the image model or a mail's hint tells another kind (#145).
        set_kind(conn, id, crate::kinds::Kind::Other, &["image"]).unwrap();
        set_kind(conn, id, crate::kinds::Kind::Receipt, &["mail:model"]).unwrap();
        let kind: String = conn
            .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kind, "invoice");
        set_kind(conn, id, crate::kinds::Kind::Payslip, &["owner"]).unwrap();
        let kind: String = conn
            .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kind, "payslip", "the owner changes it");
    }
}
