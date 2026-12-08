//! Taking a list and the documents of a tax year out of the archive. Everything goes to a folder or a file the owner
//! picked, nothing is sent anywhere, and the archive is only read: originals are copied, never moved.
//!
//! The table is a CSV for Excel and Numbers on a German system (`knowledge/decision-taxes.md`, "Export"): UTF-8 with
//! a byte order mark, so umlauts open right in Excel; the semicolon as separator, as Excel expects it where the comma
//! is the decimal sign; amounts as `-1234,56` without a thousands sign; days as `31.12.2026`; lines end in CRLF; a
//! field with a separator, a quote or a line break stands in quotes, a quote doubled.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::checks::{self, Seen};
use crate::taxes::{self, Entry, On, Section};

const TAX_COLUMNS: [&str; 8] = [
    "Abschnitt",
    "ELSTER",
    "Tag",
    "Partner oder Absender",
    "Brutto",
    "Zählt",
    "Hinweise",
    "Datei",
];

const DOCUMENT_COLUMNS: [&str; 9] = [
    "Name", "Art", "Tag", "Absender", "Nummer", "Betrag", "Zustand", "Eingang", "Datei",
];

const BOOKING_COLUMNS: [&str; 9] = [
    "Tag",
    "Konto",
    "Partner",
    "Gegenseite",
    "Verwendungszweck",
    "Art",
    "Betrag",
    "Kategorie",
    "Beleg",
];

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("Der Ordner ist nicht leer.")]
    NotEmpty,
    #[error("Die Datei ließ sich nicht schreiben.")]
    Write(#[from] std::io::Error),
    #[error("Datenbank")]
    Database(#[from] rusqlite::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub table: PathBuf,
    /// The originals copied beside it.
    pub files: u32,
    /// The rows of the table, sums and notice left out.
    pub rows: u32,
}

/// The folder a tax year goes into, and whether one that is not empty is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub folder: PathBuf,
    not_empty: NotEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotEmpty {
    Refused,
    Taken,
}

impl Target {
    /// The owner picked the folder: one that holds files is refused, so the owner can be asked.
    pub fn empty_only(folder: PathBuf) -> Self {
        Self {
            folder,
            not_empty: NotEmpty::Refused,
        }
    }

    /// The owner said yes to the folder that holds files.
    pub fn even_if_not_empty(folder: PathBuf) -> Self {
        Self {
            folder,
            not_empty: NotEmpty::Taken,
        }
    }
}

/// The tax year into the folder of `target`: one table with every entry and the sums per section, and a copy of every
/// document of the year in a folder per section.
pub fn tax_year(
    conn: &Connection,
    root: &Path,
    year: i32,
    target: &Target,
) -> Result<Written, ExportError> {
    let folder = target.folder.as_path();
    if target.not_empty == NotEmpty::Refused && !is_empty(folder)? {
        return Err(ExportError::NotEmpty);
    }
    let found = taxes::year(conn, year)?;
    fs::create_dir_all(folder)?;
    let mut lines = vec![
        vec![taxes::CHECK_NOTICE.to_owned()],
        TAX_COLUMNS.map(str::to_owned).to_vec(),
    ];
    let mut copies = Copies {
        conn,
        root,
        into: folder,
        taken: HashSet::new(),
        count: 0,
    };
    let mut rows = 0;
    for section in &found.sections {
        for entry in &section.entries {
            lines.push(copies.line_of(section, entry)?);
            rows += 1;
        }
        lines.push(sum_line(
            format!("Summe {}", section.category.label),
            section.category.elster,
            section.counted,
        ));
    }
    for (label, cents) in [
        ("Entfernungspauschale", found.entfernungspauschale),
        ("Homeoffice-Pauschale", found.homeoffice),
        ("Werbungskosten zusammen", Some(found.werbungskosten)),
    ] {
        if let Some(cents) = cents {
            lines.push(sum_line(label.to_owned(), "", cents));
        }
    }
    let table_path = folder.join(format!("Steuern {year}.csv"));
    fs::write(&table_path, table(&lines))?;
    Ok(Written {
        table: table_path,
        files: copies.count,
        rows,
    })
}

/// The documents the window lists, in its order, as a table at `path`: the columns of the list and the values.
pub fn documents(conn: &Connection, ids: &[i64], path: &Path) -> Result<Written, ExportError> {
    let mut lines = vec![DOCUMENT_COLUMNS.map(str::to_owned).to_vec()];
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
        let chosen = checks::chosen_of(conn, *id)?;
        let value = |name: &str| chosen.get(name).map(|seen| seen.value.clone());
        // An amount that is no number of cents is written as no amount.
        let cents = value("gross")
            .or_else(|| value("netto"))
            .and_then(|cents| cents.parse::<i64>().ok());
        let shown_state = crate::marks::of_document(
            crate::documents::DocumentState::from_code(&state),
            payments.get(id),
        )
        .label
        .to_owned();
        lines.push(vec![
            name,
            kind_label(&kind).to_owned(),
            // The date the list shows: of an invoice, of a paper, of a statement's end, of a payslip's month.
            value("invoice_date")
                .or_else(|| value("date"))
                .or_else(|| value("period_to"))
                .or_else(|| value("period").map(|month| format!("{month}-01")))
                .map(|iso| day(&iso))
                .unwrap_or_default(),
            sender_in(&chosen).unwrap_or_default(),
            value("invoice_number").unwrap_or_default(),
            cents.map(amount).unwrap_or_default(),
            shown_state,
            day(&imported),
            original,
        ]);
    }
    write_table(path, &lines)
}

