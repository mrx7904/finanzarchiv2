//! The question back of the app: where the words of a question name several things of the archive whose answers lie
//! clearly apart, the question ends with them as choices, each with what it holds, and the model is asked once.

use super::*;
use crate::chat::lookups::Span;

pub(super) const GIRO: &str = "DE89370400440532013000";
const SAVINGS: &str = "GB82WEST12345698765432";

/// Books each of day, cents, other side and category on `account`, with the other side as its party.
pub(super) fn book(conn: &Connection, account: i64, bookings: &[(&str, i64, &str, Option<i64>)]) {
    for (day, cents, other, category) in bookings {
        book_for(conn, account, &[(day, *cents, other, "Test", *category)]);
    }
}

/// Books each of day, cents, other side, purpose and category on `account`, with the other side as its party.
pub(super) fn book_for(
    conn: &Connection,
    account: i64,
    bookings: &[(&str, i64, &str, &str, Option<i64>)],
) {
    for (day, cents, other, purpose, category) in bookings {
        let party = crate::parties::party_of(conn, other, None, testing::t0()).unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id, category_id) VALUES (?1, 0, ?2, ?3, 'Buchung', ?4, ?5, ?6, ?7)",
            params![account, day, cents, other, purpose, party, category],
        )
        .unwrap();
    }
}

