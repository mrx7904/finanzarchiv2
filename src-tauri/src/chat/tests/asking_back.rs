//! The question back of the app: where the words of a question name several things of the archive whose answers lie
//! clearly apart, the question ends with them as choices, each with what it holds, and the model is asked once.

use super::*;

const GIRO: &str = "DE89370400440532013000";
const SAVINGS: &str = "GB82WEST12345698765432";

/// Books each of day, cents, other side and category on `account`, with the other side as its party.
fn book(conn: &Connection, account: i64, bookings: &[(&str, i64, &str, Option<i64>)]) {
    for (day, cents, other, category) in bookings {
        let party = crate::parties::party_of(conn, other, None, testing::t0()).unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id, category_id) VALUES (?1, 0, ?2, ?3, 'Buchung', ?4, 'Test', ?5, ?6)",
            params![account, day, cents, other, party, category],
        )
        .unwrap();
    }
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, 'out', 99)",
        [name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn account(conn: &Connection, iban: &str, name: &str) -> i64 {
    let id = crate::statements::account_of(conn, iban, None, testing::t0()).unwrap();
    conn.execute(
        "UPDATE accounts SET name = ?2 WHERE id = ?1",
        params![id, name],
    )
    .unwrap();
    id
}

/// An archive of `bookings` on one account, and a connection to it that cannot write.
fn archive_of(
    dir: &std::path::Path,
    bookings: &[(&str, i64, &str, Option<i64>)],
) -> (archive::Archive, Connection) {
    let ready = testing::ready_at(dir);
    let giro = account(ready.connection(), GIRO, "Testkonto Giro");
    book(ready.connection(), giro, bookings);
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

/// Two bakeries of one word: 240,00 € in three bookings and 60,00 € in one.
const BAKERIES: [(&str, i64, &str, Option<i64>); 4] = [
    ("2026-02-03", -8_000, "Beispiel Bäckerei Nord", None),
    ("2026-03-03", -8_000, "Beispiel Bäckerei Nord", None),
    ("2026-04-03", -8_000, "Beispiel Bäckerei Nord", None),
    ("2026-05-09", -6_000, "Beispiel Bäckerei Süd", None),
];

fn the_model_looks_up(call: Value) -> Scripted {
    Scripted::new(&[
        call,
        json!({ "action": "answer", "text": "Das habe ich gefunden." }),
    ])
}

fn party_id(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM parties WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn two_parties_of_one_word_with_sums_far_apart_are_asked_back_with_what_each_holds() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was ging an die Bäckerei?")).unwrap();
    assert_eq!(model.prompts().len(), 1, "the model is asked once");
    assert_eq!(
        back.text,
        "„Bäckerei“ passt auf mehrere Partner. Welchen Partner meinst du?"
    );
    assert_eq!(back.choosing, Some(Choosing::One));
    let held: Vec<(&str, Option<u32>, Option<i64>, By)> = back
        .choices
        .iter()
        .map(|choice| (choice.label.as_str(), choice.count, choice.cents, choice.by))
        .collect();
    assert_eq!(
        held,
        [
            ("Beispiel Bäckerei Nord", Some(3), Some(24_000), By::App),
            ("Beispiel Bäckerei Süd", Some(1), Some(6_000), By::App),
        ]
    );
    let north = party_id(&conn, "Beispiel Bäckerei Nord");
    assert_eq!(back.choices[0].thing, Some(Thing::Party(north)));
    assert_eq!(
        (
            back.choices[0].first_month.as_deref(),
            back.choices[0].last_month.as_deref()
        ),
        (Some("2026-01"), Some("2026-12"))
    );
    assert_eq!(back.steps.len(), 1);
    assert_eq!(back.found.len(), 1, "what the lookup found is kept");
}

#[test]
fn a_question_back_of_the_app_is_told_to_the_next_turn_with_its_sums() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was ging an die Bäckerei?")).unwrap();
    let history = [Turn::of("Was ging an die Bäckerei?", &back)];
    let next = Scripted::new(&[json!({ "action": "answer", "text": "An Süd gingen 60,00 €." })]);
    let asking = Asking {
        history: &history,
        ..asked("Gemeint: Beispiel Bäckerei Süd")
    };
    let answered = answer(&conn, &next, &asking).unwrap();
    assert!(next.prompts()[0].contains("- Beispiel Bäckerei Süd: 60,00 € in 1 Buchung"));
    assert_eq!(answered.text, "An Süd gingen 60,00 €.");
}

#[test]
fn one_party_of_the_words_is_answered_without_a_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei Nord", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging an die Bäckerei Nord?")).unwrap();
    assert_eq!(model.prompts().len(), 2);
    assert_eq!(answered.text, "Das habe ich gefunden.");
    assert!(answered.choices.is_empty() && answered.choosing.is_none());
}

