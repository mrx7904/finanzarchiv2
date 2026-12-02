//! Taking a list and the documents of a tax year out of the archive (#69). Everything goes to a folder or a file the
//! owner picked, nothing is sent anywhere, and the archive is only read: originals are copied, never moved.
//!
//! The table is a CSV for Excel and Numbers on a German system (`knowledge/decision-taxes.md`, "Export"): UTF-8 with
//! a byte order mark, so umlauts open right in Excel; the semicolon as separator, as Excel expects it where the comma
//! is the decimal sign; amounts as `-1234,56` without a thousands sign; days as `31.12.2026`; lines end in CRLF; a
//! field with a separator, a quote or a line break stands in quotes, a quote doubled.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::taxes::{self, On};

/// Why an export did not write.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("Der Ordner ist nicht leer.")]
    NotEmpty,
    #[error("Die Datei ließ sich nicht schreiben.")]
    Write(#[from] std::io::Error),
    #[error("Datenbank")]
    Database(#[from] rusqlite::Error),
}

/// What an export wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The table.
    pub table: PathBuf,
    /// The originals copied beside it.
    pub files: u32,
    /// The rows of the table, sums and notice left out.
    pub rows: u32,
}

/// An amount in cents as the table writes it: `-1234,56`.
pub fn amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{},{:02}", abs / 100, abs % 100)
}

/// An ISO day `2026-12-31` as the table writes it: `31.12.2026`. Anything else stays as it is.
pub fn day(iso: &str) -> String {
    match iso
        .get(..10)
        .and_then(|day| day.parse::<jiff::civil::Date>().ok())
    {
        Some(day) => day.strftime("%d.%m.%Y").to_string(),
        None => iso.to_owned(),
    }
}

fn field(text: &str) -> String {
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// The bytes of a table: the byte order mark, then each line of fields joined by semicolons and ended by CRLF.
pub fn table(lines: &[Vec<String>]) -> Vec<u8> {
    let mut out = "\u{feff}".to_owned();
    for line in lines {
        let fields: Vec<String> = line.iter().map(|text| field(text)).collect();
        out.push_str(&fields.join(";"));
        out.push_str("\r\n");
    }
    out.into_bytes()
}

/// A name a file may carry on Windows and macOS.
fn safe(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_owned();
    if trimmed.is_empty() {
        "Dokument".to_owned()
    } else {
        trimmed
    }
}

/// Whether a folder holds anything.
pub fn is_empty(folder: &Path) -> std::io::Result<bool> {
    if !folder.exists() {
        return Ok(true);
    }
    Ok(fs::read_dir(folder)?.next().is_none())
}

fn document_name(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
        [id],
        |row| row.get(0),
    )
}

/// The sender of a document, or its employer, as the checks chose it.
fn sender(conn: &Connection, id: i64) -> rusqlite::Result<Option<String>> {
    let chosen = crate::checks::chosen(&crate::checks::values(conn, id)?);
    Ok(chosen
        .get("sender")
        .or_else(|| chosen.get("employer"))
        .map(|seen| seen.value.clone()))
}

