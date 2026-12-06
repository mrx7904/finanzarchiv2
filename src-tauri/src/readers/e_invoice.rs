//! The e-invoice reader: the values of a ZUGFeRD, Factur-X or XRechnung invoice from
//! the Cross Industry Invoice XML its PDF carries. They are what the sender's system wrote, so they
//! count as exact (knowledge/decision-reading.md).

use std::path::Path;

use jiff::civil::Date;
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use rusqlite::{Connection, OptionalExtension, params};

use super::{Input, Normalized, Reader, Value};
use crate::money::Cents;

/// The namespace of the root `CrossIndustryInvoice` of UN/CEFACT, used by ZUGFeRD 2, Factur-X and the
/// CII syntax of XRechnung (knowledge/decision-reading.md). ZUGFeRD 1 used another one and is not read.
pub const CII: &str = "urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100";
/// An attachment larger than this is no invoice of a person and is not read.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// The names of the XML in the PDF, the more specific first. Any other `.xml` attachment comes after.
const KNOWN_NAMES: &[&str] = &[
    "factur-x.xml",
    "zugferd-invoice.xml",
    "xrechnung.xml",
    "zugferd_invoice.xml",
];

const ROOT: &str = "CrossIndustryInvoice";
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// Why the XML of an e-invoice gave no values. German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unreadable {
    #[error("Die E-Rechnung ist größer als 5 MB und wird nicht gelesen.")]
    TooLarge,
    #[error("Die E-Rechnung ist nicht in UTF-8 geschrieben.")]
    NotUtf8,
    #[error("Die XML der E-Rechnung ist beschädigt ({0}).")]
    Broken(String),
    #[error(
        "Die angehängte XML ist keine Cross Industry Invoice (ZUGFeRD 2, Factur-X, XRechnung)."
    )]
    NotCii,
    #[error("Die E-Rechnung ist in {0}, Beträge werden nur in Euro gelesen.")]
    Currency(String),
}

/// What the XML gave: the values and, when something was left out or nothing could be read, why.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub values: Vec<Value>,
    pub problem: Option<Unreadable>,
}

#[derive(Clone, Copy)]
enum Form {
    Text,
    Date,
    Amount,
    Percent,
    Iban,
}

const HEAD: &[&str] = &["SupplyChainTradeTransaction"];
const SETTLEMENT: &[&str] = &[
    "SupplyChainTradeTransaction",
    "ApplicableHeaderTradeSettlement",
];
const SUMMATION: &[&str] = &[
    "SupplyChainTradeTransaction",
    "ApplicableHeaderTradeSettlement",
    "SpecifiedTradeSettlementHeaderMonetarySummation",
];

/// A field with the path of its element below the root: the part it shares with others, then its own.
struct Field {
    name: &'static str,
    base: &'static [&'static str],
    rest: &'static [&'static str],
    form: Form,
}

const FIELDS: &[Field] = &[
    Field {
        name: "invoice_number",
        base: &[],
        rest: &["ExchangedDocument", "ID"],
        form: Form::Text,
    },
    Field {
        name: "invoice_date",
        base: &[],
        rest: &["ExchangedDocument", "IssueDateTime", "DateTimeString"],
        form: Form::Date,
    },
    Field {
        name: "sender",
        base: HEAD,
        rest: &["ApplicableHeaderTradeAgreement", "SellerTradeParty", "Name"],
        form: Form::Text,
    },
    Field {
        name: "due_date",
        base: SETTLEMENT,
        rest: &[
            "SpecifiedTradePaymentTerms",
            "DueDateDateTime",
            "DateTimeString",
        ],
        form: Form::Date,
    },
    Field {
        name: "net",
        base: SUMMATION,
        rest: &["TaxBasisTotalAmount"],
        form: Form::Amount,
    },
    Field {
        name: "vat",
        base: SUMMATION,
        rest: &["TaxTotalAmount"],
        form: Form::Amount,
    },
    Field {
        name: "gross",
        base: SUMMATION,
        rest: &["GrandTotalAmount"],
        form: Form::Amount,
    },
    Field {
        name: "vat_rate",
        base: SETTLEMENT,
        rest: &["ApplicableTradeTax", "RateApplicablePercent"],
        form: Form::Percent,
    },
    Field {
        name: "iban",
        base: SETTLEMENT,
        rest: &[
            "SpecifiedTradeSettlementPaymentMeans",
            "PayeePartyCreditorFinancialAccount",
            "IBANID",
        ],
        form: Form::Iban,
    },
];

/// One element with text, as found: its path below the root, its text and the attributes a field needs.
struct Found {
    path: Vec<String>,
    text: String,
    currency: Option<String>,
    format: Option<String>,
}

