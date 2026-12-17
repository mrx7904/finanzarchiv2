//! Calls the model wrote as its text.

use super::*;
use crate::chat::calls::{Written, written};

#[test]
fn a_lookup_written_as_text_is_run() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "buchungen(query='Gitarrensaiten', year=2026)" }),
        json!({ "action": "answer", "text": "Für die Gitarrensaiten gingen 49,95 € weg." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kosteten die Gitarrensaiten?")).unwrap();
    assert_eq!(answer.text, "Für die Gitarrensaiten gingen 49,95 € weg.");
    assert_eq!(answer.steps.len(), 1);
    assert_eq!(answer.steps[0].asked, "Gitarrensaiten, 2026");
    assert!(model.prompts()[1].contains("-49,95 €"));
}

#[test]
fn a_bare_ablehnen_refuses() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[json!({ "action": "answer", "text": " `ablehnen` " })]);
    let answer = answer(&conn, &model, &asked("Soll ich mehr sparen?")).unwrap();
    assert_eq!(answer.text, ADVICE);
}

#[test]
fn prose_that_names_a_lookup_is_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let text = "Mit buchungen(query='Miete') fand ich 780,00 € für die Miete.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": text }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostete die Miete?")).unwrap();
    assert_eq!(answer.text, text);
    assert_eq!(answer.steps.len(), 1);
    assert!(written(text).is_none());
}

#[test]
fn a_second_unreadable_written_call_ends_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "partei(year=2026)" }),
        json!({ "action": "answer", "text": "kategorie()" }),
        json!({ "action": "answer", "text": "Nie gelesen." }),
    ]);
    let answered = answer(&conn, &model, &asked("Was ging an Musik?"));
    assert!(matches!(answered, Err(ChatError::Unreadable)));
    assert!(model.prompts()[1].contains("partei braucht query"));
}

#[test]
fn several_calls_a_json_object_and_a_fenced_call_are_read_as_written() {
    let call = |name: &str, arguments: Value| crate::ollama::Call {
        name: name.into(),
        arguments,
    };
    assert_eq!(
        written(
            "einnahmen_ausgaben(year=2026, all=false)\ngroesste(what: \"buchungen\", direction=einnahmen, count=3);"
        ),
        Some(Written::Lookups(vec![
            call("einnahmen_ausgaben", json!({ "year": 2026, "all": false })),
            call(
                "groesste",
                json!({ "what": "buchungen", "direction": "einnahmen", "count": 3 })
            ),
        ]))
    );
    assert_eq!(
        written("```json\n{\"name\": \"kontostand\", \"arguments\": {\"year\": 2025}}\n```"),
        Some(Written::Lookups(vec![call(
            "kontostand",
            json!({ "year": 2025 })
        )]))
    );
    assert_eq!(
        written("```\nbuchungen(min_amount=99.5, category=['Lebensmittel'])\n```"),
        Some(Written::Lookups(vec![call(
            "buchungen",
            json!({ "min_amount": 99.5, "category": ["Lebensmittel"] })
        )]))
    );
    for prose in [
        "buchungen(query='Miete') zeigt die Miete.",
        "tabelle(year=2026)",
        "Ich rufe kontostand auf.",
        "buchungen(query='Miete'",
    ] {
        assert!(written(prose).is_none(), "{prose}");
    }
}