fn party_of_booking(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    Ok(conn
        .query_row(
            "SELECT coalesce(p.name, b.other_side, '') FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

/// Copies an original under `folder`, named after the document, a second of the same name numbered. Never moves it.
fn copy_original(
    conn: &Connection,
    root: &Path,
    id: i64,
    folder: &Path,
    taken: &mut HashSet<PathBuf>,
) -> Result<Option<PathBuf>, ExportError> {
    let Some((source, file_type)) = crate::documents::stored_of(conn, root, id)? else {
        return Ok(None);
    };
    if !source.exists() {
        return Ok(None);
    }
    let extension = match file_type {
        crate::documents::FileType::Mail => "txt",
        other => other.code(),
    };
    let base = safe(&document_name(conn, id)?);
    fs::create_dir_all(folder)?;
    let mut target = folder.join(format!("{base}.{extension}"));
    let mut number = 2;
    while taken.contains(&target) || target.exists() {
        target = folder.join(format!("{base} ({number}).{extension}"));
        number += 1;
    }
    fs::copy(&source, &target)?;
    taken.insert(target.clone());
    Ok(Some(target))
}

/// The tax year into `folder`: one table with every entry and the sums per section, and a copy of every document of
/// the year in a folder per section. A folder that is not empty is refused unless `into_non_empty`.
pub fn tax_year(
    conn: &Connection,
    root: &Path,
    year: i32,
    folder: &Path,
    into_non_empty: bool,
) -> Result<Written, ExportError> {
    if !into_non_empty && !is_empty(folder)? {
        return Err(ExportError::NotEmpty);
    }
    let found = taxes::year(conn, year)?;
    fs::create_dir_all(folder)?;
    let mut lines: Vec<Vec<String>> = vec![
        vec![taxes::CHECK_NOTICE.to_owned()],
        [
            "Abschnitt",
            "ELSTER",
            "Tag",
            "Partner oder Absender",
            "Brutto",
            "Zählt",
            "Hinweise",
            "Datei",
        ]
        .map(str::to_owned)
        .to_vec(),
    ];
    let mut taken = HashSet::new();
    let mut files = 0;
    let mut rows = 0;
    for section in &found.sections {
        let section_folder = folder.join(safe(section.category.label));
        for entry in &section.entries {
            let (who, file) = match entry.on {
                On::Document(id) => {
                    let who = sender(conn, id)?.unwrap_or(document_name(conn, id)?);
                    let file = copy_original(conn, root, id, &section_folder, &mut taken)?;
                    (who, file)
                }
                On::Booking(id) => (party_of_booking(conn, id)?, None),
            };
            if file.is_some() {
                files += 1;
            }
            let notes: Vec<&str> = entry.notes.iter().map(|note| note.text()).collect();
            lines.push(vec![
                section.category.label.to_owned(),
                section.category.elster.to_owned(),
                day(&entry.day.to_string()),
                who,
                amount(entry.gross),
                amount(entry.counted),
                notes.join(", "),
                file.as_deref()
                    .and_then(|file| file.strip_prefix(folder).ok())
                    .map(|file| file.display().to_string())
                    .unwrap_or_default(),
            ]);
            rows += 1;
        }
        lines.push(vec![
            format!("Summe {}", section.category.label),
            section.category.elster.to_owned(),
            String::new(),
            String::new(),
            String::new(),
            amount(section.counted),
        ]);
    }
    let mut total = |label: &str, cents: Option<i64>| {
        if let Some(cents) = cents {
            lines.push(vec![
                label.to_owned(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                amount(cents),
            ]);
        }
    };
    total("Entfernungspauschale", found.entfernungspauschale);
    total("Homeoffice-Pauschale", found.homeoffice);
    total("Werbungskosten zusammen", Some(found.werbungskosten));
    let table_path = folder.join(format!("Steuern {year}.csv"));
    fs::write(&table_path, table(&lines))?;
    Ok(Written {
        table: table_path,
        files,
        rows,
    })
}

fn kind_label(kind: &str) -> &'static str {
    match crate::kinds::Kind::from_code(kind) {
        crate::kinds::Kind::Unknown => "Art offen",
        known => known.label(),
    }
}

/// The documents the window lists, in its order, as a table at `path` (#69): the columns of the list and the values.
pub fn documents(conn: &Connection, ids: &[i64], path: &Path) -> Result<Written, ExportError> {
    let mut lines = vec![
        [
            "Name", "Art", "Tag", "Absender", "Nummer", "Betrag", "Zustand", "Eingang", "Datei",
        ]
        .map(str::to_owned)
        .to_vec(),
    ];
    let payments = crate::invoices::payments(conn, crate::days::local_today())?;
    for id in ids {
        let Some((name, kind, state, imported, original)): Option<(String, String, String, String, String)> = conn
            .query_row(
                "SELECT coalesce(name, original_name), kind, state, imported_at, original_name FROM documents WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )
            .optional()?
        else {
            continue;
        };
        let chosen = crate::checks::chosen(&crate::checks::values(conn, *id)?);
        let value = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let cents = value("gross")
            .or_else(|| value("netto"))
            .and_then(|cents| cents.parse::<i64>().ok());
        let state = match (
            state.as_str(),
            payments.get(id).and_then(|payment| payment.word()),
        ) {
            ("filed", Some(word)) => word.to_owned(),
            ("filed", None) => "bestätigt".to_owned(),
            ("waiting" | "held", _) => "prüfen".to_owned(),
            _ => "läuft".to_owned(),
        };
        lines.push(vec![
            name,
            kind_label(&kind).to_owned(),
            // The date the list shows (#120, #141): of an invoice, of a paper, of a statement's end, of a payslip's month.
            value("invoice_date")
                .or_else(|| value("date"))
                .or_else(|| value("period_to"))
                .or_else(|| value("period").map(|month| format!("{month}-01")))
                .map(|iso| day(&iso))
                .unwrap_or_default(),
            value("sender")
                .or_else(|| value("employer"))
                .unwrap_or_default(),
            value("invoice_number").unwrap_or_default(),
            cents.map(amount).unwrap_or_default(),
            state,
            day(&imported),
            original,
        ]);
    }
    write_table(path, &lines)
}

/// A booking as its row of the table reads it: day, account, party, other side, purpose, kind, cents, category.
type BookingLine = (
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    i64,
    Option<String>,
);

/// The bookings with these ids, in this order, as a table at `path` (#69): the columns of "Umsätze" and its detail.
pub fn bookings(conn: &Connection, ids: &[i64], path: &Path) -> Result<Written, ExportError> {
    let mut lines = vec![
        [
            "Tag",
            "Konto",
            "Partner",
            "Gegenseite",
            "Verwendungszweck",
            "Art",
            "Betrag",
            "Kategorie",
            "Beleg",
        ]
        .map(str::to_owned)
        .to_vec(),
    ];
    for id in ids {
        let row: Option<BookingLine> = conn
            .query_row(
                "SELECT b.day, a.name, p.name, b.other_side, b.purpose, b.kind, b.amount_cents, c.name
                 FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
                 LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) WHERE b.id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?)),
            )
            .optional()?;
        let Some((on, account, party, other, purpose, kind, cents, category)) = row else {
            continue;
        };
        let linked: Vec<String> = conn
            .prepare("SELECT coalesce(d.name, d.original_name) FROM links l JOIN documents d ON d.id = l.document_id WHERE l.booking_id = ?1 AND l.undone_at IS NULL ORDER BY l.id")?
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        lines.push(vec![
            day(&on),
            account,
            party.unwrap_or_default(),
            other.unwrap_or_default(),
            purpose,
            kind,
            amount(cents),
            category.unwrap_or_default(),
            linked.join(", "),
        ]);
    }
    write_table(path, &lines)
}

fn write_table(path: &Path, lines: &[Vec<String>]) -> Result<Written, ExportError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, table(lines))?;
    Ok(Written {
        table: path.to_owned(),
        files: 0,
        rows: u32::try_from(lines.len().saturating_sub(1)).unwrap_or(u32::MAX),
    })
}

#[cfg(test)]
mod tests;
