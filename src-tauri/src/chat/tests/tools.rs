//! The lookups as the model is told them, and what narrows a search of bookings as the model writes it.

use super::*;
use crate::evaluations::Side;

fn read_bookings(arguments: Value) -> Result<Step, String> {
    calls::read(&crate::ollama::Call {
        name: "buchungen".into(),
        arguments,
    })
}

#[test]
fn each_lookup_is_a_tool_with_a_year_only_where_it_takes_one() {
    let specs = calls::specs();
    assert_eq!(
        specs.len(),
        18,
        "the sixteen lookups, the refusal and the question back"
    );
    let parameters = |name: &str| {
        let spec = specs.iter().find(|spec| spec.name == name).unwrap();
        assert!(!spec.description.is_empty());
        let mut names: Vec<String> = spec.parameters["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        names.sort();
        names
    };
    const PERIOD: [&str; 6] = ["all", "from", "month", "quarter", "to", "year"];
    let with = |others: &[&'static str]| {
        let mut names: Vec<&str> = PERIOD.iter().chain(others).copied().collect();
        names.sort_unstable();
        names
    };
    assert_eq!(parameters("einnahmen_ausgaben"), PERIOD);
    assert_eq!(
        parameters("buchungen"),
        with(&[
            "account",
            "category",
            "count",
            "direction",
            "max_amount",
            "min_amount",
            "query"
        ])
    );
    assert_eq!(parameters("kategorie"), with(&["query"]));
    assert_eq!(parameters("dokumente"), ["query"]);
    assert_eq!(
        parameters("vergleich"),
        with(&["other_month", "other_quarter", "other_year", "query"])
    );
    assert_eq!(parameters("verlauf"), with(&["query"]));
    assert_eq!(parameters("gehalt"), ["month", "year"]);
    assert_eq!(parameters("rechnen"), ["amounts", "what"]);
    assert_eq!(parameters("kontostand"), ["day", "month", "year"]);
    assert!(parameters("offene_rechnungen").is_empty());
}

#[test]
fn an_amount_is_read_as_a_number_or_a_german_text_without_its_sign() {
    for (written, cents) in [
        (json!(500), 50_000),
        (json!(99.9), 9_990),
        (json!("1.234,56 €"), 123_456),
        (json!("-250"), 25_000),
        (json!("12.50"), 1_250),
    ] {
        let step = read_bookings(json!({ "min_amount": written })).unwrap();
        assert_eq!(step.min_cents, Some(cents), "{written}");
    }
    let refused = read_bookings(json!({ "max_amount": "viel" })).unwrap_err();
    assert!(refused.contains("max_amount muss ein Betrag"), "{refused}");
}

#[test]
fn a_side_is_read_in_any_case_and_any_other_word_is_refused() {
    let step = read_bookings(json!({ "direction": "Ausgaben" })).unwrap();
    assert_eq!(step.direction, Some(Side::Spending));
    let refused = read_bookings(json!({ "direction": "rein" })).unwrap_err();
    assert!(refused.contains("einnahmen, ausgaben"), "{refused}");
}

#[test]
fn a_search_without_words_that_finds_no_booking_is_answered_and_not_the_sentence_for_nothing_found()
{
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "min_amount": 5000, "year": 2026 }),
        json!({ "action": "answer", "text": "2026 gab es keine Buchung ab 5.000,00 €." }),
    ]);
    let answer = answer(
        &conn,
        &model,
        &asked("Gab es 2026 Buchungen über 5000 Euro?"),
    )
    .unwrap();
    assert_eq!(answer.text, "2026 gab es keine Buchung ab 5.000,00 €.");
    assert_eq!(answer.steps[0].found, "Keine Buchung 2026 ab 5.000,00 €.");
}
