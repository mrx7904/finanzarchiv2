//! Readers turn the text of a document into values with their source. Code, the
//! e-invoice XML, the local model and the page image are readers side by side, measured alike
//! (knowledge/decision-reading.md).

pub mod e_invoice;
mod head;
pub mod image;
pub mod invoice;
pub mod means;
pub mod mend;
pub mod model;
pub mod name;
pub mod paper;
pub mod parse;
pub mod paypal;
pub mod payslip;
mod run;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, params};

use crate::money::Cents;

pub(crate) use head::{
    could_be_a_name, head_line, mail_head, mail_sender, names_in, recipient_lines,
};
pub use run::{E_INVOICE_CHECK, for_kind, known_names, own_names, read_document, read_outdated};

/// Raised when a reader reads differently, so older documents are read again at the next start.
pub const READERS_VERSION: i64 = 19;

/// A line of a page with its place, as the stage `text` stored it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub page: u32,
    pub text: String,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

/// What a reader gets: the kind, the lines of every page, top to bottom, the XML of an e-invoice
/// when the PDF carries one, and the names of the parties the archive knows, the employers of the
/// payslips first, for the sender of a paper.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub kind: crate::kinds::Kind,
    pub lines: Vec<Line>,
    pub e_invoice: Option<Vec<u8>>,
    pub known: Vec<String>,
    /// The owner's names, as the moves between own accounts print them: a line with one of them and
    /// the address below it are the recipient's, never the sender's.
    pub own: Vec<String>,
}

/// A value in its normalized form. Amounts are cents, dates are dates, the rest is text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Normalized {
    Cents(Cents),
    Date(Date),
    Percent(u32),
    Text(String),
}

impl Normalized {
    /// The form stored in `field_values.value`.
    pub fn stored(&self) -> String {
        match self {
            Self::Cents(cents) => cents.value().to_string(),
            Self::Date(date) => date.to_string(),
            Self::Percent(percent) => percent.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

/// One value a reader found, as printed and normalized, with the line it stands on or the XML
/// element it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub field: &'static str,
    pub printed: String,
    pub value: Normalized,
    pub line: Option<Line>,
    pub element: Option<String>,
    /// The page a value was read from as an image, when it has no line.
    pub page: Option<u32>,
}

impl Value {
    /// A value from an element of the XML of an e-invoice, named by its path below the root.
    pub fn in_element(
        field: &'static str,
        printed: impl Into<String>,
        value: Normalized,
        element: impl Into<String>,
    ) -> Self {
        Self {
            field,
            printed: printed.into(),
            value,
            line: None,
            element: Some(element.into()),
            page: None,
        }
    }

    /// A text that is stored as it is printed.
    pub fn text_on(field: &'static str, text: impl Into<String>, line: &Line) -> Self {
        let text = text.into();
        Self::on(field, text.clone(), Normalized::Text(text), line)
    }

    /// The amount of a value that is one.
    pub fn cents(&self) -> Option<Cents> {
        match self.value {
            Normalized::Cents(cents) => Some(cents),
            _ => None,
        }
    }

    pub fn on(
        field: &'static str,
        printed: impl Into<String>,
        value: Normalized,
        line: &Line,
    ) -> Self {
        Self {
            field,
            printed: printed.into(),
            value,
            line: Some(line.clone()),
            element: None,
            page: None,
        }
    }
}

pub trait Reader {
    /// The name stored with each value, for example `code:1`.
    fn name(&self) -> String;
    fn read(&self, input: &Input) -> Vec<Value>;
}

/// The lines of a document with their boxes, page after page.
pub fn lines_of(conn: &Connection, document: i64) -> rusqlite::Result<Vec<Line>> {
    let mut statement = conn.prepare(
        "SELECT page, text, left, bottom, right, top FROM page_lines WHERE document_id = ?1 ORDER BY page, line",
    )?;
    let lines = statement.query_map([document], |row| {
        Ok(Line {
            page: row.get(0)?,
            text: row.get(1)?,
            left: row.get(2)?,
            bottom: row.get(3)?,
            right: row.get(4)?,
            top: row.get(5)?,
        })
    })?;
    let mut lines: Vec<Line> = lines.collect::<rusqlite::Result<_>>()?;
    // A text layer split inside its words is read mended, one that set letters twice once.
    let texts: Vec<String> = mend::mended(lines.iter().map(|line| line.text.clone()).collect());
    for (line, text) in lines.iter_mut().zip(texts) {
        line.text = text;
    }
    // A date the text layer split is read as the one day it can be for the day the document
    // arrived, so code and the model read the same date.
    if lines.iter().any(|line| crate::dates::has_split(&line.text))
        && let Some(arrived) = crate::dates::mail_day(conn, document)?
    {
        for line in &mut lines {
            line.text = crate::dates::mend_split(&line.text, arrived);
        }
    }
    Ok(lines)
}

/// What one reader read of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadBy {
    pub reader: String,
    pub values: Vec<Value>,
}

/// Replaces what the given readers read of a document, in any of their versions (`code:1` goes when
/// `code:2` reads). Values of other readers, the owner's above all, stay.
pub fn save(
    conn: &Connection,
    document: i64,
    read: &[ReadBy],
    now: Timestamp,
) -> rusqlite::Result<()> {
    for ReadBy { reader, .. } in read {
        conn.execute(
            "DELETE FROM field_values WHERE document_id = ?1 AND (reader = ?2 OR reader LIKE ?3)",
            params![document, reader, format!("{}:%", family(reader))],
        )?;
    }
    let mut insert = conn.prepare(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, element, read_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;
    let values = read
        .iter()
        .flat_map(|by| by.values.iter().map(|value| (&by.reader, value)));
    for (reader, value) in values {
        let line = value.line.as_ref();
        insert.execute(params![
            document,
            value.field,
            value.printed,
            value.value.stored(),
            reader,
            line.map(|l| l.page).or(value.page),
            line.map(|l| l.left),
            line.map(|l| l.bottom),
            line.map(|l| l.right),
            line.map(|l| l.top),
            value.element,
            now.to_string()
        ])?;
    }
    Ok(())
}

/// The name of a reader without its version: `code` of `code:2`.
fn family(reader: &str) -> &str {
    reader.split_once(':').map_or(reader, |(family, _)| family)
}

#[cfg(test)]
mod tests;
