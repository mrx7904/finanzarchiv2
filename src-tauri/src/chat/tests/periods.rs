//! Periods as the model writes them, and as a chat held to a year takes them.

use super::*;

fn read(arguments: Value) -> Result<Step, String> {
    calls::read(&crate::ollama::Call {
        name: "einnahmen_ausgaben".into(),
        arguments,
    })
}

/// A question asked in a chat held to 2026.
fn held(question: &str) -> Asking<'_> {
    Asking {
        range: Some(2026),
        ..asked(question)
    }
}

#[test]
fn a_month_written_in_any_usual_way_is_read() {
    for (written, kept) in [
        (json!("2026-03"), "2026-03"),
        (json!("2026-3"), "2026-03"),
        (json!("03.2026"), "2026-03"),
        (json!("3/2026"), "2026-03"),
        (json!("01.03.2026"), "2026-03"),
        (json!("März 2026"), "2026-03"),
        (json!("Maerz 2026"), "2026-03"),
        (json!("Sept. 2026"), "2026-09"),
        (json!("März"), "03"),
        (json!(3), "03"),
        (json!("2026"), "2026"),
    ] {
        let step = read(json!({ "from": written })).unwrap();
        assert_eq!(step.from.as_deref(), Some(kept), "{written}");
    }
    let refused = read(json!({ "to": "Frühling" })).unwrap_err();
    assert!(refused.contains("ist kein Monat"), "{refused}");
}

#[test]
fn a_quarter_outside_one_to_four_is_answered_why() {
    let refused = read(json!({ "quarter": 5 })).unwrap_err();
    assert_eq!(
        refused,
        "5 ist kein Quartal. Gib quarter als Zahl von 1 bis 4 an."
    );
}

#[test]
fn a_chat_held_to_a_year_refuses_a_range_across_its_turn() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "from": "2025-11", "to": "2026-02" }),
        json!({ "action": "answer", "text": "Dazu habe ich nichts." }),
    ]);
    let answer = answer(&conn, &model, &held("Was kam im Winter herein?")).unwrap();
    assert_eq!(answer.steps[0].found, "außerhalb des Bereichs 2026");
    assert_eq!(answer.text, NOTHING_FOUND);
}

#[test]
fn all_in_a_chat_held_to_a_year_reads_that_year() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "all": true }),
        json!({ "action": "answer", "text": "Ausgegeben hast du 829,95 €." }),
    ]);
    let answer = answer(&conn, &model, &held("Was habe ich insgesamt ausgegeben?")).unwrap();
    assert_eq!(answer.steps[0].chips, ["2026"]);
    assert!(
        answer.steps[0]
            .found
            .starts_with("2026: Einnahmen 2.594,40 €"),
        "{}",
        answer.steps[0].found
    );
    assert!(model.prompts()[1].contains("Nur im Jahr 2026"));
    assert_eq!(answer.text, "Ausgegeben hast du 829,95 €.");
}

#[test]
fn a_step_shows_its_period_as_one_chip() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2026, "quarter": 1 }),
        json!({ "action": "lookup", "tool": "vergleich", "year": 2026, "quarter": 1 }),
        json!({ "action": "answer", "text": "Ausgegeben hast du 829,95 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was ging im ersten Quartal weg?")).unwrap();
    assert_eq!(answer.steps[0].chips, ["1. Quartal 2026"]);
    assert_eq!(answer.steps[0].asked, "1. Quartal 2026");
    assert_eq!(
        answer.steps[1].chips,
        ["1. Quartal 2026", "1. Quartal 2025"]
    );
}
