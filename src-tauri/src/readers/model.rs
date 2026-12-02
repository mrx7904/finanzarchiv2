//! The model reader (FA-19, #14): the local model reads the fields code left empty. It copies each
//! value as printed and names its line, code checks that the value stands there and parses it. The
//! model is never asked how sure it is (lesson of 1.0, knowledge/decision-reading.md).

use serde_json::{Value as Json, json};

use super::parse::{first_date, iban_is_valid, loose_amount, month_of};
use super::{Line, Normalized, Value};
use crate::kinds::Kind;
use crate::ollama::{LocalModel, ModelError, Question};

/// The form of a field, which decides how code parses what the model copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Text,
    /// The name of a sender or an employer, cleaned as the one code reads (#110).
    Name,
    /// A number such as an invoice number: text with a digit, so a copied label is none (#103).
    Number,
    Date,
    Amount,
    Percent,
    Iban,
    Month,
}

/// A field the model may read: its name, what it means in German for the model, and its form.
pub type Field = (&'static str, &'static str, Form);

const INVOICE: &[Field] = &[
    (
        "sender",
        "Name des Absenders, der die Rechnung stellt",
        Form::Name,
    ),
    ("invoice_number", "Rechnungsnummer", Form::Number),
    ("invoice_date", "Rechnungsdatum", Form::Date),
    ("due_date", "Fälligkeitsdatum, zahlbar bis", Form::Date),
    ("net", "Nettobetrag, Summe ohne Umsatzsteuer", Form::Amount),
    ("vat_rate", "Umsatzsteuersatz in Prozent", Form::Percent),
    ("vat", "Betrag der Umsatzsteuer", Form::Amount),
    (
        "gross",
        "Bruttobetrag, der zu zahlende Gesamtbetrag",
        Form::Amount,
    ),
    ("iban", "IBAN des Empfängers der Zahlung", Form::Iban),
];

const PAYSLIP: &[Field] = &[
    ("employer", "Name des Arbeitgebers", Form::Name),
    ("period", "Abrechnungsmonat", Form::Month),
    ("brutto", "Gesamtbrutto", Form::Amount),
    ("lohnsteuer", "abgezogene Lohnsteuer", Form::Amount),
    (
        "solidaritaetszuschlag",
        "abgezogener Solidaritätszuschlag",
        Form::Amount,
    ),
    ("kirchensteuer", "abgezogene Kirchensteuer", Form::Amount),
    (
        "krankenversicherung",
        "Arbeitnehmeranteil Krankenversicherung",
        Form::Amount,
    ),
    (
        "rentenversicherung",
        "Arbeitnehmeranteil Rentenversicherung",
        Form::Amount,
    ),
    (
        "arbeitslosenversicherung",
        "Arbeitnehmeranteil Arbeitslosenversicherung",
        Form::Amount,
    ),
    (
        "pflegeversicherung",
        "Arbeitnehmeranteil Pflegeversicherung",
        Form::Amount,
    ),
    (
        "netto",
        "Gesetzliches Netto vor Abzügen und Erstattungen nach dem Netto",
        Form::Amount,
    ),
    (
        "auszahlung",
        "Auszahlungsbetrag oder Überweisungsbetrag",
        Form::Amount,
    ),
];

/// The fields of a kind. A kind without fields is not given to the model.
pub fn fields_of(kind: Kind) -> &'static [Field] {
    match kind {
        Kind::Invoice | Kind::Receipt => INVOICE,
        Kind::Payslip => PAYSLIP,
        _ => &[],
    }
}

pub const MODEL_SETTING: &str = "model.name";
/// The model that reads when the owner chose none on a computer with `LARGE_MEMORY` or more, measured on a graphics
/// card of 16 GB (knowledge/decision-model.md).
pub const LARGE_MODEL: &str = "gemma4:12b-it-qat";
/// The model below that, measured on a Mac with 8 GB on 2026-12-01: every field of the corpus right (#76).
pub const SMALL_MODEL: &str = "gemma4:e2b-it-qat";
/// From this memory in all the larger model fits beside the system and the app. A computer of 16 GB reports a little
/// less than 16, so the line lies at 14.
pub const LARGE_MEMORY: u64 = 14 * 1024 * 1024 * 1024;