pub fn read_xml(bytes: &[u8]) -> Read {
    let found = match text_of(bytes).and_then(elements) {
        Ok(found) => found,
        Err(problem) => {
            return Read {
                values: Vec::new(),
                problem: Some(problem),
            };
        }
    };
    let currency = found
        .iter()
        .find(|element| matches(&element.path, SETTLEMENT, &["InvoiceCurrencyCode"]))
        .map(|element| element.text.clone());
    let in_euro = currency.as_deref().is_none_or(|code| code == "EUR");
    let values = FIELDS
        .iter()
        .filter_map(|field| {
            let element = element_of(&found, field, currency.as_deref())?;
            let normalized = normalized(element, field.form, in_euro)?;
            Some(Value::in_element(
                field.name,
                element.text.clone(),
                normalized,
                element.path.join("/"),
            ))
        })
        .collect();
    Read {
        values,
        problem: (!in_euro).then(|| Unreadable::Currency(currency.unwrap_or_default())),
    }
}

fn text_of(bytes: &[u8]) -> Result<&str, Unreadable> {
    if bytes.len() > MAX_BYTES {
        return Err(Unreadable::TooLarge);
    }
    let bytes = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
    std::str::from_utf8(bytes).map_err(|_| Unreadable::NotUtf8)
}

/// The element a field is read from, among those at its path.
fn element_of<'a>(found: &'a [Found], field: &Field, currency: Option<&str>) -> Option<&'a Found> {
    let mut candidates = found
        .iter()
        .filter(|element| matches(&element.path, field.base, field.rest));
    match field.form {
        // The total tax may stand twice, once in the currency of the tax. The invoice's counts.
        Form::Amount => candidates.find(|element| {
            element
                .currency
                .as_deref()
                .is_none_or(|code| currency.is_none_or(|own| own == code))
        }),
        // With several rates the document has no one rate.
        Form::Percent => {
            let only = candidates.next();
            candidates.next().is_none().then_some(only).flatten()
        }
        _ => candidates.next(),
    }
}

fn normalized(element: &Found, form: Form, in_euro: bool) -> Option<Normalized> {
    match form {
        Form::Text => Some(Normalized::Text(element.text.clone())),
        Form::Date => date_102(&element.text, element.format.as_deref()).map(Normalized::Date),
        Form::Amount if in_euro => Cents::parse_decimal(&element.text).map(Normalized::Cents),
        Form::Amount => None,
        Form::Percent => whole_percent(&element.text).map(Normalized::Percent),
        Form::Iban => super::parse::iban_is_valid(&element.text).then(|| {
            Normalized::Text(
                element
                    .text
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect(),
            )
        }),
    }
}

fn matches(path: &[String], base: &[&str], rest: &[&str]) -> bool {
    path.len() == base.len() + rest.len()
        && path
            .iter()
            .zip(base.iter().chain(rest))
            .all(|(have, want)| have == want)
}

/// Every element with text below a `CrossIndustryInvoice` root.
fn elements(xml: &str) -> Result<Vec<Found>, Unreadable> {
    let mut reader = NsReader::from_str(xml);
    let mut walk = Walk::default();
    loop {
        let (namespace, event) = reader
            .read_resolved_event()
            .map_err(|error| Unreadable::Broken(error.to_string()))?;
        match event {
            Event::Start(start) if !walk.rooted => walk.open_root(&namespace, &start)?,
            Event::Start(start) => walk.open(&start),
            Event::Text(chunk) => walk.text.push_str(&chunk.xml10_content()),
            Event::CData(chunk) => walk.text.push_str(&chunk.xml10_content()),
            Event::GeneralRef(reference) => walk.text.extend(character_of(&reference)),
            Event::End(_) => walk.close(),
            Event::Empty(_) if !walk.rooted => return Err(Unreadable::NotCii),
            Event::Eof => break,
            _ => {}
        }
    }
    if walk.rooted {
        Ok(walk.found)
    } else {
        Err(Unreadable::NotCii)
    }
}

/// The attributes of an open element that a field needs.
#[derive(Default)]
struct Attributes {
    currency: Option<String>,
    format: Option<String>,
}

/// Where the reading of the XML stands: the path of the open elements below the root, their attributes with those
/// of the root first, the text since the last tag and what was found.
#[derive(Default)]
struct Walk {
    rooted: bool,
    path: Vec<String>,
    open: Vec<Attributes>,
    text: String,
    found: Vec<Found>,
}

impl Walk {
    fn open_root(
        &mut self,
        namespace: &ResolveResult,
        start: &quick_xml::events::BytesStart,
    ) -> Result<(), Unreadable> {
        let is_cii = matches!(namespace, ResolveResult::Bound(ns) if ns.as_ref() == CII);
        if start.local_name().as_ref() != ROOT || !is_cii {
            return Err(Unreadable::NotCii);
        }
        self.rooted = true;
        self.open.push(Attributes::default());
        Ok(())
    }

