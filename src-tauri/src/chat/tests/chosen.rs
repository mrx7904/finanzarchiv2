//! The lookup "Auswahl" after a pick counts the things picked as their question back counted them: over the same
//! bookings, in the same months and by the same pieces as "Auswertungen".

use super::asking_back::{GIRO, account, book, category, the_model_looks_up, with_categories};
use super::*;
use crate::chat::lookups::tests::{Paper, add_document};

/// The answer to the owner's pick of the choices `at` of `card`, the question back of `question`, and the prompt the
/// model was given for it.
fn picked(conn: &Connection, question: &str, card: &Answer, at: &[usize]) -> (Answer, String) {
    let history = [Turn::of(question, card)];
    let chosen = Chosen {
        picked: at.to_vec(),
        other: String::new(),
    };
    let model = Scripted::new(&[json!({ "action": "answer", "text": "Erledigt." })]);
    let asking = Asking {
        history: &history,
        reply: Some(CardReply {
            choices: &card.choices,
            chosen: &chosen,
        }),
        ..asked("Gemeint: die Auswahl")
    };
    let answered = answer(conn, &model, &asking).unwrap();
    let prompt = model.prompts()[0].clone();
    (answered, prompt)
}

const HOLIDAY: &str = "Wofür ging der Urlaub weg?";

/// A trip and its food in the purposes of two categories, and the groceries of the year without those words. Answers
/// the archive, a connection, the card and the id of the food for the trip.
fn holiday(dir: &std::path::Path) -> (archive::Archive, Connection, Answer, i64) {
    let (ready, conn, _) = with_categories(
        dir,
        &["Testkategorie Reisen", "Testkategorie Lebensmittel"],
        &[
            (
                "2026-07-01",
                -120_000,
                "Beispiel Reisebüro",
                "Urlaub Flug",
                Some(0),
            ),
            (
                "2026-07-02",
                -15_000,
                "Beispiel Markt",
                "Urlaub Proviant",
                Some(1),
            ),
            ("2026-03-01", -500_000, "Beispiel Markt", "Einkauf", Some(1)),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Urlaub", "year": 2026 }),
    );
    let card = answer(&conn, &model, &asked(HOLIDAY)).unwrap();
    assert_eq!(
        card.choices.len(),
        2,
        "the categories of the trip are asked back"
    );
    let food = conn
        .query_row(
            "SELECT id FROM bookings WHERE purpose = 'Urlaub Proviant'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    (ready, conn, card, food)
}

#[test]
fn a_category_picked_is_counted_over_the_bookings_of_the_words_the_card_summed() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, card, _) = holiday(dir.path());
    let (_, prompt) = picked(&conn, HOLIDAY, &card, &[1]);
    assert!(
        prompt.contains("Testkategorie Lebensmittel, 2026: Ausgaben 150,00 € in 1 Buchung"),
        "{prompt}"
    );
}

#[test]
fn the_bookings_of_the_things_picked_are_sources_of_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, card, food) = holiday(dir.path());
    let (answered, _) = picked(&conn, HOLIDAY, &card, &[1]);
    assert_eq!(answered.sources, [Source::Booking(food)]);
}

#[test]
fn a_party_picked_is_counted_by_the_pieces_its_card_was_counted_by() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let archive = ready.connection();
    let giro = account(archive, GIRO, "Testkonto Giro");
    book(
        archive,
        giro,
        &[
            ("2026-03-03", -30_000, "Beispiel Werkstatt Nord", None),
            ("2026-05-09", -6_000, "Beispiel Werkstatt Süd", None),
        ],
    );
    let invoice = add_document(
        archive,
        1,
        &Paper {
            kind: "invoice",
            name: "2026-04-01_Werkstatt_Rechnung",
            lines: &[],
            values: &[],
        },
    );
    archive
        .execute(
            "UPDATE documents SET party_id = (SELECT id FROM parties WHERE name = 'Beispiel Werkstatt Nord') WHERE id = ?1",
            [invoice],
        )
        .unwrap();
    archive
        .execute(
            "INSERT INTO paid_outside (document_id, cents, day, rule, inputs, decided_at) VALUES (?1, 20000, '2026-04-01', 'owner', '{}', 'x')",
            [invoice],
        )
        .unwrap();
    let conn = read_only(ready.path()).unwrap();
    let question = "Was ging an die Werkstatt?";
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Werkstatt", "year": 2026 }),
    );
    let card = answer(&conn, &model, &asked(question)).unwrap();
    assert_eq!(card.choices[0].cents, Some(50_000), "paid outside counts");
    let (_, prompt) = picked(&conn, question, &card, &[0]);
    assert!(
        prompt.contains("Beispiel Werkstatt Nord, 2026: Ausgaben 500,00 € in 2 Buchungen"),
        "{prompt}"
    );
}

#[test]
fn a_category_held_only_by_an_invoice_paid_outside_counts_together_with_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let archive = ready.connection();
    let insurance = category(archive, "Testkategorie Auto Versicherung");
    let repair = category(archive, "Testkategorie Auto Werkstatt");
    let insurer =
        crate::parties::party_of(archive, "Beispiel Versicherer", None, testing::t0()).unwrap();
    archive
        .execute(
            "UPDATE parties SET category_id = ?2 WHERE id = ?1",
            params![insurer, insurance],
        )
        .unwrap();
    let giro = account(archive, GIRO, "Testkonto Giro");
    book(
        archive,
        giro,
        &[("2026-03-11", -15_000, "Beispiel Werkstatt", Some(repair))],
    );
    let invoice = add_document(
        archive,
        1,
        &Paper {
            kind: "invoice",
            name: "2026-01-15_Versicherung_Rechnung",
            lines: &[],
            values: &[],
        },
    );
    archive
        .execute(
            "UPDATE documents SET party_id = ?2 WHERE id = ?1",
            params![invoice, insurer],
        )
        .unwrap();
    archive
        .execute(
            "INSERT INTO paid_outside (document_id, cents, day, rule, inputs, decided_at) VALUES (?1, 40000, '2026-01-15', 'owner', '{}', 'x')",
            [invoice],
        )
        .unwrap();
    let conn = read_only(ready.path()).unwrap();
    let question = "Was kostet das Auto?";
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Testkategorie Auto", "year": 2026 }),
    );
    let card = answer(&conn, &model, &asked(question)).unwrap();
    assert_eq!(card.choices.len(), 2, "both categories are asked back");
    let (_, prompt) = picked(&conn, question, &card, &[0, 1]);
    assert!(
        prompt.contains("Zusammen: Ausgaben 550,00 € in 2 Buchungen"),
        "{prompt}"
    );
}
