//! The downloads folder: watched only when the owner switches it on, and a file of it
//! is taken only when it looks like an invoice, a payslip, a receipt or a statement. Code decides
//! first, the local model only for a PDF with text that code did not take (knowledge/decision-folders.md).

use std::path::Path;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::documents::FileType;
use crate::kinds::Kind;
use crate::ollama::{LocalModel, Question};
use crate::pdf::Pdfium;

/// How the reason of every file that was taken begins. `counts` tells the taken ones by it.
const TAKEN: &str = "Aus den Downloads übernommen";
/// The verdict of a file that lay in the folder when the owner switched the downloads on.
const LAY_THERE: &str = "lag schon da";
const MAX_LINES_FOR_THE_MODEL: usize = 80;
const SYSTEM: &str = "Du sortierst Dateien aus dem Download-Ordner. Sage nur, welche Art das Dokument hat: \
eine Rechnung (invoice), eine Gehaltsabrechnung (payslip), ein Zahlungsbeleg oder eine Quittung (receipt), \
ein Kontoauszug (statement) oder etwas anderes (other). Erfinde nichts.";

/// Whether a file of the downloads is taken, and why, in German for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub take: bool,
    pub reason: String,
}

impl Verdict {
    fn taken(how: &str) -> Self {
        Self {
            take: true,
            reason: format!("{TAKEN} ({how})."),
        }
    }

    fn left_out(reason: &str) -> Self {
        Self {
            take: false,
            reason: reason.to_owned(),
        }
    }
}

/// Looks at a file of the downloads: a statement as CSV by its layout, a PDF by the signals of its
/// text and, where they say nothing, by the model. Anything else stays out.
pub fn select(pdfium: Option<&Pdfium>, model: Option<&dyn LocalModel>, path: &Path) -> Verdict {
    let Ok(bytes) = std::fs::read(path) else {
        return Verdict::left_out("Die Datei ließ sich nicht lesen.");
    };
    match FileType::detect(&bytes) {
        Some(FileType::Csv) => Verdict::taken("ein Kontoauszug als CSV"),
        Some(FileType::Pdf) => select_pdf(pdfium, model, &bytes),
        Some(FileType::Mail) | None => {
            Verdict::left_out("Dateien dieser Art nimmt das Archiv nicht an.")
        }
        Some(_) => Verdict::left_out("Bilder werden aus den Downloads nicht übernommen."),
    }
}

fn select_pdf(pdfium: Option<&Pdfium>, model: Option<&dyn LocalModel>, bytes: &[u8]) -> Verdict {
    let Some(pdfium) = pdfium else {
        return Verdict::left_out("PDFs können gerade nicht gelesen werden.");
    };
    let Ok(pages) = crate::pages::read(pdfium, bytes) else {
        return Verdict::left_out("Die PDF ließ sich nicht lesen.");
    };
    let lines: Vec<String> = pages
        .iter()
        .flat_map(|page| page.lines.iter().map(|line| line.text.clone()))
        .collect();
    if lines.is_empty() {
        return Verdict::left_out("Eine PDF ohne Text wird aus den Downloads nicht übernommen.");
    }
    let by_code = crate::kinds::classify(lines.iter().map(String::as_str)).kind;
    if is_of_money(by_code) {
        return Verdict::taken(&format!("sieht aus wie {}", kind_word(by_code)));
    }
    match model.and_then(|model| ask_kind(model, &lines)) {
        Some(kind) if is_of_money(kind) => {
            Verdict::taken(&format!("laut Modell {}", kind_word(kind)))
        }
        Some(_) => Verdict::left_out("Laut Modell kein Beleg, nicht übernommen."),
        None => Verdict::left_out(
            "Kein Zeichen eines Belegs, und ohne Modell wird nicht weiter geprüft.",
        ),
    }
}

/// Whether the kind is one of the four the downloads and a mailbox take: a document of money.
pub fn is_of_money(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Invoice | Kind::Payslip | Kind::Receipt | Kind::Statement
    )
}

/// The kind with its article, as a verdict names it.
pub fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Invoice => "eine Rechnung",
        Kind::Payslip => "eine Gehaltsabrechnung",
        Kind::Receipt => "ein Zahlungsbeleg",
        Kind::Statement => "ein Kontoauszug",
        Kind::Payroll => "eine Lohnunterlage",
        Kind::Delivery => "ein Lieferschein oder eine Bestellung",
        Kind::Notice => "ein Bescheid",
        Kind::Contract => "ein Vertrag oder ein Schreiben einer Versicherung",
        Kind::Other | Kind::Unknown => "kein Beleg",
    }
}