    fn open(&mut self, start: &quick_xml::events::BytesStart) {
        self.path.push(start.local_name().as_ref().to_owned());
        self.open.push(Attributes {
            currency: attribute(start, "currencyID"),
            format: attribute(start, "format"),
        });
        self.text.clear();
    }

    fn close(&mut self) {
        let attributes = self.open.pop().unwrap_or_default();
        if !self.text.trim().is_empty() {
            self.found.push(Found {
                path: self.path.clone(),
                text: self.text.trim().to_owned(),
                currency: attributes.currency,
                format: attributes.format,
            });
        }
        self.text.clear();
        self.path.pop();
    }
}

fn attribute(start: &quick_xml::events::BytesStart, name: &str) -> Option<String> {
    start
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.local_name().as_ref() == name)
        .and_then(|attribute| {
            attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|value| value.into_owned())
        })
}

/// The character of a reference: one by its number, or one of the five names of XML.
fn character_of(reference: &quick_xml::events::BytesRef) -> Option<char> {
    match reference.resolve_char_ref() {
        Ok(Some(c)) => Some(c),
        _ => match reference.as_ref() {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        },
    }
}

/// A date of the form `102` (`YYYYMMDD`), the form EN 16931 asks for.
fn date_102(text: &str, format: Option<&str>) -> Option<Date> {
    if format.is_some_and(|format| format != "102") || text.len() != 8 || !text.is_ascii() {
        return None;
    }
    let year: i16 = text[..4].parse().ok()?;
    let month: i8 = text[4..6].parse().ok()?;
    let day: i8 = text[6..].parse().ok()?;
    Date::new(year, month, day).ok()
}

/// A whole percent: "19", "19.00". A rate such as 5.5 % is left to the other readers.
fn whole_percent(text: &str) -> Option<u32> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    (!whole.is_empty() && fraction.bytes().all(|b| b == b'0'))
        .then(|| whole.parse().ok())
        .flatten()
}

pub struct EInvoice;

impl Reader for EInvoice {
    fn name(&self) -> String {
        format!("e-invoice:{}", super::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        input
            .e_invoice
            .as_deref()
            .map(|xml| read_xml(xml).values)
            .unwrap_or_default()
    }
}

/// An XML a PDF carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// In lower case.
    pub name: String,
    pub xml: Vec<u8>,
}

/// The XML attachment of a PDF that may be its e-invoice: a known name first, then any `.xml`.
pub fn attachment(pdfium: &crate::pdf::Pdfium, bytes: &[u8]) -> Option<Attachment> {
    let document = pdfium.load_pdf_from_byte_slice(bytes, None).ok()?;
    let attachments = document.attachments();
    let named: Vec<_> = attachments
        .iter()
        .map(|attachment| (attachment.name().to_lowercase(), attachment))
        .filter(|(name, _)| name.ends_with(".xml"))
        .collect();
    let (name, chosen) = named
        .iter()
        .find(|(name, _)| KNOWN_NAMES.contains(&name.as_str()))
        .or_else(|| named.first())?;
    if chosen.len() > MAX_BYTES {
        return None;
    }
    Some(Attachment {
        name: name.clone(),
        xml: chosen.save_to_bytes().ok()?,
    })
}

/// Stores the attachment the stage `text` found, or that there is none, so it is looked for once.
pub fn save_attachment(
    conn: &Connection,
    document: i64,
    found: Option<&Attachment>,
) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM e_invoices WHERE document_id = ?1", [document])?;
    if let Some(found) = found {
        conn.execute(
            "INSERT INTO e_invoices (document_id, name, xml) VALUES (?1, ?2, ?3)",
            params![document, found.name, found.xml],
        )?;
    }
    conn.execute(
        "UPDATE documents SET attachments_read = 1 WHERE id = ?1",
        [document],
    )?;
    Ok(())
}

pub fn attachment_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<Vec<u8>>> {
    conn.query_row(
        "SELECT xml FROM e_invoices WHERE document_id = ?1",
        [document],
        |row| row.get(0),
    )
    .optional()
}

/// Looks for the attachment of every PDF that was stored without the stage `text` looking for it.
/// Returns how many PDFs were looked at.
pub fn extract_missing(
    conn: &Connection,
    root: &Path,
    pdfium: &crate::pdf::Pdfium,
) -> rusqlite::Result<usize> {
    let documents: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE attachments_read = 0 AND file_type = 'pdf' AND text_state IS NOT NULL")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.unchecked_transaction()?;
    for id in &documents {
        let found = crate::documents::stored_of(&tx, root, *id)?
            .and_then(|(path, _)| std::fs::read(path).ok())
            .and_then(|bytes| attachment(pdfium, &bytes));
        save_attachment(&tx, *id, found.as_ref())?;
    }
    tx.commit()?;
    Ok(documents.len())
}

#[cfg(test)]
mod tests;