pub(super) fn category(conn: &Connection, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, 'out', 99)",
        [name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

pub(super) fn account(conn: &Connection, iban: &str, name: &str) -> i64 {
    let id = crate::statements::account_of(conn, iban, None, testing::t0()).unwrap();
    conn.execute(
        "UPDATE accounts SET name = ?2 WHERE id = ?1",
        params![id, name],
    )
    .unwrap();
    id
}

/// An archive of `bookings` on one account, and a connection to it that cannot write.
pub(super) fn archive_of(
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
pub(super) const BAKERIES: [(&str, i64, &str, Option<i64>); 4] = [
    ("2026-02-03", -8_000, "Beispiel Bäckerei Nord", None),
    ("2026-03-03", -8_000, "Beispiel Bäckerei Nord", None),
    ("2026-04-03", -8_000, "Beispiel Bäckerei Nord", None),
    ("2026-05-09", -6_000, "Beispiel Bäckerei Süd", None),
];

pub(super) fn the_model_looks_up(call: Value) -> Scripted {
    Scripted::new(&[
        call,
        json!({ "action": "answer", "text": "Das habe ich gefunden." }),
    ])
}

pub(super) fn party_id(conn: &Connection, name: &str) -> i64 {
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
    assert!(next.prompts()[0].contains("- Beispiel Bäckerei Süd: Ausgaben 60,00 € in 1 Buchung"));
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
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &[
            "Testkategorie Bäckerei Brot",
            "Testkategorie Bäckerei Kuchen",
        ],
        &[
            (
                "2026-02-03",
                -24_000,
                "Beispiel Bäckerei Nord",
                "Test",
                Some(0),
            ),
            (
                "2026-05-09",
                -6_000,
                "Beispiel Bäckerei Süd",
                "Test",
                Some(1),
            ),
        ],
    );
    let calls = [
        json!({ "tool": "partei" }),
        json!({ "tool": "kategorie" }),
        json!({ "tool": "vergleich", "other_year": 2025 }),
        json!({ "tool": "verlauf" }),
    ];
    for mut call in calls {
        let tool = call["tool"].clone();
        call["action"] = json!("lookup");
        call["query"] = json!("Bäckerei");
        call["year"] = json!(2026);
        let model = the_model_looks_up(call);
        let answered = answer(&conn, &model, &asked("Was ging an die Bäckerei?")).unwrap();
        assert!(
            answered.choices.is_empty(),
            "{tool}: two categories and two parties of the words, {:?}",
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
    assert_eq!(
        held,
        [(Some(2), Some(16_000)), (Some(1), Some(6_000))],
        "the sums of the later year, whose months the choices carry"
    );
    let months: Vec<(Option<&str>, Option<&str>)> = back
        .choices
        .iter()
        .map(|choice| (choice.first_month.as_deref(), choice.last_month.as_deref()))
        .collect();
    assert_eq!(months, [(Some("2026-01"), Some("2026-12")); 2]);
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

/// A booking of day, cents, other side, purpose and the index of its category among those named.
pub(super) type Booked = (&'static str, i64, &'static str, &'static str, Option<usize>);

/// The archive of `bookings` on one account with the categories named, and their ids in their order.
pub(super) fn with_categories(
    dir: &std::path::Path,
    categories: &[&str],
    bookings: &[Booked],
) -> (archive::Archive, Connection, Vec<i64>) {
    let ready = testing::ready_at(dir);
    let archive = ready.connection();
    let ids: Vec<i64> = categories
        .iter()
        .map(|name| category(archive, name))
        .collect();
    let giro = account(archive, GIRO, "Testkonto Giro");
    let booked: Vec<_> = bookings
        .iter()
        .map(|(day, cents, other, purpose, at)| {
            (*day, *cents, *other, *purpose, at.map(|at| ids[at]))
        })
        .collect();
    book_for(archive, giro, &booked);
    let conn = read_only(ready.path()).unwrap();
    (ready, conn, ids)
}

/// A category of the bookings of a subject as a choice of 2026, summed over the bookings of "Auto".
fn of_2026(label: &str, id: i64, count: u32, cents: i64) -> Choice {
    Choice {
        label: label.into(),
        detail: String::new(),
        count: Some(count),
        cents: Some(cents),
        sides: Some(ChoiceSides {
            spending: Some(cents),
            income: None,
        }),
        within: Some(BookingsWanted::of_words("Auto", Some(Span::year(2026)))),
        by: By::App,
        thing: Some(Thing::Category(id)),
        first_month: Some("2026-01".into()),
        last_month: Some("2026-12".into()),
        preselected: false,
    }
}

#[test]
fn a_word_in_bookings_of_three_categories_gives_a_choice_of_several_with_their_sums() {
    let dir = tempfile::tempdir().unwrap();
    let (insurer, garage, fuel) = (
        "Beispiel Versicherer",
        "Beispiel Werkstatt",
        "Beispiel Tankstelle",
    );
    let (_ready, conn, ids) = with_categories(
        dir.path(),
        &[
            "Testkategorie Versicherung",
            "Testkategorie Werkstatt",
            "Testkategorie Tanken",
        ],
        &[
            ("2026-01-10", -20_000, insurer, "Auto Versicherung", Some(0)),
            ("2026-07-10", -20_000, insurer, "Auto Versicherung", Some(0)),
            ("2026-03-11", -15_000, garage, "Auto Inspektion", Some(1)),
            ("2026-02-12", -2_000, fuel, "Auto Tanken", Some(2)),
            ("2026-04-12", -2_000, fuel, "Auto Tanken", Some(2)),
            ("2026-06-12", -2_000, fuel, "Auto Tanken", Some(2)),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Auto", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was kostet mich das Auto?")).unwrap();
    assert_eq!(model.prompts().len(), 1);
    assert_eq!(
        back.text,
        "„Auto“ steht in Buchungen mehrerer Kategorien. Welche meinst du?"
    );
    assert_eq!(back.choosing, Some(Choosing::Several));
    assert_eq!(
        back.choices,
        [
            of_2026("Testkategorie Versicherung", ids[0], 2, 40_000),
            of_2026("Testkategorie Werkstatt", ids[1], 1, 15_000),
            of_2026("Testkategorie Tanken", ids[2], 3, 6_000),
        ]
    );
    assert_eq!(back.steps.len(), 2, "the lookup and the search by words");
}

#[test]
fn a_party_asked_by_the_words_of_a_category_is_looked_up_as_that_category_without_a_question_back()
{
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &["Testkategorie Garten", "Testkategorie Baumarkt"],
        &[
            (
                "2026-04-10",
                -12_000,
                "Beispiel Pflanzenhof",
                "Gartenpflanzen",
                Some(0),
            ),
            (
                "2026-05-10",
                -8_000,
                "Beispiel Baumarkt",
                "Gartenschlauch",
                Some(1),
            ),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Garten", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging für den Garten weg?")).unwrap();
    assert!(answered.choices.is_empty(), "{:?}", answered.choices);
    let tools: Vec<&str> = answered
        .steps
        .iter()
        .map(|step| step.tool.as_str())
        .collect();
    assert_eq!(tools, ["Partner", "Kategorie"]);
    assert_eq!(answered.text, "Das habe ich gefunden.");
}

#[test]
fn a_category_asked_by_the_words_of_a_party_is_looked_up_as_that_party_without_a_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &["Testkategorie Lebensmittel", "Testkategorie Haushalt"],
        &[
            ("2026-02-10", -54_000, "Beispiel Markt", "Einkauf", Some(0)),
            ("2026-03-10", -6_000, "Beispiel Markt", "Einkauf", Some(1)),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Markt", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging an den Markt?")).unwrap();
    assert!(answered.choices.is_empty(), "{:?}", answered.choices);
    let tools: Vec<&str> = answered
        .steps
        .iter()
        .map(|step| step.tool.as_str())
        .collect();
    assert_eq!(tools, ["Kategorie", "Partner"]);
    assert!(model.prompts()[1].contains("Als Partner:"));
}

#[test]
fn a_question_that_names_a_choice_by_its_whole_name_takes_it_without_a_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let question = "Was ging an die beispiel baeckerei süd?";
    let answered = answer(
        &conn,
        &model,
        &asked(&question.replace("baeckerei", "Bäckerei")),
    )
    .unwrap();
    assert!(answered.choices.is_empty(), "{:?}", answered.choices);
    assert!(model.prompts()[1].contains("Gemeint ist: Beispiel Bäckerei Süd"));
    assert_eq!(answered.text, "Das habe ich gefunden.");
}

#[test]
fn a_thing_the_question_takes_is_told_alone_not_beside_every_choice_it_was_taken_from() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    answer(
        &conn,
        &model,
        &asked("Was ging an die Beispiel Bäckerei Süd?"),
    )
    .unwrap();
    let told = &model.prompts()[1];
    assert!(!told.contains("passt auf mehrere"), "{told}");
    assert!(
        told.contains("Gemeint ist: Beispiel Bäckerei Süd\n- Beispiel Bäckerei Süd"),
        "{told}"
    );
}

