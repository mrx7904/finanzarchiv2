//! The owner's reply to a question back: what was picked is looked up by code before the model answers, the reply is
//! asked back no more, and what stays unclear after it is said in one sentence.

use super::asking_back::{BAKERIES, archive_of, the_model_looks_up, with_categories};
use super::*;

const QUESTION: &str = "Was ging an die Bäckerei?";

/// The question back two bakeries of one word give.
fn the_card(conn: &Connection) -> Answer {
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let card = answer(conn, &model, &asked(QUESTION)).unwrap();
    assert_eq!(card.choices.len(), 2, "the bakeries are asked back");
    card
}

fn picked(at: &[usize]) -> Chosen {
    Chosen {
        picked: at.to_vec(),
        other: String::new(),
    }
}

fn other(text: &str) -> Chosen {
    Chosen {
        picked: Vec::new(),
        other: text.into(),
    }
}

/// Answers `sentence`, the reply `chosen` to `card`, after the question that gave it.
fn replied(
    conn: &Connection,
    model: &Scripted,
    card: &Answer,
    chosen: &Chosen,
    sentence: &str,
) -> Answer {
    let history = [Turn::of(QUESTION, card)];
    let asking = Asking {
        history: &history,
        reply: Some(CardReply {
            choices: &card.choices,
            chosen,
        }),
        ..asked(sentence)
    };
    answer(conn, model, &asking).unwrap()
}

fn the_model_answers(text: &str) -> Scripted {
    Scripted::new(&[json!({ "action": "answer", "text": text })])
}

#[test]
fn the_party_picked_is_looked_up_by_its_id_before_the_model_answers() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let card = the_card(&conn);
    let model = the_model_answers("An die Bäckerei Süd gingen 60,00 €.");
    let answered = replied(
        &conn,
        &model,
        &card,
        &picked(&[1]),
        "Gemeint: Beispiel Bäckerei Süd",
    );
    assert!(
        model.prompts()[0].contains("Beispiel Bäckerei Süd, 2026: Ausgaben 60,00 € in 1 Buchung")
    );
    assert_eq!(answered.steps[0].tool, "Auswahl");
    assert_eq!(answered.text, "An die Bäckerei Süd gingen 60,00 €.");
    assert_eq!(
        answered.proofs[0].step,
        Some(0),
        "the Auswahl proves the amount"
    );
    assert_eq!(
        answered.found[0].tool, "auswahl",
        "the turns after it see it"
    );
}

#[test]
fn a_reply_is_offered_every_tool_but_the_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let card = the_card(&conn);
    let model = the_model_answers("An die Bäckerei Süd gingen 60,00 €.");
    replied(
        &conn,
        &model,
        &card,
        &picked(&[1]),
        "Gemeint: Beispiel Bäckerei Süd",
    );
    assert_eq!(model.offered(), [calls::specs().len() - 1]);
}

#[test]
fn the_words_of_the_question_back_found_again_after_a_reply_make_no_second_card() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let card = the_card(&conn);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let answered = replied(
        &conn,
        &model,
        &card,
        &picked(&[1]),
        "Gemeint: Beispiel Bäckerei Süd",
    );
    assert_eq!(
        model.prompts().len(),
        2,
        "the model answers after the lookup"
    );
    assert!(answered.choices.is_empty() && answered.choosing.is_none());
    assert!(model.prompts()[1].contains("Gemeint ist: Beispiel Bäckerei Süd"));
    assert_eq!(answered.text, "Das habe ich gefunden.");
}

#[test]
fn words_found_again_that_the_reply_did_not_settle_end_the_answer_with_what_stays_unclear() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let card = the_card(&conn);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let answered = replied(&conn, &model, &card, &other("die am Markt"), "die am Markt");
    assert!(answered.choices.is_empty());
    assert!(
        model.prompts()[1].contains("- Beispiel Bäckerei Nord: Ausgaben 240,00 € in 3 Buchungen")
    );
    assert_eq!(
        answered.text,
        format!("Das habe ich gefunden.\n\n{}", still_unclear("Bäckerei"))
    );
}

#[test]
fn the_text_of_andere_alone_runs_no_auswahl() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let card = the_card(&conn);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "buchungen", "query": "Markt", "year": 2026 }),
    );
    let answered = replied(&conn, &model, &card, &other("die am Markt"), "die am Markt");
    assert!(!model.prompts()[0].contains("auswahl"));
    assert_eq!(answered.steps[0].tool, "Buchungen");
}

#[test]
fn a_question_back_of_the_model_in_a_reply_says_what_stays_unclear() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let card = the_card(&conn);
    let model = Scripted::new(&[json!({
        "action": "lookup", "tool": "rueckfrage", "frage": "Welche Filiale?", "auswahl": ["Nord", "Süd"],
    })]);
    let answered = replied(
        &conn,
        &model,
        &card,
        &picked(&[1]),
        "Gemeint: Beispiel Bäckerei Süd",
    );
    assert_eq!(answered.text, still_unclear("Beispiel Bäckerei Süd"));
    assert!(answered.choices.is_empty() && answered.choosing.is_none());
}

#[test]
fn two_categories_picked_are_looked_up_each_and_together() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &["Testkategorie Versicherung", "Testkategorie Werkstatt"],
        &[
            (
                "2026-01-10",
                -40_000,
                "Beispiel Versicherer",
                "Auto Versicherung",
                Some(0),
            ),
            (
                "2026-03-11",
                -15_000,
                "Beispiel Werkstatt",
                "Auto Inspektion",
                Some(1),
            ),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Auto", "year": 2026 }),
    );
    let card = answer(&conn, &model, &asked("Was kostet das Auto?")).unwrap();
    assert_eq!(card.choosing, Some(Choosing::Several));
    let model = the_model_answers("Zusammen 550,00 €.");
    let answered = replied(&conn, &model, &card, &picked(&[0, 1]), "Gemeint: beide");
    let prompt = &model.prompts()[0];
    assert!(prompt.contains("Testkategorie Versicherung, 2026: Ausgaben 400,00 € in 1 Buchung"));
    assert!(prompt.contains("Zusammen: Ausgaben 550,00 € in 2 Buchungen"));
    assert_eq!(answered.checked, 1);
}
