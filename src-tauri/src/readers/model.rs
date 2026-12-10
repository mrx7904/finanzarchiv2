//! The model reader: the local model reads the fields code left empty. It copies each
//! value as printed and names its line, code checks that the value stands there and parses it. The
//! model is never asked how sure it is (knowledge/decision-reading.md).

use serde_json::{Value as Json, json};

use super::parse::{first_date, iban_is_valid, loose_amount, month_of};
use super::{Line, Normalized, Value};
use crate::kinds::Kind;
use crate::ollama::{LocalModel, ModelError, Question};

mod settings;

pub use settings::{
    CHAT_MODEL_SETTING, LARGE_MEMORY_BYTES, LARGE_MODEL, MODEL_SETTING, SMALL_MODEL,
    WITHOUT_SETTING, chat_configured, chat_own, choose, choose_chat, configured, default_for,
    default_model, set_without_model, without_model,
};

/// The form of a field, which decides how code parses what the model copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Text,
    /// The name of a sender or an employer, cleaned as the one code reads.
    Name,
    /// A number such as an invoice number: text with a digit, so a copied label is none.
    Number,
    Date,
    Amount,
    Percent,
    Iban,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    pub name: &'static str,
    /// In German, for the model.
    pub meaning: &'static str,
    pub form: Form,
}

const fn field(name: &'static str, meaning: &'static str, form: Form) -> Field {
    Field {
        name,
        meaning,
        form,
    }
}

const INVOICE_FIELDS: &[Field] = &[
    field(
        "sender",
        "Name des Absenders, der die Rechnung stellt",
        Form::Name,
    ),
    field("invoice_number", "Rechnungsnummer", Form::Number),
    field("invoice_date", "Rechnungsdatum", Form::Date),
    field("due_date", "Fälligkeitsdatum, zahlbar bis", Form::Date),
    field("net", "Nettobetrag, Summe ohne Umsatzsteuer", Form::Amount),
    field("vat_rate", "Umsatzsteuersatz in Prozent", Form::Percent),
    field("vat", "Betrag der Umsatzsteuer", Form::Amount),
    field(
        "gross",
        "Bruttobetrag, der zu zahlende Gesamtbetrag",
        Form::Amount,
    ),
    field("iban", "IBAN des Empfängers der Zahlung", Form::Iban),
];

const PAYSLIP_FIELDS: &[Field] = &[
    field("employer", "Name des Arbeitgebers", Form::Name),
    field("period", "Abrechnungsmonat", Form::Month),
    field("brutto", "Gesamtbrutto", Form::Amount),
    field("lohnsteuer", "abgezogene Lohnsteuer", Form::Amount),
    field(
        "solidaritaetszuschlag",
        "abgezogener Solidaritätszuschlag",
        Form::Amount,
    ),
    field("kirchensteuer", "abgezogene Kirchensteuer", Form::Amount),
    field(
        "krankenversicherung",
        "Arbeitnehmeranteil Krankenversicherung",
        Form::Amount,
    ),
    field(
        "rentenversicherung",
        "Arbeitnehmeranteil Rentenversicherung",
        Form::Amount,
    ),
    field(
        "arbeitslosenversicherung",
        "Arbeitnehmeranteil Arbeitslosenversicherung",
        Form::Amount,
    ),
    field(
        "pflegeversicherung",
        "Arbeitnehmeranteil Pflegeversicherung",
        Form::Amount,
    ),
    field(
        "netto",
        "Gesetzliches Netto vor Abzügen und Erstattungen nach dem Netto",
        Form::Amount,
    ),
    field(
        "auszahlung",
        "Auszahlungsbetrag oder Überweisungsbetrag",
        Form::Amount,
    ),
];

/// A kind without fields is not given to the model.
pub fn fields_of(kind: Kind) -> &'static [Field] {
    match kind {
        Kind::Invoice | Kind::Receipt => INVOICE_FIELDS,
        Kind::Payslip => PAYSLIP_FIELDS,
        _ => &[],
    }
}

/// At most this many lines go to the model, the head of a long document.
pub const MAX_LINES: usize = 400;
/// A number has fewer words than this, a line of words is none.
const NUMBER_WORDS: usize = 3;
const MIN_WORD_LETTERS: usize = 2;

pub(crate) const SYSTEM_TEXT: &str = "Du liest Werte aus dem Text eines Dokuments. Kopiere jeden Wert genau so, \
wie er im Text steht, Zeichen für Zeichen, Beträge mit Punkt und Komma wie gedruckt, Daten wie gedruckt. \
Gib zu jedem Wert die Nummer der Zeile an, in der er steht. Steht ein Wert nicht im Text, gib einen leeren \
Text und die Zeile 0 an. Rechne nichts aus, ergänze nichts und erfinde nichts.";

/// A value the model gave that code did not take, with the German reason. An empty `field` is a finding of the
/// whole answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub field: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Read {
    pub values: Vec<Value>,
    pub findings: Vec<Finding>,
}