/// The bookings with these ids, in this order, as a table at `path`: the columns of "Umsätze" and its detail.
pub fn bookings(conn: &Connection, ids: &[i64], path: &Path) -> Result<Written, ExportError> {
    let mut lines = vec![BOOKING_COLUMNS.map(str::to_owned).to_vec()];
    for id in ids {
        let Some(booking) = booking_row(conn, *id)? else {
            continue;
        };
        let linked: Vec<String> = conn
            .prepare("SELECT coalesce(d.name, d.original_name) FROM links l JOIN documents d ON d.id = l.document_id WHERE l.booking_id = ?1 AND l.undone_at IS NULL ORDER BY l.id")?
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        lines.push(vec![
            day(&booking.day),
            booking.account,
            booking.party.unwrap_or_default(),
            booking.other_side.unwrap_or_default(),
            booking.purpose,
            booking.kind,
            amount(booking.cents),
            booking.category.unwrap_or_default(),
            linked.join(", "),
        ]);
    }
    write_table(path, &lines)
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
        .and_then(|text| text.parse::<jiff::civil::Date>().ok())
    {
        Some(date) => crate::days::german(date),
        None => iso.to_owned(),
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

/// A folder that is not there holds nothing either.
pub fn is_empty(folder: &Path) -> std::io::Result<bool> {
    if !folder.exists() {
        return Ok(true);
    }
    Ok(fs::read_dir(folder)?.next().is_none())
}

fn field(text: &str) -> String {
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// The names Windows keeps for its devices, with any extension: a file cannot carry them.
const DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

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
    let stem = trimmed.split('.').next().unwrap_or_default().trim_end();
    if trimmed.is_empty() {
        "Dokument".to_owned()
    } else if DEVICES.contains(&stem.to_uppercase().as_str()) {
        format!("_{trimmed}")
    } else {
        trimmed
    }
}

/// A row that holds a sum: its label, and the sum in the column of what counts.
fn sum_line(label: String, elster: &str, cents: i64) -> Vec<String> {
    vec![
        label,
        elster.to_owned(),
        String::new(),
        String::new(),
        String::new(),
        amount(cents),
    ]
}

/// The originals of a tax year on their way into its folder.
struct Copies<'a> {
    conn: &'a Connection,
    root: &'a Path,
    into: &'a Path,
    /// The names this export gave, so a second document of a name is numbered.
    taken: HashSet<PathBuf>,
    count: u32,
}

impl Copies<'_> {
    fn line_of(&mut self, section: &Section, entry: &Entry) -> Result<Vec<String>, ExportError> {
        let (who, file) = match entry.on {
            On::Document(id) => {
                let who = match sender(self.conn, id)? {
                    Some(sender) => sender,
                    None => document_name(self.conn, id)?,
                };
                let section_folder = self.into.join(safe(section.category.label));
                (who, self.copy_original(id, &section_folder)?)
            }
            On::Booking(id) => (party_of_booking(self.conn, id)?, None),
        };
        if file.is_some() {
            self.count += 1;
        }
        let notes: Vec<&str> = entry.notes.iter().map(|note| note.text()).collect();
        Ok(vec![
            section.category.label.to_owned(),
            section.category.elster.to_owned(),
            day(&entry.day.to_string()),
            who,
            amount(entry.gross),
            amount(entry.counted),
            notes.join(", "),
            file.as_deref()
                .and_then(|file| file.strip_prefix(self.into).ok())
                .map(|file| file.display().to_string())
                .unwrap_or_default(),
        ])
    }

    /// Copies an original under `folder`, named after the document, a second of the same name numbered. Never moves
    /// it. None for a document whose original is not there.
    fn copy_original(&mut self, id: i64, folder: &Path) -> Result<Option<PathBuf>, ExportError> {
        let Some((source, file_type)) = crate::documents::stored_of(self.conn, self.root, id)?
        else {
            return Ok(None);
        };
        if !source.exists() {
            return Ok(None);
        }
        let extension = match file_type {
            crate::documents::FileType::Mail => "txt",
            other => other.code(),
        };
        let base = safe(&document_name(self.conn, id)?);
        fs::create_dir_all(folder)?;
        let mut target = folder.join(format!("{base}.{extension}"));
        let mut number = 2;
        while self.taken.contains(&target) || target.exists() {
            target = folder.join(format!("{base} ({number}).{extension}"));
            number += 1;
        }
        fs::copy(&source, &target)?;
        self.taken.insert(target.clone());
        Ok(Some(target))
    }
}

