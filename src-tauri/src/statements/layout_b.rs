//! Layout B: a CSV export of a bank, cells split by ";". Above the table, lines of key and value:
//! "Umsatzanzeige", "IBAN", "Kontoname", "Bank", "Zeitraum" ("dd.mm.yyyy - dd.mm.yyyy") and "Saldo".
//! The table is headed "Buchung;…;Saldo;Währung;Betrag;Währung" and lists the bookings newest first,
//! each with the balance after it. Named by its layout, never by a bank.

use jiff::civil::Date;

use super::{Booking, Statement};
use crate::money::Cents;
use crate::readers::Line;

const NAME: &str = "B";

/// The bytes as text: UTF-8 (a BOM dropped), else Windows-1252, which a bank's export may be in.
pub fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    // The 32 places where Windows-1252 differs from Latin-1, the rest map one to one.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|&byte| match byte {
            0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
            _ => char::from(byte),
        })
        .collect()
}

/// The cells of a line, each trimmed. A cell may stand in quotes ("a;b"), with doubled quotes inside it.
pub fn cells(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            // A quote opens a quoted cell only at its start, inside a plain cell it is a character.
            '"' if cell.is_empty() => quoted = true,
            ';' if !quoted => cells.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    cells.push(cell);
    cells
        .into_iter()
        .map(|cell| cell.trim().to_owned())
        .collect()
}

fn is_table_head(cells: &[String]) -> bool {
    cells.first().is_some_and(|cell| cell == "Buchung")
        && cells.iter().any(|cell| cell == "Saldo")
        && cells.iter().any(|cell| cell == "Betrag")
}

/// Whether a text is a statement of layout B: its first line, an IBAN and the head of the table.
pub fn looks_like(text: &str) -> bool {
    begins_as_an_export(text.lines().next())
        && text.lines().any(|line| line.starts_with("IBAN;"))
        && text.lines().any(|line| is_table_head(&cells(line)))
}

fn begins_as_an_export(first_line: Option<&str>) -> bool {
    first_line.is_some_and(|first| first.starts_with("Umsatzanzeige"))
}

fn date(text: &str) -> Option<Date> {
    let mut parts = text.trim().split('.');
    let day = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let year = parts.next()?.parse().ok()?;
    Date::new(year, month, day).ok()
}

fn amount(text: &str) -> Option<Cents> {
    Cents::parse_de(text.trim()).ok()
}

/// The head of an export and its bookings as the file lists them: what the window shows as a table and what
/// `read` makes a statement of, so the file is parsed in one place.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// "Kontoname" of the head, when the export names one.
    pub account_name: Option<String>,
    pub iban: String,
    pub bank: Option<String>,
    /// "Zeitraum", its first and its last day.
    pub from: Date,
    pub to: Date,
    /// "Saldo" of the head.
    pub closing: Cents,
    /// Newest first as the file lists them.
    pub rows: Vec<TableRow>,
}

/// A booking of the table with the balance the file prints after it.
#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub booking: Booking,
    pub balance_after: Cents,
}

/// Reads the head and the table of layout B from its lines, one CSV line each. `None` when it is none.
pub fn table(lines: &[Line]) -> Option<Table> {
    if !begins_as_an_export(lines.first().map(|line| line.text.as_str())) {
        return None;
    }
    let value = |key: &str| {
        lines.iter().find_map(|line| {
            let cells = cells(&line.text);
            (cells.first().map(String::as_str) == Some(key))
                .then(|| cells.get(1).cloned())
                .flatten()
        })
    };
    let iban = value("IBAN")?.replace(' ', "");
    let (from, to) = {
        let period = value("Zeitraum")?;
        let (from, to) = period.split_once('-')?;
        (date(from)?, date(to)?)
    };
    let closing = amount(&value("Saldo")?)?;
    Some(Table {
        account_name: value("Kontoname").filter(|name| !name.is_empty()),
        iban,
        bank: value("Bank"),
        from,
        to,
        closing,
        rows: rows(lines)?,
    })
}

/// Where the cells of a row stand, by the head of the table.
struct Columns {
    count: usize,
    balance: usize,
    amount: usize,
    other_side: Option<usize>,
    kind: Option<usize>,
    purpose: Option<usize>,
}

impl Columns {
    fn of(head: &[String]) -> Option<Self> {
        let column = |name: &str| head.iter().position(|cell| cell == name);
        Some(Self {
            count: head.len(),
            balance: column("Saldo")?,
            amount: column("Betrag")?,
            other_side: column("Auftraggeber/Empfänger"),
            kind: column("Buchungstext"),
            purpose: column("Verwendungszweck"),
        })
    }
}

/// The rows under the head of the table. A line with too few cells or without a day is none.
/// `None` when the amount or the balance of a row cannot be read.
fn rows(lines: &[Line]) -> Option<Vec<TableRow>> {
    let head_at = lines
        .iter()
        .position(|line| is_table_head(&cells(&line.text)))?;
    let columns = Columns::of(&cells(&lines[head_at].text))?;
    let mut rows: Vec<TableRow> = Vec::new();
    for line in &lines[head_at + 1..] {
        let row = cells(&line.text);
        if row.len() < columns.count {
            continue;
        }
        let Some(day) = date(&row[0]) else { continue };
        // A column the export does not have is an empty cell.
        let cell = |index: Option<usize>| {
            index
                .and_then(|index| row.get(index))
                .cloned()
                .unwrap_or_default()
        };
        rows.push(TableRow {
            booking: Booking {
                day,
                value_day: row.get(1).and_then(|cell| date(cell)),
                amount: amount(&row[columns.amount])?,
                kind: cell(columns.kind),
                other_side: Some(cell(columns.other_side)).filter(|other| !other.is_empty()),
                purpose: Some(cell(columns.purpose))
                    .filter(|purpose| purpose != "-")
                    .unwrap_or_default(),
                line: line.clone(),
            },
            balance_after: amount(&row[columns.balance])?,
        });
    }
    Some(rows)
}

/// Reads a statement of layout B from its lines, one CSV line each. `None` when it is none.
pub fn read(lines: &[Line]) -> Option<Statement> {
    let Table {
        iban,
        bank,
        from,
        to,
        closing,
        rows: newest_first,
        ..
    } = table(lines)?;
    let oldest = newest_first.last();
    let before_the_oldest = match oldest {
        Some(row) => row.balance_after.checked_sub(row.booking.amount)?,
        None => closing,
    };
    let bookings: Vec<Booking> = newest_first
        .into_iter()
        .rev()
        .map(|row| row.booking)
        .collect();
    Some(Statement {
        layout: NAME,
        bank,
        iban,
        number: None,
        opening_day: from.yesterday().ok()?,
        closing_day: to,
        opening: before_the_oldest,
        closing,
        bookings,
    })
}

/// The lines of a CSV file for the archive: one per line of the file, top to bottom, each a box of height one.
pub fn lines_of(text: &str) -> Vec<crate::pages::Line> {
    text.lines()
        .enumerate()
        .map(|(index, line)| {
            let top = -(index as f32);
            crate::pages::Line {
                text: line.to_owned(),
                left: 0.0,
                bottom: top - 1.0,
                right: 0.0,
                top,
            }
        })
        .collect()
}