#[test]
fn a_word_in_bookings_of_several_parties_without_a_category_gives_a_choice_of_the_parties() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &[],
        &[
            (
                "2026-04-10",
                -10_000,
                "Beispiel Laden Nord",
                "Geschenk",
                None,
            ),
            ("2026-05-10", -5_000, "Beispiel Laden Süd", "Geschenk", None),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Geschenk", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was gab ich für Geschenke aus?")).unwrap();
    assert_eq!(
        back.text,
        "„Geschenk“ steht in Buchungen mehrerer Partner. Welche meinst du?"
    );
    let labels: Vec<&str> = back
        .choices
        .iter()
        .map(|choice| choice.label.as_str())
        .collect();
    assert_eq!(labels, ["Beispiel Laden Nord", "Beispiel Laden Süd"]);
}

#[test]
fn a_word_in_bookings_of_one_category_is_answered_without_a_question_back_of_its_parties() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &["Testkategorie Garten"],
        &[
            (
                "2026-04-10",
                -12_000,
                "Beispiel Pflanzenhof",
                "Blumen",
                Some(0),
            ),
            (
                "2026-05-10",
                -8_000,
                "Beispiel Gärtnerei",
                "Blumen",
                Some(0),
            ),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Blumen", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was kosteten die Blumen?")).unwrap();
    assert!(answered.choices.is_empty());
    assert_eq!(answered.text, "Das habe ich gefunden.");
}

#[test]
fn a_choice_counts_the_bookings_of_both_sides_and_names_each_side() {
    let dir = tempfile::tempdir().unwrap();
    let mut bakeries = BAKERIES.to_vec();
    bakeries.push(("2026-06-01", 2_000, "Beispiel Bäckerei Nord", None));
    let (_ready, conn) = archive_of(dir.path(), &bakeries);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was ging an die Bäckerei?")).unwrap();
    let told = Turn::of("Was ging an die Bäckerei?", &back).answer;
    assert!(
        told.contains(
            "- Beispiel Bäckerei Nord: 4 Buchungen, Ausgaben 240,00 €, Einnahmen 20,00 €"
        ),
        "{told}"
    );
}

