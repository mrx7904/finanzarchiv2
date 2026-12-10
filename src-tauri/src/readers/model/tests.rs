use super::*;
use crate::money::Cents;
use std::sync::Mutex;

#[test]
fn the_default_model_is_the_measured_one_that_fits_the_memory() {
    let gb = 1024 * 1024 * 1024;
    // A computer of 8 GB in all, and one whose memory cannot be read.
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
    // A small model copied "4: " from the numbered question.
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
    let read = take(&answer, INVOICE_FIELDS, &lines).unwrap();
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
    let read = take(&answer, INVOICE_FIELDS, &lines).unwrap();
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
    let fields: Vec<Field> = INVOICE_FIELDS
        .iter()
        .copied()
        .filter(|field| field.name == "gross")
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
        take("kein json", INVOICE_FIELDS, &[]),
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
        "a copied label is no number"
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
        "the model's sender is cleaned as the code's"
    );
}

#[test]
fn a_gross_read_as_the_net_and_a_net_equal_to_the_tax_are_dropped() {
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
    let read = take(&answer, INVOICE_FIELDS, &first).unwrap();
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
    let read = take(&answer, INVOICE_FIELDS, &second).unwrap();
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

fn archive_in(dir: &std::path::Path) -> crate::archive::Archive {
    let path = dir.join(crate::archive::FILE_NAME);
    match crate::archive::open(&path, crate::testing::t0()).unwrap() {
        crate::archive::Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_setting_that_is_not_there_gives_the_default_model_and_reading_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = archive_in(dir.path());
    assert_eq!(configured(ready.connection()).unwrap(), default_model());
    assert!(!without_model(ready.connection()).unwrap());
}

#[test]
fn a_chosen_model_that_cannot_be_read_is_an_error_not_the_default() {
    let dir = tempfile::tempdir().unwrap();
    let ready = archive_in(dir.path());
    let conn = ready.connection();
    choose(conn, "beispiel:1b").unwrap();
    conn.execute_batch("DROP TABLE settings").unwrap();
    assert!(configured(conn).is_err());
}

#[test]
fn reading_without_a_model_that_cannot_be_read_is_an_error_not_off() {
    let dir = tempfile::tempdir().unwrap();
    let ready = archive_in(dir.path());
    let conn = ready.connection();
    set_without_model(conn, true).unwrap();
    conn.execute_batch("DROP TABLE settings").unwrap();
    assert!(without_model(conn).is_err());
}

#[test]
fn the_chat_follows_the_reader_until_the_owner_chooses_its_own_model() {
    let dir = tempfile::tempdir().unwrap();
    let ready = archive_in(dir.path());
    let conn = ready.connection();
    assert_eq!(chat_configured(conn).unwrap(), default_model());
    assert_eq!(chat_own(conn).unwrap(), None);
    choose(conn, "liest:9b").unwrap();
    assert_eq!(chat_configured(conn).unwrap(), "liest:9b");
    choose_chat(conn, "fragt:4b").unwrap();
    assert_eq!(chat_configured(conn).unwrap(), "fragt:4b");
    assert_eq!(chat_own(conn).unwrap().as_deref(), Some("fragt:4b"));
    assert_eq!(configured(conn).unwrap(), "liest:9b");
    choose_chat(conn, " ").unwrap();
    assert_eq!(chat_configured(conn).unwrap(), "liest:9b");
    assert_eq!(chat_own(conn).unwrap(), None);
}

#[test]
fn a_chat_model_that_cannot_be_read_is_an_error_not_the_reader_model() {
    let dir = tempfile::tempdir().unwrap();
    let ready = archive_in(dir.path());
    let conn = ready.connection();
    choose_chat(conn, "fragt:4b").unwrap();
    conn.execute_batch("DROP TABLE settings").unwrap();
    assert!(chat_configured(conn).is_err());
    assert!(chat_own(conn).is_err());
}