/// The check under which a value the model gave and code dropped is kept, with its reason.
pub const MODEL_CHECK: &str = "model:source";

impl Read {
    /// Stores it as `model:<name>`, in place of what any model read before, and its findings as failed checks.
    pub fn save(
        &self,
        conn: &rusqlite::Connection,
        document: i64,
        model: &str,
        now: jiff::Timestamp,
    ) -> rusqlite::Result<()> {
        let read = ByModel {
            reader: format!("model:{model}"),
            check: MODEL_CHECK,
            values: &self.values,
            findings: &self.findings,
        };
        read.save(conn, document, now)
    }
}

/// What a model read from the text or from the image, as it is stored.
pub(crate) struct ByModel<'a> {
    pub reader: String,
    pub check: &'static str,
    pub values: &'a [Value],
    pub findings: &'a [Finding],
}

impl ByModel<'_> {
    pub(crate) fn save(
        self,
        conn: &rusqlite::Connection,
        document: i64,
        now: jiff::Timestamp,
    ) -> rusqlite::Result<()> {
        let read = super::ReadBy {
            reader: self.reader,
            values: self.values.to_vec(),
        };
        super::save(conn, document, std::slice::from_ref(&read), now)?;
        conn.execute(
            "DELETE FROM field_checks WHERE document_id = ?1 AND check_id = ?2",
            rusqlite::params![document, self.check],
        )?;
        for finding in self.findings {
            conn.execute(
                "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                rusqlite::params![
                    document,
                    (!finding.field.is_empty()).then_some(finding.field),
                    self.check,
                    finding.detail,
                    now.to_string()
                ],
            )?;
        }
        Ok(())
    }
}

/// Asks the model for the given fields of a document and takes its answer.
pub fn ask(
    model: &dyn LocalModel,
    kind: Kind,
    fields: &[Field],
    lines: &[Line],
) -> Result<Read, ModelError> {
    if fields.is_empty() || lines.is_empty() {
        return Ok(Read::default());
    }
    let schema = schema(fields);
    let prompt = prompt(kind, fields, lines);
    let answer = model.ask(&Question {
        system: SYSTEM_TEXT,
        prompt: &prompt,
        schema: &schema,
        images: &[],
    })?;
    take(&answer, fields, lines)
}

/// The JSON schema of the answer: per field the value as printed and its line.
pub fn schema(fields: &[Field]) -> Json {
    let properties: serde_json::Map<String, Json> = fields
        .iter()
        .map(|field| {
            (
                field.name.to_owned(),
                json!({
                    "type": "object",
                    "properties": { "printed": { "type": "string" }, "line": { "type": "integer" } },
                    "required": ["printed", "line"],
                }),
            )
        })
        .collect();
    let required: Vec<&str> = fields.iter().map(|field| field.name).collect();
    json!({ "type": "object", "properties": properties, "required": required })
}

pub fn prompt(kind: Kind, fields: &[Field], lines: &[Line]) -> String {
    let mut text = format!("Art des Dokuments: {}\n\nFelder:\n", kind.word());
    for field in fields {
        text.push_str(&format!("- {}: {}\n", field.name, field.meaning));
    }
    text.push_str("\nText, eine Zeile je Nummer:\n");
    for (index, line) in lines.iter().take(MAX_LINES).enumerate() {
        text.push_str(&format!("{}: {}\n", index + 1, line.text));
    }
    text
}

/// Takes what the model answered: a value only when it stands in the line the model named and
/// code can parse it. Everything else becomes a finding.
pub fn take(answer: &str, fields: &[Field], lines: &[Line]) -> Result<Read, ModelError> {
    let answer: Json =
        serde_json::from_str(answer).map_err(|error| ModelError::BadAnswer(error.to_string()))?;
    let mut read = Read::default();
    let shown = &lines[..lines.len().min(MAX_LINES)];
    for field in fields {
        match taken(&answer[field.name], field, shown) {
            Some(Ok(value)) => read.values.push(value),
            Some(Err(detail)) => read.findings.push(Finding {
                field: field.name,
                detail,
            }),
            None => {}
        }
    }
    drop_one_amount_as_net_and_tax(&mut read);
    drop_the_gross_as_net(&mut read);
    Ok(read)
}

/// One field of the answer: its value, or in German why it is none. `None` where the model found nothing.
fn taken(entry: &Json, field: &Field, shown: &[Line]) -> Option<Result<Value, String>> {
    let printed = entry["printed"].as_str().unwrap_or("").trim();
    // The model answers the line 0 for a value that does not stand in the text.
    let named = entry["line"].as_u64().unwrap_or(0);
    if printed.is_empty() || named == 0 {
        return None;
    }
    let Some(line) = usize::try_from(named)
        .ok()
        .and_then(|number| shown.get(number.checked_sub(1)?))
    else {
        return Some(Err(format!(
            "Das Modell nannte Zeile {named}, die es nicht gibt."
        )));
    };
    // A small model copies the number the question set before the line ("173: …").
    let copied = printed
        .strip_prefix(&format!("{named}:"))
        .map_or(printed, str::trim_start);
    if copied.is_empty() {
        return None;
    }
    if !fold(&line.text).contains(&fold(copied)) {
        return Some(Err(format!(
            "„{copied}“ steht nicht in Zeile {named}, das Modell hat es nicht abgeschrieben."
        )));
    }
    Some(match normalize(field.form, copied) {
        Some((parsed, value)) => Ok(Value::on(field.name, parsed, value, line)),
        None => Err(format!(
            "„{copied}“ lässt sich nicht als Wert dieses Feldes lesen."
        )),
    })
}

