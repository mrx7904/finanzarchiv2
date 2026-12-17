//! "None" as a fact of the archive, apart from a search that found nothing.

use super::*;

#[test]
fn no_open_invoice_is_answered_and_not_the_sentence_for_nothing_found() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "offene_rechnungen" }),
        json!({ "action": "answer", "text": "Es ist keine Rechnung offen." }),
    ]);
    let answer = answer(&conn, &model, &asked("Ist noch eine Rechnung offen?")).unwrap();
    assert_eq!(answer.text, "Es ist keine Rechnung offen.");
    assert_eq!(
        answer.steps[0].found,
        "Keine offene oder überfällige Rechnung."
    );
    assert!(model.prompts()[1].contains("Keine offene oder überfällige Rechnung."));
}

#[test]
fn words_that_find_nothing_still_give_nothing_found() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Segelboot", "year": 2026 }),
        json!({ "action": "answer", "text": "Für ein Segelboot gab es keine Buchung." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostete das Segelboot?")).unwrap();
    assert_eq!(answer.text, NOTHING_FOUND);
}

#[test]
fn a_month_of_the_archive_without_a_booking_is_a_fact_and_a_year_before_it_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let of = |year: i32, month: i8| {
        lookup(
            &conn,
            &Step {
                tool: Some("einnahmen_ausgaben".into()),
                year: Some(year),
                month: Some(month),
                ..Step::default()
            },
            today(),
        )
        .unwrap()
    };
    let july = of(2026, 7);
    assert_eq!(july.lines, ["Juli 2026: keine Buchung"]);
    assert!(july.none);
    let before = of(2020, 7);
    assert!(before.empty && !before.none);
}