#[test]
fn an_account_filled_only_by_moves_is_a_choice_by_them() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let archive = ready.connection();
    let giro = account(archive, GIRO, "Testkonto Giro");
    let savings = account(archive, SAVINGS, "Testkonto Tagesgeld");
    book(
        archive,
        giro,
        &[
            ("2026-03-03", -20_000, "Beispiel Laden", None),
            ("2026-03-05", -50_000, "Testkonto Tagesgeld", None),
        ],
    );
    let moved_out = archive.last_insert_rowid();
    book(
        archive,
        savings,
        &[("2026-03-05", 50_000, "Testkonto Giro", None)],
    );
    archive
        .execute(
            "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.test:1', '{}', 'x')",
            params![moved_out, archive.last_insert_rowid()],
        )
        .unwrap();
    let conn = read_only(ready.path()).unwrap();
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "buchungen", "account": "Testkonto", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was lief über das Testkonto?")).unwrap();
    let held: Vec<(Option<Thing>, Option<u32>)> = back
        .choices
        .iter()
        .map(|choice| (choice.thing, choice.count))
        .collect();
    assert_eq!(
        held,
        [
            (Some(Thing::Account(giro)), Some(2)),
            (Some(Thing::Account(savings)), Some(1))
        ]
    );
}

/// Three shops of one name: 500,00 €, 300,00 € and 8,00 €, the last under the bound of a choice.
const SHOPS: [(&str, i64, &str, Option<i64>); 3] = [
    ("2026-02-03", -50_000, "Beispiel Laden", None),
    ("2026-03-03", -30_000, "Beispiel Laden Nord", None),
    ("2026-04-03", -800, "Beispiel Laden Süd", None),
];

#[test]
fn a_question_that_names_a_thing_under_the_bound_takes_that_thing() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &SHOPS);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Beispiel Laden", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging an Beispiel Laden Süd?")).unwrap();
    assert!(answered.choices.is_empty(), "{:?}", answered.choices);
    assert!(
        model.prompts()[1].contains("Gemeint ist: Beispiel Laden Süd"),
        "{}",
        model.prompts()[1]
    );
}

#[test]
fn a_question_that_names_two_things_in_full_is_asked_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &SHOPS);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Beispiel Laden", "year": 2026 }),
    );
    let back = answer(
        &conn,
        &model,
        &asked("Vergleiche Beispiel Laden mit Beispiel Laden Nord"),
    )
    .unwrap();
    assert_eq!(model.prompts().len(), 1, "the card ends the question");
    assert_eq!(back.choices.len(), 2);
}

#[test]
fn a_category_without_a_booking_in_the_span_is_not_looked_up_as_a_party() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &["Testkategorie Markt", "Testkategorie Lebensmittel"],
        &[
            ("2025-02-10", -5_000, "Beispiel Händler", "Einkauf", Some(0)),
            ("2026-02-10", -54_000, "Beispiel Markt", "Einkauf", Some(1)),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Markt", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging 2026 für Markt weg?")).unwrap();
    let tools: Vec<&str> = answered
        .steps
        .iter()
        .map(|step| step.tool.as_str())
        .collect();
    assert_eq!(tools, ["Kategorie", "Buchungen"]);
}

#[test]
fn words_the_other_kind_finds_nothing_of_are_looked_up_in_the_bookings() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, _) = with_categories(
        dir.path(),
        &["Testkategorie Lebensmittel"],
        &[
            ("2025-02-10", -5_000, "Beispiel Markt", "Einkauf", Some(0)),
            (
                "2026-03-10",
                -2_000,
                "Beispiel Bauer",
                "Markt Gemüse",
                Some(0),
            ),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Markt", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging 2026 für Markt weg?")).unwrap();
    let tools: Vec<&str> = answered
        .steps
        .iter()
        .map(|step| step.tool.as_str())
        .collect();
    assert_eq!(tools, ["Kategorie", "Partner", "Buchungen"]);
}

