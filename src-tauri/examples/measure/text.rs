//! The readers that need no model: the text layer, the kind, the readers by code and the e-invoice.

use std::fs;
use std::path::{Path, PathBuf};

use finanzarchiv2_lib::pdf::Pdfium;
use finanzarchiv2_lib::readers::{self, Normalized};
use finanzarchiv2_lib::{documents, kinds};

use crate::open::{document_ids, input_of, open_read_only};
use crate::tally::{
    Tallies, count, count_fields, documents, fold, lines_of, reader_lines, text_of,
};

/// The fields of an invoice, as the readers and an e-invoice name them.
pub const INVOICE_FIELDS: [&str; 9] = [
    "sender",
    "invoice_number",
    "invoice_date",
    "net",
    "vat_rate",
    "vat",
    "gross",
    "due_date",
    "iban",
];
const PAYSLIP_FIELDS: [&str; 11] = [
    "employer",
    "period",
    "brutto",
    "lohnsteuer",
    "solidaritaetszuschlag",
    "kirchensteuer",
    "krankenversicherung",
    "rentenversicherung",
    "arbeitslosenversicherung",
    "pflegeversicherung",
    "netto",
];

/// The reader `text-layer`: a field counts as right when its printed value stands in the text PDFium reads.
pub fn measure_text_layer(pdfium: &Pdfium, corpus: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    for (pdf, truth) in documents(corpus) {
        let text = text_of(pdfium, &pdf);
        let kind = truth["kind"].as_str().unwrap_or("unknown");
        let layer = if truth["text_layer"].as_bool().unwrap_or(true) {
            ""
        } else {
            " (scan)"
        };
        let mut values: Vec<(String, String)> = truth["fields"]
            .as_object()
            .map(|fields| {
                fields
                    .iter()
                    .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(bookings) = truth["bookings"].as_array() {
            values.extend(bookings.iter().filter_map(|booking| {
                Some((
                    "booking".to_owned(),
                    booking["printed"].as_str()?.to_owned(),
                ))
            }));
        }
        for (field, value) in values {
            count(
                &mut tallies,
                format!("{kind}{layer}.{field}"),
                text.contains(&fold(&value)),
            );
        }
    }
    tallies
}

/// The reader `kind`: does code name the kind of each document right? A scan has no text, so "unknown" is right
/// for it.
pub fn measure_kind(pdfium: &Pdfium, corpus: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    for (pdf, truth) in documents(corpus) {
        let scan = !truth["text_layer"].as_bool().unwrap_or(true);
        let expected = if scan {
            "unknown"
        } else {
            truth["kind"].as_str().unwrap_or("unknown")
        };
        let lines = lines_of(pdfium, &pdf);
        let named = kinds::classify(lines.iter().map(String::as_str))
            .kind
            .code();
        count(
            &mut tallies,
            format!("kind.{expected}{}", if scan { " (scan)" } else { "" }),
            named == expected,
        );
    }
    tallies
}

/// How many documents of a copy of an archive's database code gives each kind. Counts only.
pub fn archive_kinds(database: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    let Ok(conn) = open_read_only(database) else {
        eprintln!("{} ließ sich nicht öffnen", database.display());
        return tallies;
    };
    for id in document_ids(&conn) {
        let lines = documents::lines_of(&conn, id).unwrap_or_default();
        let kind = kinds::classify(lines.iter().map(String::as_str))
            .kind
            .code();
        count(&mut tallies, format!("kind.{kind}"), true);
    }
    tallies
}

/// The reader `code`: every field of the documents with text, right when it equals the truth as printed.
pub fn measure_code(pdfium: &Pdfium, corpus: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    for (pdf, truth) in documents(corpus) {
        if !truth["text_layer"].as_bool().unwrap_or(true) {
            continue;
        }
        let kind = kinds::Kind::from_code(truth["kind"].as_str().unwrap_or("unknown"));
        let input = input_of(kind, reader_lines(pdfium, &pdf));
        let found: Vec<readers::Value> = readers::for_kind(kind)
            .iter()
            .flat_map(|reader| reader.read(&input))
            .collect();
        count_fields(&mut tallies, kind.code(), &truth, &found);
    }
    tallies
}

/// How many documents of each kind in a copy of an archive's database the code readers give each field. Counts
/// only.
pub fn archive_code(database: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    let Ok(conn) = open_read_only(database) else {
        return tallies;
    };
    for id in document_ids(&conn) {
        let lines = documents::lines_of(&conn, id).unwrap_or_default();
        let kind = kinds::classify(lines.iter().map(String::as_str)).kind;
        let kind_readers = readers::for_kind(kind);
        if kind_readers.is_empty() {
            continue;
        }
        let input = input_of(kind, readers::lines_of(&conn, id).unwrap_or_default());
        let found: Vec<readers::Value> = kind_readers
            .iter()
            .flat_map(|reader| reader.read(&input))
            .collect();
        count(&mut tallies, format!("{}.documents", kind.code()), true);
        let fields: &[&str] = if kind == kinds::Kind::Payslip {
            &PAYSLIP_FIELDS
        } else {
            &INVOICE_FIELDS
        };
        for &field in fields {
            count(
                &mut tallies,
                format!("{}.{field} found", kind.code()),
                found.iter().any(|value| value.field == field),
            );
        }
    }
    tallies
}

/// A value of the e-invoice in the form the truth file prints it.
fn e_invoice_as_truth(value: &readers::Value) -> String {
    match &value.value {
        Normalized::Cents(cents) => cents.to_string().trim_end_matches(" €").to_owned(),
        Normalized::Date(date) => date.strftime("%d.%m.%Y").to_string(),
        Normalized::Percent(rate) => rate.to_string(),
        Normalized::Text(text) => fold(text),
    }
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The reader `e-invoice`: every field of the invoices that carry an XML, right when it equals the truth. The other
/// invoices are not counted, they have nothing for this reader.
pub fn measure_e_invoice(pdfium: &Pdfium, corpus: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    for (pdf, truth) in documents(corpus) {
        if !truth["e_invoice"].as_bool().unwrap_or(false) {
            continue;
        }
        let found = fs::read(&pdf)
            .ok()
            .and_then(|bytes| readers::e_invoice::attachment(pdfium, &bytes))
            .map(|attachment| readers::e_invoice::read_xml(&attachment.xml).values)
            .unwrap_or_default();
        let Some(fields) = truth["fields"].as_object() else {
            continue;
        };
        for (field, expected) in fields {
            let Some(expected) = expected.as_str() else {
                continue;
            };
            count(
                &mut tallies,
                format!("invoice.{field}"),
                found.iter().any(|value| {
                    value.field == *field
                        && compact(&e_invoice_as_truth(value)) == compact(&fold(expected))
                }),
            );
        }
    }
    tallies
}

/// How many PDFs below a folder carry an XML, how many of those are a readable e-invoice, and how often each field
/// was found. Counts only, for a copy of the owner's files.
pub fn files_e_invoice(pdfium: &Pdfium, dir: &Path) -> Tallies {
    let mut paths = Vec::new();
    pdfs_below(dir, &mut paths);
    let mut tallies = Tallies::new();
    for path in paths {
        let attachment = fs::read(&path)
            .ok()
            .and_then(|bytes| readers::e_invoice::attachment(pdfium, &bytes));
        count(&mut tallies, "pdf.with xml", attachment.is_some());
        let Some(attachment) = attachment else {
            continue;
        };
        let read = readers::e_invoice::read_xml(&attachment.xml);
        count(&mut tallies, "xml.readable", read.problem.is_none());
        for field in INVOICE_FIELDS {
            count(
                &mut tallies,
                format!("xml.{field} found"),
                read.values.iter().any(|value| value.field == field),
            );
        }
    }
    tallies
}

fn pdfs_below(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            pdfs_below(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        {
            found.push(path);
        }
    }
}