fn document_name(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
        [id],
        |row| row.get(0),
    )
}

fn sender(conn: &Connection, id: i64) -> rusqlite::Result<Option<String>> {
    Ok(sender_in(&checks::chosen_of(conn, id)?))
}

/// The sender of a document, or its employer, as the checks chose it.
fn sender_in(chosen: &BTreeMap<String, Seen>) -> Option<String> {
    chosen
        .get("sender")
        .or_else(|| chosen.get("employer"))
        .map(|seen| seen.value.clone())
}

/// The party of a booking, else its other side. Empty for a booking that is gone, as the cell of the table is.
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

fn kind_label(kind: &str) -> &'static str {
    match crate::kinds::Kind::from_code(kind) {
        crate::kinds::Kind::Unknown => "Art offen",
        known => known.label(),
    }
}

struct BookingRow {
    day: String,
    account: String,
    party: Option<String>,
    other_side: Option<String>,
    purpose: String,
    kind: String,
    cents: i64,
    category: Option<String>,
}

fn booking_row(conn: &Connection, id: i64) -> rusqlite::Result<Option<BookingRow>> {
    conn.query_row(
        "SELECT b.day, a.name, p.name, b.other_side, b.purpose, b.kind, b.amount_cents, c.name
                 FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
                 LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) WHERE b.id = ?1",
        [id],
        |row| {
            Ok(BookingRow {
                day: row.get(0)?,
                account: row.get(1)?,
                party: row.get(2)?,
                other_side: row.get(3)?,
                purpose: row.get(4)?,
                kind: row.get(5)?,
                cents: row.get(6)?,
                category: row.get(7)?,
            })
        },
    )
    .optional()
}

fn write_table(path: &Path, lines: &[Vec<String>]) -> Result<Written, ExportError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, table(lines))?;
    Ok(Written {
        table: path.to_owned(),
        files: 0,
        // A count too large for its type is the largest.
        rows: u32::try_from(lines.len().saturating_sub(1)).unwrap_or(u32::MAX),
    })
}

#[cfg(test)]
mod tests;