/// A small model gives the net and the tax as one amount of one line: neither is read. A net equal to the tax, on
/// any line, is the gross read twice.
fn drop_one_amount_as_net_and_tax(read: &mut Read) {
    if let (Some(net), Some(vat)) = (value_of(&read.values, "net"), value_of(&read.values, "vat"))
        && net == vat
    {
        read.values
            .retain(|value| !matches!(value.field, "net" | "vat"));
        read.findings.push(Finding {
            field: "vat",
            detail: "Das Modell gab Netto und Steuer als denselben Betrag an.".into(),
        });
    }
}

/// A net equal to the gross beside a tax is the gross read as the net.
fn drop_the_gross_as_net(read: &mut Read) {
    if let (Some(net), Some(gross), Some(vat)) = (
        value_of(&read.values, "net"),
        value_of(&read.values, "gross"),
        value_of(&read.values, "vat"),
    ) && net == gross
        && vat != Normalized::Cents(crate::money::Cents::ZERO)
    {
        read.values.retain(|value| value.field != "net");
        read.findings.push(Finding {
            field: "net",
            detail: "Das Modell gab den Bruttobetrag als Netto an.".into(),
        });
    }
}

fn value_of(values: &[Value], field: &str) -> Option<Normalized> {
    values
        .iter()
        .find(|value| value.field == field)
        .map(|value| value.value.clone())
}

/// A text as it is compared: one space between its words, in lower case.
fn fold(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// What the model copied as printed and as the value code reads from it, in the form of the field.
pub(crate) fn normalize(form: Form, printed: &str) -> Option<(String, Normalized)> {
    match form {
        Form::Text => Some((printed.to_owned(), Normalized::Text(printed.to_owned()))),
        Form::Name => {
            let name = super::name::clean(printed);
            Some((name.clone(), Normalized::Text(name)))
        }
        // A number is no line of words and never a masked account: the model gave a refund's
        // "Beispielbank eG Musterstadt ••1234" as its number.
        Form::Number => (printed.chars().any(|c| c.is_ascii_digit())
            && !printed.contains('•')
            && printed
                .split_whitespace()
                .filter(|word| {
                    word.chars().filter(|c| c.is_alphabetic()).count() >= MIN_WORD_LETTERS
                })
                .count()
                < NUMBER_WORDS)
            .then(|| (printed.to_owned(), Normalized::Text(printed.to_owned()))),
        Form::Date => first_date(printed).map(|(printed, date)| (printed, Normalized::Date(date))),
        Form::Amount => {
            loose_amount(printed).map(|(printed, cents)| (printed, Normalized::Cents(cents)))
        }
        Form::Percent => {
            let number = printed.trim().trim_end_matches('%').trim();
            let (whole, fraction) = number.split_once(',').unwrap_or((number, ""));
            let rate: u32 = whole.parse().ok()?;
            fraction
                .bytes()
                .all(|b| b == b'0')
                .then(|| (printed.to_owned(), Normalized::Percent(rate)))
        }
        Form::Iban => iban_is_valid(printed).then(|| {
            (
                printed.to_owned(),
                Normalized::Text(printed.chars().filter(|c| !c.is_whitespace()).collect()),
            )
        }),
        Form::Month => month_of(printed).map(|(printed, year, month)| {
            (printed, Normalized::Text(format!("{year:04}-{month:02}")))
        }),
    }
}

/// Drops the numbers of a model that code refuses, so a document read again is not named by them. Returns how many.
pub fn drop_refused_numbers(conn: &rusqlite::Connection, document: i64) -> rusqlite::Result<usize> {
    let numbers: Vec<&str> = Kind::ALL
        .into_iter()
        .flat_map(fields_of)
        .filter(|field| field.form == Form::Number)
        .map(|field| field.name)
        .collect();
    let read: Vec<(i64, String, String)> = conn
        .prepare("SELECT id, field, printed FROM field_values WHERE document_id = ?1 AND reader LIKE 'model:%'")?
        .query_map([document], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut dropped = 0;
    for (id, field, printed) in read {
        if numbers.contains(&field.as_str()) && normalize(Form::Number, &printed).is_none() {
            dropped += conn.execute("DELETE FROM field_values WHERE id = ?1", [id])?;
        }
    }
    Ok(dropped)
}

#[cfg(test)]
pub(crate) mod tests;
