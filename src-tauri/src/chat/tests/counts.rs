//! The counts of an answer, checked against the counts the lookups wrote.

use super::*;
use crate::chat::counts::unchecked_counts;

#[test]
fn an_invented_count_gets_one_correction_then_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let invented = "Die Miete kostete 780,00 €.\n\nSie ging in 160 Buchungen hinaus.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": invented }),
        json!({ "action": "answer", "text": invented }),
    ]);
    let answer = answer(&conn, &model, &asked("Wie oft ging die Miete hinaus?")).unwrap();
    assert!(model.prompts()[2].contains("160 Buchungen"));
    assert_eq!(answer.way.corrected, ["160 Buchungen"]);
    assert_eq!(
        answer.text,
        format!("Die Miete kostete 780,00 €.\n\n{LEFT_OUT}")
    );
}

#[test]
fn a_count_a_lookup_returned_passes() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let text = "Die Miete ging 1 Mal hinaus, mit 780,00 €.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": text }),
    ]);
    let answer = answer(&conn, &model, &asked("Wie oft ging die Miete hinaus?")).unwrap();
    assert_eq!(answer.text, text);
    assert!(answer.way.corrected.is_empty());
}

#[test]
fn a_number_of_the_question_passes() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let text = "Nicht 3 Mal: die Miete ging 1 Mal hinaus.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": text }),
    ]);
    let question = "Ging die Miete 3 Mal hinaus?";
    let answer = answer(&conn, &model, &asked(question)).unwrap();
    assert_eq!(answer.text, text);
}

#[test]
fn a_day_an_amount_and_the_months_of_a_year_are_no_counts_to_check() {
    let known = BTreeSet::from([2]);
    assert_eq!(
        unchecked_counts(
            "Am 12.03.2026 Buchungen über 1.234,56 Buchungen, 12 Monate lang, in 2 Buchungen, 7-mal und 1.500 Zahlungen.",
            &known,
            "",
        ),
        ["7-mal", "1.500 Zahlungen"]
    );
}

#[test]
fn a_count_with_a_word_that_describes_it_is_checked() {
    let known = BTreeSet::from([2]);
    assert_eq!(
        unchecked_counts(
            "Du hast 5 offene Rechnungen und 12 laufende Zahlungen, in 2 einzelnen Buchungen.",
            &known,
            "",
        ),
        ["5 offene Rechnungen", "12 laufende Zahlungen"]
    );
}

#[test]
fn a_year_or_a_word_of_its_own_between_a_number_and_a_noun_is_no_count() {
    assert!(
        unchecked_counts(
            "Im Jahr 2024 keine Buchungen, im März 2025 erste Buchung, 3 oder mehr Zahlungen, 2026 jeden Monat.",
            &BTreeSet::new(),
            "",
        )
        .is_empty()
    );
}

#[test]
fn the_number_of_a_list_shown_passes() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let text =
        "Die letzten 2 Buchungen von 3 Buchungen im März 2026 kamen vom 28.03. und vom 12.03.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "year": 2026, "count": 2 }),
        json!({ "action": "answer", "text": text }),
    ]);
    let answer = answer(&conn, &model, &asked("Was waren die letzten Buchungen?")).unwrap();
    assert_eq!(answer.text, text);
    assert!(answer.way.corrected.is_empty());
}
