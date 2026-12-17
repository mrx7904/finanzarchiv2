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
