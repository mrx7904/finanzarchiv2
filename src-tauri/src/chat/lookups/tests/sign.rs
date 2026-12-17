use super::*;
use crate::chat::amounts::wrong_amounts;

#[test]
fn a_month_with_more_refunds_than_spending_says_so_in_words() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready_at(dir.path());
    let conn = ready.connection();
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES ('Testkategorie Kleidung', 'out', 99)",
        [],
    )
    .unwrap();
    let clothes = conn.last_insert_rowid();
    book(
        conn,
        &[
            ("2026-05-04", -2_000, "Testmode Nord", Some(clothes)),
            ("2026-05-20", 6_500, "Testmode Nord", Some(clothes)),
            ("2026-05-28", 100_000, "Beispiel Arbeitgeber", None),
        ],
    );
    let month = Step {
        year: Some(2026),
        month: Some(5),
        ..step("einnahmen_ausgaben")
    };
    let found = lookup(conn, &month, today()).unwrap();
    assert_eq!(
        found.lines[0],
        "Mai 2026: Einnahmen 1.000,00 € (1 Buchung), Ausgaben: Erstattungen überwiegen um 45,00 € (2 Buchungen), Saldo 1.045,00 €"
    );
    let clothes = lookup(
        conn,
        &Step {
            query: Some("Kleidung".into()),
            ..Step {
                tool: Some("kategorie".into()),
                ..month
            }
        },
        today(),
    )
    .unwrap();
    assert!(
        clothes.lines[0].starts_with(
            "Mai 2026 Ausgaben Testkategorie Kleidung: Erstattungen überwiegen um 45,00 € in 2 Buchungen"
        ),
        "{}",
        clothes.lines[0]
    );
    assert!(
        !found
            .lines
            .iter()
            .chain(&clothes.lines)
            .any(|line| line.contains("-45,00"))
    );
}

#[test]
fn a_balance_spent_beyond_what_came_in_is_said_in_words() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let march = Step {
        year: Some(2025),
        month: Some(3),
        ..step("einnahmen_ausgaben")
    };
    let found = lookup(&conn, &march, today()).unwrap();
    assert_eq!(
        found.lines[0],
        "März 2025: Einnahmen 0,00 € (0 Buchungen), Ausgaben 100,00 € (1 Buchung), Saldo: 100,00 € mehr ausgegeben als eingenommen"
    );
}

#[test]
fn a_minus_against_a_positive_lookup_is_caught() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "kategorie", "query": "Strom", "year": 2025, "month": 3 }),
        json!({ "action": "answer", "text": "Im März 2025 waren es -100,00 €." }),
        json!({ "action": "answer", "text": "Im März 2025 gingen 100,00 € hinaus." }),
    ]);
    let answer = answer(
        &conn,
        &model,
        &asked("Wie viel ging im März 2025 für Strom hinaus?"),
    )
    .unwrap();
    assert_eq!(answer.text, "Im März 2025 gingen 100,00 € hinaus.");
    assert_eq!(answer.way.corrected, ["-100,00€"]);
    assert!(model.prompts()[2].contains("-100,00€"));
}

#[test]
fn a_balance_spent_beyond_what_came_in_may_be_written_with_a_minus() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let text = "Dein Saldo im März 2025 lag bei -100,00 €.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2025, "month": 3 }),
        json!({ "action": "answer", "text": text }),
    ]);
    let answer = answer(&conn, &model, &asked("Wie war mein Saldo im März 2025?")).unwrap();
    assert_eq!(answer.text, text);
    assert!(answer.way.corrected.is_empty());
}

#[test]
fn a_fall_of_a_comparison_may_be_written_with_a_minus() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            month: Some(3),
            other_month: Some(2),
            ..step("vergleich")
        },
        today(),
    )
    .unwrap();
    assert!(found.signed.contains("125,00€"), "{:?}", found.lines);
}

#[test]
fn a_minus_the_lookups_did_not_write_is_refused() {
    let amounts: BTreeSet<String> = ["1.234,56€".to_owned()].into();
    assert_eq!(
        wrong_amounts("Es waren -1.234,56 €.", &amounts, &BTreeSet::new()),
        ["-1.234,56€"]
    );
    assert_eq!(
        wrong_amounts("Es waren 1.234,50 €.", &amounts, &BTreeSet::new()),
        ["1.234,50€"]
    );
}

#[test]
fn an_amount_without_its_sign_still_passes() {
    let amounts: BTreeSet<String> = ["1.234,56€".to_owned()].into();
    let signed = amounts.clone();
    assert!(wrong_amounts("Es waren 1.234,56 € und -1.234,56 €.", &amounts, &signed).is_empty());
    assert!(
        wrong_amounts(
            "Von 100,00-1.234,56 €.",
            &["100,00€".to_owned(), "1.234,56€".to_owned()].into(),
            &BTreeSet::new()
        )
        .is_empty()
    );
}
