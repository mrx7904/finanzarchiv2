//! The code reader of invoices: values from their labelled lines, as printed.

mod amounts;
mod item;
mod order;
mod sender;

use super::parse::{after_label, first_date, has_label, iban};
use super::{Input, Line, Normalized, Reader, Value};
use crate::kinds::SPACED_INVOICE_TITLE;

pub(crate) use amounts::names_gross;
pub use order::{ORDER_DATE, order_date, order_number};

/// Labels of each field, the stronger first. Lower case, compared with the lowered line.
const NUMBER: &[&str] = &[
    "rechnungsnummer",
    "rechnungsnr",
    "rechnung nr",
    "rechnungs-nr",
    "invoice number",
    "invoice no",
    SPACED_INVOICE_TITLE,
];
/// "Datum" comes last and only at the start of a word, so the "Geburtsdatum" of a dental invoice
/// is never read as its date.
const DATE: &[&str] = &[
    "rechnungsdatum",
    "rechnung vom",
    "datum der rechnung",
    "belegdatum",
    "invoice date",
    "date of issue",
    "date paid",
    "datum",
    "buchungsdatum",
];
const DUE: &[&str] = &[
    "zahlbar bis",
    "fällig am",
    "fällig bis",
    "zahlungsziel",
    "due date",
    "zahlbar am",
];
/// How many lines below a label that stands alone its date is looked for.
const DATE_LINES_BELOW: usize = 3;

pub struct InvoiceCode;

impl Reader for InvoiceCode {
    fn name(&self) -> String {
        format!("code:{}", super::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        let lines = &input.lines;
        // A till receipt's table of taxes gives net, tax and gross at once.
        let (net, tax, table_gross) = match amounts::tax_table(lines) {
            Some([net, vat, gross]) => (Some(net), vec![vat], Some(gross)),
            None => (amounts::net(lines), amounts::vat(lines), None),
        };
        let tax_cents = tax
            .iter()
            .find(|value| value.field == "vat")
            .and_then(Value::cents);
        let gross = amounts::gross(lines, tax_cents).or(table_gross);
        let mut values: Vec<Value> = [
            invoice_number(lines),
            date_on(lines, DATE, "invoice_date").or_else(|| date_above_title(lines)),
            date_on(lines, DUE, "due_date"),
            net,
            gross,
            iban_of(lines),
            sender::sender(lines, &input.own),
            order_number(lines),
            // The day of the order: a card is charged then, before the invoice is written.
            order_date(lines),
            item::item(lines),
            // How it says it was paid, and whether it is a credit note: by its words, never by the model.
            super::means::paid_with(lines),
            super::means::credit_note(lines),
        ]
        .into_iter()
        .flatten()
        .collect();
        values.extend(tax);
        values
    }
}

/// The date of the line with the label, else, when the label stands alone there, of the next line
/// or of a date alone on one of the lines below: a table of two columns breaks
/// "Rechnungsdatum /Lieferdatum 05 Oktober 2026" after its first word, a head of a letter
/// puts "Datum" over a column whose date stands two lines further down.
pub(super) fn date_on(lines: &[Line], labels: &[&str], field: &'static str) -> Option<Value> {
    labels.iter().find_map(|label| {
        lines.iter().enumerate().find_map(|(at, line)| {
            if !has_label(&line.text.to_lowercase(), label) {
                return None;
            }
            let on = |line: &Line| {
                first_date(&line.text)
                    .map(|(printed, date)| Value::on(field, printed, Normalized::Date(date), line))
            };
            on(line).or_else(|| {
                let alone = line.text.trim().to_lowercase().trim_end_matches(':').trim() == *label;
                if !alone {
                    return None;
                }
                let below: Vec<&Line> = lines[at + 1..]
                    .iter()
                    .take(DATE_LINES_BELOW)
                    .filter(|next| next.page == line.page)
                    .collect();
                below.first().and_then(|next| on(next)).or_else(|| {
                    below.iter().find_map(|next| {
                        // A symbol a PDF set before the date ("\u{f02e} 02.03.2026") is no part of it.
                        let text = next.text.trim_matches(|c: char| !c.is_alphanumeric());
                        first_date(text)
                            .filter(|(printed, _)| printed.len() == text.len())
                            .and_then(|_| on(next))
                    })
                })
            })
        })
    })
}

/// The date of a letter: alone on the line above the title that is spaced letter by letter.
fn date_above_title(lines: &[Line]) -> Option<Value> {
    lines.windows(2).find_map(|pair| {
        let [above, title] = pair else { return None };
        if above.page != title.page || !title.text.to_lowercase().starts_with(SPACED_INVOICE_TITLE)
        {
            return None;
        }
        first_date(&above.text)
            .filter(|(printed, _)| printed.len() == above.text.trim().len())
            .map(|(printed, date)| {
                Value::on("invoice_date", printed, Normalized::Date(date), above)
            })
    })
}

fn invoice_number(lines: &[Line]) -> Option<Value> {
    NUMBER.iter().find_map(|label| {
        lines.iter().find_map(|line| {
            let rest = after_label(&line.text, label)?;
            let token = rest.split_whitespace().next()?.trim_end_matches([',', ';']);
            token
                .chars()
                .any(|c| c.is_ascii_digit())
                .then(|| Value::text_on("invoice_number", token, line))
        })
    })
}

fn iban_of(lines: &[Line]) -> Option<Value> {
    lines.iter().find_map(|line| {
        let found = iban(&line.text)?;
        let compact: String = found.chars().filter(|c| !c.is_whitespace()).collect();
        Some(Value::on("iban", found, Normalized::Text(compact), line))
    })
}

#[cfg(test)]
mod means_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod tests;