#[test]
fn two_parties_whose_sums_lie_under_the_bound_are_both_named_and_not_asked_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(
        dir.path(),
        &[
            ("2026-02-03", -10_000, "Beispiel Bäckerei Nord", None),
            ("2026-05-09", -999, "Beispiel Bäckerei Süd", None),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging an die Bäckerei?")).unwrap();
    assert!(answered.choices.is_empty());
    let lines = &answered.found[0].result;
    assert!(lines.contains("Beispiel Bäckerei Nord") && lines.contains("Beispiel Bäckerei Süd"));
}

#[test]
fn two_categories_of_one_word_may_both_be_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let archive = ready.connection();
    let (insurance, repair) = (
        category(archive, "Testkategorie Auto Versicherung"),
        category(archive, "Testkategorie Auto Werkstatt"),
    );
    let giro = account(archive, GIRO, "Testkonto Giro");
    book(
        archive,
        giro,
        &[
            (
                "2026-01-15",
                -40_000,
                "Beispiel Versicherer",
                Some(insurance),
            ),
            ("2026-06-20", -15_000, "Beispiel Werkstatt", Some(repair)),
        ],
    );
    let conn = read_only(ready.path()).unwrap();
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Testkategorie Auto", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was kostete das Auto?")).unwrap();
    assert_eq!(back.choosing, Some(Choosing::Several));
    let things: Vec<Option<Thing>> = back.choices.iter().map(|choice| choice.thing).collect();
    assert_eq!(
        things,
        [
            Some(Thing::Category(insurance)),
            Some(Thing::Category(repair))
        ]
    );
}

#[test]
fn a_category_and_a_party_of_the_same_words_are_both_named_and_not_asked_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let archive = ready.connection();
    let bread = category(archive, "Testkategorie Bäckerei");
    let giro = account(archive, GIRO, "Testkonto Giro");
    book(
        archive,
        giro,
        &[
            ("2026-02-03", -24_000, "Beispiel Bäckerei Nord", None),
            ("2026-05-09", -6_000, "Beispiel Bäckerei Süd", None),
            ("2026-06-09", -3_000, "Beispiel Laden", Some(bread)),
        ],
    );
    let conn = read_only(ready.path()).unwrap();
    for tool in ["partei", "kategorie"] {
        let model = the_model_looks_up(
            json!({ "action": "lookup", "tool": tool, "query": "Bäckerei", "year": 2026 }),
        );
        let answered = answer(&conn, &model, &asked("Was ging an die Bäckerei?")).unwrap();
        assert!(
            answered.choices.is_empty(),
            "{tool}: {:?}",
            answered.choices
        );
    }
}

#[test]
fn two_accounts_of_one_word_are_asked_back_each_with_its_iban() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let archive = ready.connection();
    let giro = account(archive, GIRO, "Testkonto Giro");
    let savings = account(archive, SAVINGS, "Testkonto Tagesgeld");
    book(
        archive,
        giro,
        &[("2026-03-03", -30_000, "Beispiel Laden", None)],
    );
    book(
        archive,
        savings,
        &[("2026-03-04", -5_000, "Beispiel Laden", None)],
    );
    let conn = read_only(ready.path()).unwrap();
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "buchungen", "account": "Testkonto", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was ging vom Testkonto weg?")).unwrap();
    assert_eq!(
        back.text,
        "„Testkonto“ passt auf mehrere Konten. Welches Konto meinst du?"
    );
    let held: Vec<(&str, &str, Option<Thing>)> = back
        .choices
        .iter()
        .map(|choice| (choice.label.as_str(), choice.detail.as_str(), choice.thing))
        .collect();
    assert_eq!(
        held,
        [
            ("Testkonto Giro", GIRO, Some(Thing::Account(giro))),
            (
                "Testkonto Tagesgeld",
                SAVINGS,
                Some(Thing::Account(savings))
            ),
        ]
    );
}

#[test]
fn a_comparison_of_two_parties_of_one_word_is_asked_back_and_not_given_for_the_most_booked() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(
        dir.path(),
        &[
            ("2025-02-03", -8_000, "Beispiel Bäckerei Nord", None),
            ("2026-02-03", -8_000, "Beispiel Bäckerei Nord", None),
            ("2026-03-03", -8_000, "Beispiel Bäckerei Nord", None),
            ("2025-05-09", -3_000, "Beispiel Bäckerei Süd", None),
            ("2026-05-09", -6_000, "Beispiel Bäckerei Süd", None),
        ],
    );
    let model = the_model_looks_up(json!({
        "action": "lookup", "tool": "vergleich", "query": "Bäckerei", "year": 2026, "other_year": 2025,
    }));
    let back = answer(&conn, &model, &asked("Bäckerei 2026 gegen 2025?")).unwrap();
    assert_eq!(model.prompts().len(), 1);
    let held: Vec<(Option<u32>, Option<i64>)> = back
        .choices
        .iter()
        .map(|choice| (choice.count, choice.cents))
        .collect();
    assert_eq!(held, [(Some(3), Some(24_000)), (Some(2), Some(9_000))]);
    assert_eq!(back.choices[0].first_month.as_deref(), Some("2026-01"));
}

#[test]
fn a_course_of_two_parties_of_one_word_is_asked_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "verlauf", "query": "Bäckerei", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Wie lief die Bäckerei?")).unwrap();
    let labels: Vec<&str> = back
        .choices
        .iter()
        .map(|choice| choice.label.as_str())
        .collect();
    assert_eq!(labels, ["Beispiel Bäckerei Nord", "Beispiel Bäckerei Süd"]);
    assert_eq!(back.choosing, Some(Choosing::One));
}
