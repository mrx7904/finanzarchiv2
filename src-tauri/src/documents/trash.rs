//! Deleting a document: its rows go in one change, its original moves to the Papierkorb beside the archive folder, so
//! a wrong click can be undone by hand until the owner empties it.

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension};

use super::{in_savepoint, stored_of};

pub const TRASH_FOLDER: &str = "Papierkorb";
/// The longest original name kept in the Papierkorb, so the name with its hash fits every file system.
const MAX_TRASH_NAME_CHARS: usize = 120;
/// How much of the hash begins a name in the Papierkorb.
const TRASH_HASH_LETTERS: usize = 12;
/// What a file system of Windows, macOS or Linux refuses in a name.
const REFUSED_IN_A_NAME: &str = "/\\:*?\"<>|";
/// Every table that holds rows about a document by `document_id`.
const TABLES_OF_A_DOCUMENT: [&str; 13] = [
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
];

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
        for table in TABLES_OF_A_DOCUMENT {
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
        // The hash is remembered, so a watched folder or a mailbox does not bring the document back.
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

/// What is left of a deleted document once its rows are gone: its original and its hash, for the
/// Papierkorb and the previews.
pub struct Gone {
    sha256: String,
    original: String,
    stored: Option<PathBuf>,
}

impl Gone {
    /// Moves the original to the Papierkorb and removes the page images of the document. Returns where the original
    /// went.
    pub fn to_trash(self, root: &Path) -> Option<PathBuf> {
        self.remove_page_images(root);
        let path = self.stored.as_ref().filter(|path| path.exists())?;
        let trash = trash_folder(root);
        let target = self.free_name_in(&trash)?;
        // The rows are gone. A file that cannot be moved stays where it was, unused, and says so.
        if fs::create_dir_all(&trash).is_ok() && fs::rename(path, &target).is_ok() {
            return Some(target);
        }
        crate::log::problem("Ein gelöschtes Dokument kam nicht in den Papierkorb");
        None
    }

    fn remove_page_images(&self, root: &Path) {
        let Some(cache) = root.parent().map(|dir| dir.join(crate::previews::FOLDER)) else {
            return;
        };
        let Ok(images) = fs::read_dir(cache) else {
            return;
        };
        let prefix = format!("{}-", self.sha256);
        for image in images.flatten() {
            if image.file_name().to_string_lossy().starts_with(&prefix) {
                // An image that stays is never shown again: no document asks for its hash.
                let _ = fs::remove_file(image.path());
            }
        }
    }

    /// A name in the Papierkorb no file has yet: one taken by an earlier file of the same hash gets a number, never
    /// overwrites it.
    fn free_name_in(&self, trash: &Path) -> Option<PathBuf> {
        let safe_name: String = self
            .original
            .chars()
            .map(|c| {
                if REFUSED_IN_A_NAME.contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .take(MAX_TRASH_NAME_CHARS)
            .collect();
        let short = &self.sha256[..self.sha256.len().min(TRASH_HASH_LETTERS)];
        (1..)
            .map(|n| {
                trash.join(if n == 1 {
                    format!("{short}_{safe_name}")
                } else {
                    format!("{short}_{n}_{safe_name}")
                })
            })
            .find(|candidate| !candidate.exists())
    }
}

pub fn trash_folder(root: &Path) -> PathBuf {
    root.parent()
        .map_or_else(|| PathBuf::from(TRASH_FOLDER), |dir| dir.join(TRASH_FOLDER))
}

/// How many files lie in the Papierkorb and how many bytes they have, none when it does not exist yet.
pub fn trash_contents(root: &Path) -> std::io::Result<(u32, u64)> {
    let folder = trash_folder(root);
    if !folder.exists() {
        return Ok((0, 0));
    }
    let mut files = 0_u32;
    let mut bytes = 0_u64;
    for entry in fs::read_dir(&folder)? {
        let meta = entry?.metadata()?;
        if meta.is_file() {
            files = files.saturating_add(1);
            bytes = bytes.saturating_add(meta.len());
        }
    }
    Ok((files, bytes))
}

/// Deletes the files in the Papierkorb for good. Returns how many went.
pub fn empty_trash(root: &Path) -> std::io::Result<u32> {
    let folder = trash_folder(root);
    if !folder.exists() {
        return Ok(0);
    }
    let mut removed = 0_u32;
    for entry in fs::read_dir(&folder)? {
        let entry = entry?;
        if entry.metadata()?.is_file() {
            fs::remove_file(entry.path())?;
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