#[test]
fn categories_of_alike_sums_are_all_offered_where_several_may_be_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn, ids) = with_categories(
        dir.path(),
        &[
            "Testkategorie Auto Versicherung",
            "Testkategorie Auto Werkstatt",
            "Testkategorie Auto Pflege",
        ],
        &[
            (
                "2026-01-10",
                -30_000,
                "Beispiel Versicherer",
                "Test",
                Some(0),
            ),
            ("2026-03-11", -29_000, "Beispiel Werkstatt", "Test", Some(1)),
            (
                "2026-05-12",
                -6_000,
                "Beispiel Waschanlage",
                "Test",
                Some(2),
            ),
        ],
    );
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "kategorie", "query": "Testkategorie Auto", "year": 2026 }),
    );
    let back = answer(&conn, &model, &asked("Was kostet das Auto?")).unwrap();
    let things: Vec<Option<Thing>> = back.choices.iter().map(|choice| choice.thing).collect();
    assert_eq!(
        things,
        ids.iter()
            .map(|id| Some(Thing::Category(*id)))
            .collect::<Vec<_>>(),
        "the picks are summed, so none stands for another"
    );
}

#[test]
fn a_comparison_or_course_takes_no_thing_by_its_name_as_its_figures_are_those_of_another() {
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
    let calls = [
        json!({ "tool": "vergleich", "other_year": 2025 }),
        json!({ "tool": "verlauf" }),
    ];
    for mut call in calls {
        let tool = call["tool"].clone();
        call["action"] = json!("lookup");
        call["query"] = json!("Bäckerei");
        call["year"] = json!(2026);
        let model = the_model_looks_up(call);
        let question = "Wie lief die Beispiel Bäckerei Süd 2026 gegen 2025?";
        let back = answer(&conn, &model, &asked(question)).unwrap();
        assert_eq!(model.prompts().len(), 1, "{tool}: the card comes");
        assert_eq!(back.choices.len(), 2, "{tool}");
    }
}

#[test]
fn a_name_the_question_extends_into_another_the_archive_knows_is_not_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(
        dir.path(),
        &[
            ("2026-02-03", -50_000, "Beispiel Laden", None),
            ("2026-03-03", -30_000, "Beispiel Laden Nord", None),
            ("2025-04-03", -2_000, "Beispiel Laden Süd", None),
        ],
    );
    for question in [
        "Was ging 2026 an Beispiel Laden Süd?",
        "Was ging 2026 an Beispiel Laden Sued?",
        "Was ging 2026 an Beispiel Laden West?",
    ] {
        let model = the_model_looks_up(
            json!({ "action": "lookup", "tool": "partei", "query": "Beispiel Laden", "year": 2026 }),
        );
        let back = answer(&conn, &model, &asked(question)).unwrap();
        assert_eq!(model.prompts().len(), 1, "{question}: the card comes");
        assert_eq!(back.choices.len(), 2, "{question}");
    }
}

#[test]
fn a_name_written_without_its_umlaut_is_taken_as_the_lookup_finds_it() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &SHOPS);
    let model = the_model_looks_up(
        json!({ "action": "lookup", "tool": "partei", "query": "Beispiel Laden", "year": 2026 }),
    );
    let answered = answer(&conn, &model, &asked("Was ging an Beispiel Laden Sued?")).unwrap();
    assert!(answered.choices.is_empty(), "{:?}", answered.choices);
    assert!(
        model.prompts()[1].contains("Gemeint ist: Beispiel Laden Süd"),
        "{}",
        model.prompts()[1]
    );
}

#[test]
fn a_name_followed_by_a_word_in_lower_case_is_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &SHOPS);
    for question in [
        "Wie viel habe ich bei Beispiel Laden ausgegeben?",
        "Was hat Beispiel Laden gekostet?",
    ] {
        let model = the_model_looks_up(
            json!({ "action": "lookup", "tool": "partei", "query": "Beispiel Laden", "year": 2026 }),
        );
        let answered = answer(&conn, &model, &asked(question)).unwrap();
        assert!(
            answered.choices.is_empty(),
            "{question}: {:?}",
            answered.choices
        );
        assert!(
            model.prompts()[1].contains("Gemeint ist: Beispiel Laden\n")
                || model.prompts()[1].ends_with("Gemeint ist: Beispiel Laden"),
            "{question}: {}",
            model.prompts()[1]
        );
    }
}