/// The kind the model gives a text that code could not tell, `None` where it gave no answer to use.
pub fn ask_kind(model: &dyn LocalModel, lines: &[String]) -> Option<Kind> {
    let schema = json!({
        "type": "object",
        "properties": { "kind": { "type": "string", "enum": ["invoice", "payslip", "receipt", "statement", "other"] } },
        "required": ["kind"],
    });
    let text: String = lines
        .iter()
        .take(MAX_LINES_FOR_THE_MODEL)
        .map(|line| format!("{line}\n"))
        .collect();
    let answer = model
        .ask(&Question {
            system: SYSTEM,
            prompt: &text,
            schema: &schema,
            images: &[],
        })
        .ok()?;
    let answer: serde_json::Value = serde_json::from_str(&answer).ok()?;
    Some(Kind::from_code(answer["kind"].as_str()?))
}

pub fn is_on(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT id FROM watched_folders WHERE is_downloads = 1",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .is_some())
}

/// What "Downloads beobachten" found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchedOn {
    /// The downloads are watched from now on, and `left` files that lay there are left alone.
    Now {
        left: usize,
    },
    Already,
    /// The folder is watched as a folder of the owner or as the inbox and stays theirs.
    FolderOfOwner,
}

/// Switches the downloads on: the folder is watched at its top level, and what lies there now is
/// noted as seen and left alone.
pub fn switch_on(conn: &Connection, dir: &Path, now: Timestamp) -> rusqlite::Result<SwitchedOn> {
    if is_on(conn)? {
        return Ok(SwitchedOn::Already);
    }
    let tx = conn.unchecked_transaction()?;
    if watched_already(&tx, dir)? {
        return Ok(SwitchedOn::FolderOfOwner);
    }
    tx.execute(
        "INSERT INTO watched_folders (path, is_downloads, recursive, added_at) VALUES (?1, 1, 0, ?2)",
        params![dir.to_string_lossy(), now.to_string()],
    )?;
    let id: i64 = tx.query_row(
        "SELECT id FROM watched_folders WHERE is_downloads = 1",
        [],
        |row| row.get(0),
    )?;
    let folder = crate::folders::Folder {
        id,
        is_downloads: true,
        ..crate::folders::Folder::unlisted(dir, false)
    };
    let existing = crate::folders::new_files(&tx, &folder)?;
    for path in &existing {
        crate::folders::mark_seen(&tx, id, path, now)?;
        let lay_there = crate::folders::Noted {
            reason: Some(LAY_THERE),
            taken: false,
        };
        crate::folders::note_verdict(&tx, id, path, &lay_there)?;
    }
    tx.commit()?;
    Ok(SwitchedOn::Now {
        left: existing.len(),
    })
}

/// Whether the folder is watched already as a folder of the owner or as the inbox.
pub fn watched_already(conn: &Connection, dir: &Path) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM watched_folders WHERE path = ?1 AND is_downloads = 0",
            [dir.to_string_lossy()],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Both deletes or neither, so no folder of the downloads stays without what it had seen.
pub fn switch_off(conn: &Connection) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM seen_files WHERE folder_id IN (SELECT id FROM watched_folders WHERE is_downloads = 1)", [])?;
    tx.execute("DELETE FROM watched_folders WHERE is_downloads = 1", [])?;
    tx.commit()
}

/// "Vorhandene prüfen": the files left when the downloads were switched on are looked at again. Returns how many.
pub fn recheck(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        &format!(
            "DELETE FROM seen_files WHERE verdict = '{LAY_THERE}' AND folder_id IN (SELECT id FROM watched_folders WHERE is_downloads = 1)"
        ),
        [],
    )
}

/// What the downloads gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub taken: u32,
    /// Left out after a look.
    pub left_out: u32,
    /// Lay there before the downloads were watched.
    pub lying: u32,
}

pub fn counts(conn: &Connection) -> rusqlite::Result<Counts> {
    conn.query_row(
        &format!(
            "SELECT count(*) FILTER (WHERE verdict LIKE '{TAKEN}%'),
                count(*) FILTER (WHERE verdict IS NOT NULL AND verdict NOT LIKE '{TAKEN}%' AND verdict <> '{LAY_THERE}'),
                count(*) FILTER (WHERE verdict = '{LAY_THERE}')
         FROM seen_files WHERE folder_id IN (SELECT id FROM watched_folders WHERE is_downloads = 1)"
        ),
        [],
        |row| {
            Ok(Counts {
                taken: row.get(0)?,
                left_out: row.get(1)?,
                lying: row.get(2)?,
            })
        },
    )
}

#[cfg(test)]
mod tests;