/// The measured model that fits a computer with this much memory; a memory that cannot be read takes the smaller one.
pub fn default_for(memory: Option<u64>) -> &'static str {
    if memory.is_some_and(|bytes| bytes >= LARGE_MEMORY) {
        LARGE_MODEL
    } else {
        SMALL_MODEL
    }
}

/// The default of this computer, its memory read once. A model the owner chose (#67) always counts over it.
pub fn default_model() -> &'static str {
    static DEFAULT: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    DEFAULT.get_or_init(|| {
        let memory = sysinfo::System::new_with_specifics(
            sysinfo::RefreshKind::nothing()
                .with_memory(sysinfo::MemoryRefreshKind::nothing().with_ram()),
        )
        .ok()
        .map(|system| system.total_memory())
        .filter(|bytes| *bytes > 0);
        default_for(memory)
    })
}

/// The model the owner set, else the default.
pub fn configured(conn: &rusqlite::Connection) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [MODEL_SETTING],
        |row| row.get::<_, String>(0),
    )
    .ok()
    .filter(|name| !name.trim().is_empty())
    .unwrap_or_else(|| default_model().to_owned())
}

/// The owner's choice of the model (#67), empty for the default. Kept in the archive, so it holds over a restart.
pub fn choose(conn: &rusqlite::Connection, name: &str) -> rusqlite::Result<()> {
    let name = name.trim();
    if name.is_empty() || name == default_model() {
        conn.execute("DELETE FROM settings WHERE key = ?1", [MODEL_SETTING])?;
    } else {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [MODEL_SETTING, name],
        )?;
    }
    Ok(())
}

/// "Ohne Modell lesen" (#76), off until the owner switches it on.
pub const WITHOUT_SETTING: &str = "intake.without_model";

/// Whether documents go on without the model.
pub fn without_model(conn: &rusqlite::Connection) -> bool {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [WITHOUT_SETTING],
        |row| row.get::<_, String>(0),
    )
    .is_ok_and(|value| value == "1")
}

/// Switches "Ohne Modell lesen".
pub fn set_without_model(conn: &rusqlite::Connection, on: bool) -> rusqlite::Result<()> {
    if on {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [WITHOUT_SETTING],
        )?;
    } else {
        conn.execute("DELETE FROM settings WHERE key = ?1", [WITHOUT_SETTING])?;
    }
    Ok(())
}

/// At most this many lines go to the model, the head of a long document.
pub const MAX_LINES: usize = 400;

pub(crate) const SYSTEM_TEXT: &str = "Du liest Werte aus dem Text eines Dokuments. Kopiere jeden Wert genau so, \
wie er im Text steht, Zeichen für Zeichen, Beträge mit Punkt und Komma wie gedruckt, Daten wie gedruckt. \
Gib zu jedem Wert die Nummer der Zeile an, in der er steht. Steht ein Wert nicht im Text, gib einen leeren \
Text und die Zeile 0 an. Rechne nichts aus, ergänze nichts und erfinde nichts.";

/// A value the model gave that code did not take, with the German reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub field: &'static str,
    pub detail: String,
}

/// What the model read: the values code took and the findings of those it dropped.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Read {
    pub values: Vec<Value>,
    pub findings: Vec<Finding>,
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Other => "Dokument",
        other => other.label(),
    }
}

/// The JSON schema of the answer: per field the value as printed and its line.
pub fn schema(fields: &[Field]) -> Json {
    let properties: serde_json::Map<String, Json> = fields
        .iter()
        .map(|(name, _, _)| {
            (
                (*name).to_owned(),
                json!({
                    "type": "object",
                    "properties": { "printed": { "type": "string" }, "line": { "type": "integer" } },
                    "required": ["printed", "line"],
                }),
            )
        })
        .collect();
    let required: Vec<&str> = fields.iter().map(|(name, _, _)| *name).collect();
    json!({ "type": "object", "properties": properties, "required": required })
}

