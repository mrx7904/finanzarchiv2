//! Documents of one word whose amounts lie clearly apart: asked back where the question asks one value of them, shown
//! where it asks to see them, and the one picked looked up by code with its values.

use super::*;
use crate::chat::lookups::tests::{Paper, add_document};

/// Two invoices of one workshop, of 119,00 € and of `other` cents. Answers the archive, a connection that cannot
/// write, and the ids of the invoices.
fn two_invoices(dir: &std::path::Path, other: &str) -> (archive::Archive, Connection, [i64; 2]) {
    let ready = testing::ready_at(dir);
    let archive = ready.connection();
    let invoice = |number: u8, day: &str, gross: &str| {
        add_document(
            archive,
            number,
            &Paper {
                kind: "invoice",
                name: &format!("{day}_Testwerkstatt_Rechnung"),
                lines: &["Testwerkstatt Musterstadt"],
                values: &[
                    ("sender", "Testwerkstatt"),
                    ("gross", gross),
                    ("invoice_date", day),
                ],
            },
        )
    };
    let ids = [
        invoice(1, "2026-05-04", "11900"),
        invoice(2, "2026-09-14", other),
    ];
    crate::search::mend_all(archive).unwrap();
    let conn = read_only(ready.path()).unwrap();
    (ready, conn, ids)
}

fn the_model_looks_for_the_invoices() -> Scripted {
    Scripted::new(&[
        json!({ "action": "lookup", "tool": "dokumente", "query": "Testwerkstatt" }),
        json!({ "action": "answer", "text": "Das habe ich gefunden." }),
    ])
}

#[test]
fn documents_whose_amounts_lie_apart_are_asked_back_for_one_value() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, ids) = two_invoices(dir.path(), "45000");
    let model = the_model_looks_for_the_invoices();
    let back = answer(
        &conn,
        &model,
        &asked("Wie hoch war die Rechnung der Testwerkstatt?"),
    )
    .unwrap();
    assert_eq!(
        back.text,
        "„Testwerkstatt“ passt auf mehrere Dokumente. Welches Dokument meinst du?"
    );
    assert_eq!(back.choosing, Some(Choosing::One));
    let held: Vec<(Option<Thing>, Option<i64>)> = back
        .choices
        .iter()
        .map(|choice| (choice.thing, choice.cents))
        .collect();
    assert_eq!(
        held,
        [
            (Some(Thing::Document(ids[1])), Some(45_000)),
            (Some(Thing::Document(ids[0])), Some(11_900)),
        ]
    );
    assert!(
        back.choices
            .iter()
            .all(|choice| choice.by == By::App && choice.count.is_none())
    );
}

#[test]
fn documents_asked_to_be_shown_are_shown_without_a_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = two_invoices(dir.path(), "45000");
    let model = the_model_looks_for_the_invoices();
    let shown = answer(
        &conn,
        &model,
        &asked("Zeige die Rechnungen der Testwerkstatt"),
    )
    .unwrap();
    assert!(shown.choices.is_empty());
    assert_eq!(shown.text, "Das habe ich gefunden.");
}

#[test]
fn documents_whose_amounts_lie_under_the_bound_are_answered_without_a_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = two_invoices(dir.path(), "999");
    let model = the_model_looks_for_the_invoices();
    let answered = answer(
        &conn,
        &model,
        &asked("Wie hoch war die Rechnung der Testwerkstatt?"),
    )
    .unwrap();
    assert!(answered.choices.is_empty());
}

#[test]
fn documents_of_equal_amounts_are_answered_without_a_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = two_invoices(dir.path(), "11900");
    let model = the_model_looks_for_the_invoices();
    let answered = answer(
        &conn,
        &model,
        &asked("Wie hoch war die Rechnung der Testwerkstatt?"),
    )
    .unwrap();
    assert!(answered.choices.is_empty());
}

#[test]
fn the_document_picked_is_looked_up_with_its_values_before_the_model_answers() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, ids) = two_invoices(dir.path(), "45000");
    let question = "Wie hoch war die Rechnung der Testwerkstatt?";
    let card = answer(&conn, &the_model_looks_for_the_invoices(), &asked(question)).unwrap();
    let at = card
        .choices
        .iter()
        .position(|choice| choice.thing == Some(Thing::Document(ids[1])))
        .unwrap();
    let history = [Turn::of(question, &card)];
    let chosen = Chosen {
        picked: vec![at],
        other: String::new(),
    };
    let model = Scripted::new(&[json!({ "action": "answer", "text": "Sie war 450,00 €." })]);
    let asking = Asking {
        history: &history,
        reply: Some(CardReply {
            choices: &card.choices,
            chosen: &chosen,
        }),
        ..asked("Gemeint: 2026-09-14_Testwerkstatt_Rechnung")
    };
    let answered = answer(&conn, &model, &asking).unwrap();
    assert!(model.prompts()[0].contains("Bruttobetrag: 450,00 €"));
    assert_eq!(answered.sources, [Source::Document(ids[1])]);
    assert_eq!(answered.checked, 1);
}

#[test]
fn a_document_picked_and_deleted_since_is_said_to_be_gone() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn, ids) = two_invoices(dir.path(), "45000");
    let question = "Wie hoch war die Rechnung der Testwerkstatt?";
    let card = answer(&conn, &the_model_looks_for_the_invoices(), &asked(question)).unwrap();
    crate::documents::delete_rows(ready.connection(), dir.path(), ids[1]).unwrap();
    let history = [Turn::of(question, &card)];
    let chosen = Chosen {
        picked: vec![0],
        other: String::new(),
    };
    let model = Scripted::new(&[json!({ "action": "answer", "text": "Sie ist gelöscht." })]);
    let asking = Asking {
        history: &history,
        reply: Some(CardReply {
            choices: &card.choices,
            chosen: &chosen,
        }),
        ..asked("Gemeint: 2026-09-14_Testwerkstatt_Rechnung")
    };
    answer(&conn, &model, &asking).unwrap();
    assert!(
        model.prompts()[0]
            .contains("2026-09-14_Testwerkstatt_Rechnung (14.09.2026): nicht mehr im Archiv"),
        "{}",
        model.prompts()[0]
    );
}