/// The question: the kind, the fields with their meaning and the numbered lines.
pub fn prompt(kind: Kind, fields: &[Field], lines: &[Line]) -> String {
    let mut text = format!("Art des Dokuments: {}\n\nFelder:\n", kind_label(kind));
    for (name, meaning, _) in fields {
        text.push_str(&format!("- {name}: {meaning}\n"));
    }
    text.push_str("\nText, eine Zeile je Nummer:\n");
    for (index, line) in lines.iter().take(MAX_LINES).enumerate() {
        text.push_str(&format!("{}: {}\n", index + 1, line.text));
    }
    text
}

fn fold(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The value code reads from what the model copied, in the form of the field.
pub(crate) fn normalize(form: Form, printed: &str) -> Option<(String, Normalized)> {
    match form {
        Form::Text => Some((printed.to_owned(), Normalized::Text(printed.to_owned()))),
        Form::Name => {
            let name = super::name::clean(printed);
            Some((name.clone(), Normalized::Text(name)))
        }
        // A number is no line of words and never a masked account: the model gave a refund's
        // "Beispielbank eG Musterstadt ••1234" as its number (#154).
        Form::Number => (printed.chars().any(|c| c.is_ascii_digit())
            && !printed.contains('•')
            && printed
                .split_whitespace()
                .filter(|word| word.chars().filter(|c| c.is_alphabetic()).count() >= 2)
                .count()
                < 3)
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

/// The value a read gives a field, if any.
fn amount_of(values: &[Value], field: &str) -> Option<Normalized> {
    values
        .iter()
        .find(|value| value.field == field)
        .map(|value| value.value.clone())
}

/// Takes what the model answered: a value only when it stands in the line the model named and
/// code can parse it. Everything else becomes a finding.
pub fn take(answer: &str, fields: &[Field], lines: &[Line]) -> Result<Read, ModelError> {
    let answer: Json =
        serde_json::from_str(answer).map_err(|error| ModelError::BadAnswer(error.to_string()))?;
    let mut read = Read::default();
    let shown = lines.len().min(MAX_LINES);
    for &(field, _, form) in fields {
        let entry = &answer[field];
        let printed = entry["printed"].as_str().unwrap_or("").trim();
        let number = entry["line"].as_u64().unwrap_or(0);
        if printed.is_empty() || number == 0 {
            continue;
        }
        let finding = |detail: String| Finding { field, detail };
        let Some(line) = usize::try_from(number)
            .ok()
            .filter(|number| *number <= shown)
            .and_then(|number| lines.get(number - 1))
        else {
            read.findings.push(finding(format!(
                "Das Modell nannte Zeile {number}, die es nicht gibt."
            )));
            continue;
        };
        // A small model copies the number the question set before the line ("173: …", #152).
        let printed = printed
            .strip_prefix(&format!("{number}:"))
            .map_or(printed, str::trim_start);
        if printed.is_empty() {
            continue;
        }
        if !fold(&line.text).contains(&fold(printed)) {
            read.findings.push(finding(format!(
                "„{printed}“ steht nicht in Zeile {number}, das Modell hat es nicht abgeschrieben."
            )));
            continue;
        }
        match normalize(form, printed) {
            Some((printed, value)) => read.values.push(Value::on(field, printed, value, line)),
            None => read.findings.push(finding(format!(
                "„{printed}“ lässt sich nicht als Wert dieses Feldes lesen."
            ))),
        }
    }
    // A small model gives the net and the tax as one amount of one line: neither is read (#100).
    // A net equal to the tax, on any line, is the gross read twice (#113: also over two lines).
    if let (Some(net), Some(vat)) = (
        amount_of(&read.values, "net"),
        amount_of(&read.values, "vat"),
    ) && net == vat
    {
        read.values
            .retain(|value| !matches!(value.field, "net" | "vat"));
        read.findings.push(Finding {
            field: "vat",
            detail: "Das Modell gab Netto und Steuer als denselben Betrag an.".into(),
        });
    }
    // A net equal to the gross beside a tax is the gross read as the net (#113).
    if let (Some(net), Some(gross), Some(vat)) = (
        amount_of(&read.values, "net"),
        amount_of(&read.values, "gross"),
        amount_of(&read.values, "vat"),
    ) && net == gross
        && vat != Normalized::Cents(crate::money::Cents::ZERO)
    {
        read.values.retain(|value| value.field != "net");
        read.findings.push(Finding {
            field: "net",
            detail: "Das Modell gab den Bruttobetrag als Netto an.".into(),
        });
    }
    Ok(read)
}

/// Drops the numbers a model gave before that code refuses now (#154), so a document read again
/// is not named by them. Returns how many.
pub fn drop_refused_numbers(conn: &rusqlite::Connection, document: i64) -> rusqlite::Result<usize> {
    let numbers: Vec<&str> = Kind::ALL
        .into_iter()
        .flat_map(fields_of)
        .filter(|(_, _, form)| *form == Form::Number)
        .map(|(name, _, _)| *name)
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

/// The check under which a value the model gave and code dropped is kept, with its reason.
pub const MODEL_CHECK: &str = "model:source";

/// Stores what the model read as `model:<name>`, in place of what any model read before, and its
/// findings as failed checks.
pub fn save(
    conn: &rusqlite::Connection,
    document: i64,
    model: &str,
    read: &Read,
    now: jiff::Timestamp,
) -> rusqlite::Result<()> {
    let reader = format!("model:{model}");
    let values: Vec<(String, Value)> = read
        .values
        .iter()
        .map(|value| (reader.clone(), value.clone()))
        .collect();
    super::save(conn, document, std::slice::from_ref(&reader), &values, now)?;
    conn.execute(
        "DELETE FROM field_checks WHERE document_id = ?1 AND check_id = ?2",
        rusqlite::params![document, MODEL_CHECK],
    )?;
    for finding in &read.findings {
        conn.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            rusqlite::params![
                document,
                (!finding.field.is_empty()).then_some(finding.field),
                MODEL_CHECK,
                finding.detail,
                now.to_string()
            ],
        )?;
    }
    Ok(())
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::money::Cents;
    use std::sync::Mutex;

    #[test]
    fn the_default_model_is_the_measured_one_that_fits_the_memory() {
        let gb = 1024 * 1024 * 1024;
        // The Mac of the owner, 8 GB in all (#76), and a computer whose memory cannot be read.
        assert_eq!(default_for(Some(8 * gb)), SMALL_MODEL);
        assert_eq!(default_for(None), SMALL_MODEL);
        // A computer of 16 GB reports a little less, 32 GB plenty.
        assert_eq!(default_for(Some(15 * gb + gb / 2)), LARGE_MODEL);
        assert_eq!(default_for(Some(32 * gb)), LARGE_MODEL);
        // This computer reads its own memory and takes one of the two.
        assert!([SMALL_MODEL, LARGE_MODEL].contains(&default_model()));
    }

    /// A model that gives fixed answers in turn and keeps the questions.
    pub struct Scripted {
        pub answers: Mutex<Vec<Result<String, ModelError>>>,
        pub prompts: Mutex<Vec<String>>,
    }

    impl Scripted {
        pub fn new(answers: Vec<Result<String, ModelError>>) -> Self {
            Self {
                answers: Mutex::new(answers),
                prompts: Mutex::new(Vec::new()),
            }
        }
    }

    impl LocalModel for Scripted {
        fn name(&self) -> String {
            "beispiel:1b".into()
        }

        fn ask(&self, question: &Question) -> Result<String, ModelError> {
            self.prompts
                .lock()
                .unwrap()
                .push(question.prompt.to_owned());
            let mut answers = self.answers.lock().unwrap();
            if answers.is_empty() {
                Ok("{}".into())
            } else {
                answers.remove(0)
            }
        }
    }

    fn lines(texts: &[&str]) -> Vec<Line> {
        texts
            .iter()
            .enumerate()
            .map(|(index, text)| Line {
                page: 1,
                text: (*text).into(),
                left: 60.0,
                bottom: 700.0 - 20.0 * index as f64,
                right: 400.0,
                top: 711.0 - 20.0 * index as f64,
            })
            .collect()
    }

    #[test]
    fn a_value_copied_with_the_number_of_its_line_is_taken_without_it() {
        // A small model copied "4: " from the numbered question (#152).
        let lines = lines(&[
            "Beispiel GmbH",
            "Rechnung",
            "Datum 3. März 2026",
            "Zu zahlen: 19,99 EUR",
        ]);
        let answer = json!({
            "gross": { "printed": "4: Zu zahlen: 19,99", "line": 4 },
            "sender": { "printed": "1:Beispiel GmbH", "line": 1 },
            "invoice_number": { "printed": "2:", "line": 2 },
        })
        .to_string();
        let read = take(&answer, INVOICE, &lines).unwrap();
        let gross = read
            .values
            .iter()
            .find(|value| value.field == "gross")
            .unwrap();
        assert_eq!(gross.value, Normalized::Cents(Cents::new(1_999)));
        assert_eq!(gross.printed, "19,99");
        assert!(read.values.iter().any(|value| value.field == "sender"));
        assert!(read.findings.is_empty(), "{:?}", read.findings);
    }

    #[test]
    fn a_value_is_taken_only_from_the_line_the_model_named() {
        let lines = lines(&[
            "Beispiel Stadtwerke GmbH",
            "Belegnr. 2026/77",
            "Datum: 3. März 2026",
            "Zu zahlen: 1.469,13 EUR",
        ]);
        let answer = json!({
            "sender": { "printed": "Beispiel Stadtwerke GmbH", "line": 1 },
            "invoice_number": { "printed": "2026/77", "line": 2 },
            "invoice_date": { "printed": "3. März 2026", "line": 3 },
            "gross": { "printed": "1.469,13", "line": 4 },
            "net": { "printed": "1.234,56", "line": 4 },
            "vat": { "printed": "234,57", "line": 9 },
            "iban": { "printed": "", "line": 0 },
            "due_date": { "printed": "zwei Wochen", "line": 3 },
        })
        .to_string();
        let read = take(&answer, INVOICE, &lines).unwrap();
        let value = |field: &str| {
            read.values
                .iter()
                .find(|value| value.field == field)
                .map(|value| value.value.clone())
        };
        assert_eq!(value("gross"), Some(Normalized::Cents(Cents::new(146_913))));
        assert_eq!(
            value("invoice_number"),
            Some(Normalized::Text("2026/77".into()))
        );
        assert_eq!(
            value("invoice_date"),
            Some(Normalized::Date(jiff::civil::date(2026, 3, 3)))
        );
        assert_eq!(value("net"), None, "not in the line it named, an invention");
        assert_eq!(value("vat"), None);
        assert_eq!(value("iban"), None, "not found is no finding");
        let fields: Vec<&str> = read.findings.iter().map(|finding| finding.field).collect();
        assert_eq!(fields, ["due_date", "net", "vat"]);
        assert!(
            read.findings
                .iter()
                .all(|finding| !finding.detail.is_empty())
        );
    }

    #[test]
    fn the_question_names_the_fields_and_numbers_the_lines() {
        let model = Scripted::new(vec![Ok(
            json!({ "gross": { "printed": "11,90", "line": 2 } }).to_string(),
        )]);
        let lines = lines(&["Muster Shop", "Summe 11,90"]);
        let fields: Vec<Field> = INVOICE
            .iter()
            .copied()
            .filter(|(name, _, _)| *name == "gross")
            .collect();
        let read = ask(&model, Kind::Invoice, &fields, &lines).unwrap();
        assert_eq!(read.values.len(), 1);
        let prompts = model.prompts.lock().unwrap();
        assert!(prompts[0].contains("- gross: Bruttobetrag"));
        assert!(prompts[0].contains("2: Summe 11,90"));
        assert!(
            !prompts[0].contains("invoice_number"),
            "only the fields asked for"
        );
        assert_eq!(schema(&fields)["required"], json!(["gross"]));
    }

    #[test]
    fn a_broken_answer_and_odd_forms_are_findings_not_values() {
        assert!(matches!(
            take("kein json", INVOICE, &[]),
            Err(ModelError::BadAnswer(_))
        ));
        assert_eq!(
            normalize(Form::Percent, "19 %").map(|(_, v)| v),
            Some(Normalized::Percent(19))
        );
        assert_eq!(normalize(Form::Percent, "7,5 %"), None);
        assert_eq!(
            normalize(Form::Month, "Mai 2026").map(|(_, v)| v),
            Some(Normalized::Text("2026-05".into()))
        );
        assert_eq!(normalize(Form::Iban, "DE00 1234"), None);
        assert_eq!(
            normalize(Form::Number, "Rechnungsnummer"),
            None,
            "a copied label is no number (#103)"
        );
        assert_eq!(
            normalize(Form::Number, "DE6ABCDEFGH").map(|(_, value)| value),
            Some(Normalized::Text("DE6ABCDEFGH".into()))
        );
        assert_eq!(normalize(Form::Amount, "ca. zwölf Euro"), None);
        assert_eq!(
            normalize(Form::Name, "Beispiel Dental AG  T +49 40 000000-000"),
            Some((
                "Beispiel Dental AG".into(),
                Normalized::Text("Beispiel Dental AG".into())
            )),
            "the model's sender is cleaned as the code's (#110)"
        );
    }

    #[test]
    fn a_gross_read_as_the_net_and_a_net_equal_to_the_tax_are_dropped() {
        // Invented, in the shapes of #113.
        let first = lines(&[
            "Beispiel Markt GmbH",
            "Netto 1.129,16 EUR",
            "MwSt 19 % 214,54 EUR",
            "Gesamt 1.343,70 EUR",
        ]);
        let answer = json!({
            "gross": { "printed": "1.343,70", "line": 4 },
            "net": { "printed": "1.343,70", "line": 4 },
            "vat": { "printed": "214,54", "line": 3 },
        })
        .to_string();
        let read = take(&answer, INVOICE, &first).unwrap();
        assert!(
            read.values.iter().all(|value| value.field != "net"),
            "the gross as the net"
        );
        assert!(read.values.iter().any(|value| value.field == "vat"));
        let second = lines(&["Beispiel Praxis", "Honorar 115,64", "Summe 115,64"]);
        let answer = json!({
            "gross": { "printed": "115,64", "line": 3 },
            "net": { "printed": "115,64", "line": 2 },
            "vat": { "printed": "115,64", "line": 3 },
        })
        .to_string();
        let read = take(&answer, INVOICE, &second).unwrap();
        assert!(
            read.values
                .iter()
                .all(|value| !matches!(value.field, "net" | "vat")),
            "the same amount over two lines"
        );
    }

    #[test]
    fn a_line_of_words_or_a_masked_account_is_no_number() {
        for (printed, taken) in [
            ("Beispielbank eG Musterstadt-Nord ••1234", false),
            ("Konto Beispiel Bank 1234", false),
            ("R-2026-0042", true),
            ("Nr. 2026 / 77", true),
            ("ML4K71KTKW", true),
        ] {
            assert_eq!(
                normalize(Form::Number, printed).is_some(),
                taken,
                "{printed}"
            );
        }
    }
}
