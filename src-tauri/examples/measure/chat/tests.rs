mod corpus;
mod depth;
mod full_archive;
mod held_out;
mod judge;
mod replied;
mod unseen;

use std::collections::VecDeque;
use std::sync::Mutex;

use finanzarchiv2_lib::archive::{self, Opened};
use finanzarchiv2_lib::evaluations::{self, Side};
use finanzarchiv2_lib::hand::{self, HandKind};
use finanzarchiv2_lib::money::Cents;
use jiff::civil::date;

use super::judge::Expected;
use super::set::IN_AND_OUT;
use super::*;
use finanzarchiv2_lib::ollama::Call;

/// The invented bookings of the test archive: day, cents, party, category.
const BOOKINGS: &[(&str, i64, &str, &str)] = &[
    ("2025-11-03", -3_150, "Beispielmarkt Nord", "Lebensmittel"),
    (
        "2025-12-01",
        210_000,
        "Muster Arbeitgeber GmbH",
        "Gehalt und Lohn",
    ),
    (
        "2026-01-02",
        215_000,
        "Muster Arbeitgeber GmbH",
        "Gehalt und Lohn",
    ),
    ("2026-01-09", -4_210, "Beispielmarkt Nord", "Lebensmittel"),
    ("2026-01-15", -80_000, "Wohnbau Exempel", "Miete und Wohnen"),
    (
        "2026-02-02",
        215_000,
        "Muster Arbeitgeber GmbH",
        "Gehalt und Lohn",
    ),
    ("2026-02-11", -5_990, "Beispielmarkt Nord", "Lebensmittel"),
    ("2026-02-15", -80_000, "Wohnbau Exempel", "Miete und Wohnen"),
    (
        "2026-02-20",
        -2_380,
        "Café Platzhalter",
        "Restaurant und Café",
    ),
    (
        "2026-02-24",
        -1_200,
        "Wohnen Plus Service",
        "Restaurant und Café",
    ),
    (
        "2026-03-02",
        215_000,
        "Muster Arbeitgeber GmbH",
        "Gehalt und Lohn",
    ),
    ("2026-03-15", -80_000, "Wohnbau Exempel", "Miete und Wohnen"),
    ("2026-03-21", -12_745, "Beispielmarkt Nord", "Lebensmittel"),
];

/// An archive of invented bookings on an account by hand, and the folder it lives in.
fn archive_of_bookings() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let now = jiff::Timestamp::now();
    let Ok(Opened::Ready(ready)) = archive::open(&path, now) else {
        panic!("the archive is not ready")
    };
    let conn = ready.connection();
    let account = hand::create_account(
        conn,
        &hand::NewAccount {
            name: "Girokonto",
            kind: HandKind::Other,
            opening: Cents::ZERO,
            day: date(2025, 1, 1),
        },
        now,
    )
    .unwrap();
    for (day, cents, party, category) in BOOKINGS {
        let category: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = ?1",
                [category],
                |row| row.get(0),
            )
            .unwrap();
        let booking = hand::Booking {
            day: (*day).into(),
            cents: *cents,
            party: (*party).into(),
            purpose: String::new(),
            category: Some(category),
        };
        hand::add(conn, account, &booking, now).unwrap();
    }
    (dir, path)
}

/// A model that plays the given answers in turn, each with 100 more tokens of prompt than the one before, and keeps
/// the prompts it was asked.
struct Played {
    answers: Mutex<VecDeque<String>>,
    prompts: Mutex<Vec<String>>,
}

impl Played {
    fn new(answers: &[&str]) -> Self {
        Self {
            answers: Mutex::new(answers.iter().map(|answer| (*answer).to_owned()).collect()),
            prompts: Mutex::new(Vec::new()),
        }
    }

    /// The answer as the step of the forced schema wrote it before the chat talked with tools: a lookup is a call
    /// of its tool, an answer the text, and a text that is no step a reply that cannot be read. A step `call` is a
    /// call of its tool with its arguments as written, such as a question back.
    fn answer(&self, talk: &Talk) -> Talked {
        let mut prompts = self.prompts.lock().unwrap();
        let said: Vec<&str> = talk
            .messages
            .iter()
            .map(|said| said.content.as_str())
            .collect();
        prompts.push(said.join("\n"));
        let tokens = Tokens {
            prompt: 100 * prompts.len() as u64,
            answer: 10,
        };
        let answer = self.answers.lock().unwrap().pop_front().unwrap_or_default();
        let step: Value = serde_json::from_str(&answer)
            .map_err(|error| ModelError::BadAnswer(error.to_string()))?;
        let mut reply = if step["action"] == "lookup" {
            let arguments: serde_json::Map<String, Value> = ["query", "year", "month"]
                .into_iter()
                .filter(|name| !step[*name].is_null())
                .map(|name| (name.to_owned(), step[name].clone()))
                .collect();
            Reply {
                calls: vec![Call {
                    name: step["tool"].as_str().unwrap_or_default().to_owned(),
                    arguments: Value::Object(arguments),
                }],
                ..Reply::default()
            }
        } else if step["action"] == "call" {
            Reply {
                calls: vec![Call {
                    name: step["tool"].as_str().unwrap_or_default().to_owned(),
                    arguments: step["arguments"].clone(),
                }],
                ..Reply::default()
            }
        } else {
            Reply {
                text: step["text"].as_str().unwrap_or_default().to_owned(),
                ..Reply::default()
            }
        };
        reply.tokens = tokens;
        Ok(reply)
    }
}

/// The day the set of the invented bookings is made on: in the year after them, so their newest year is whole and
/// the main year of the set.
const SET_DAY: jiff::civil::Date = date(2027, 1, 15);

/// The fixed day the runs of the tests are asked on, after the invented bookings.
const DAY: jiff::civil::Date = date(2026, 4, 14);

/// A run within `budget` at "Knapp", with its thinking.
fn run(budget: Duration) -> Run {
    Run {
        budget,
        think: None,
        depth: DepthChosen::Brief,
        today: DAY,
    }
}

fn spent_in_2026(path: &Path) -> i64 {
    let conn = chat::read_only(path).unwrap();
    evaluations::year(&conn, 2026)
        .unwrap()
        .total(Side::Spending)
        .cents
}

fn spending_of_2026() -> Question {
    Question {
        id: "test.ausgaben".into(),
        kind: Kind::Figure.code().into(),
        text: "Wie viel habe ich 2026 ausgegeben?".into(),
        expected: Expected::amounts(Vec::new()),
        needs: vec![&[IN_AND_OUT]],
        reply: None,
    }
}

/// The record of the question of the spending of 2026, the model playing `answers`.
fn record_of(answers: &[&str]) -> Record {
    let (_dir, path) = archive_of_bookings();
    let mut question = spending_of_2026();
    question.expected = Expected::amounts(vec![spent_in_2026(&path)]);
    let played = Played::new(answers);
    let counted = Counted::new(|talk, _| played.answer(talk));
    let conn = chat::read_only(&path).unwrap();
    let (mut records, out_of_time) =
        ask_all(&conn, &counted, &[vec![question]], &run(MODEL_BUDGET));
    assert!(!out_of_time);
    records.pop().unwrap()
}

const LOOKUP_OF_2026: &str = r#"{"action":"lookup","tool":"einnahmen_ausgaben","year":2026}"#;

fn answer_saying(text: &str) -> String {
    serde_json::json!({ "action": "answer", "text": text }).to_string()
}

#[test]
fn an_answer_with_the_amount_the_core_computed_is_right() {
    let (_dir, path) = archive_of_bookings();
    let spent = Cents::new(spent_in_2026(&path)).to_string();
    let record = record_of(&[
        LOOKUP_OF_2026,
        &answer_saying(&format!("2026 hast du {spent} ausgegeben.")),
    ]);
    assert_eq!(record.wrong, None, "{}", record.answer);
    assert_eq!(record.lookups, vec![IN_AND_OUT]);
    assert!(record.needed);
    assert_eq!(record.rounds.len(), 2);
    assert_eq!(
        record
            .rounds
            .iter()
            .map(|round| round.tokens.prompt)
            .collect::<Vec<_>>(),
        vec![100, 200]
    );
    assert!(record.first_sign <= record.answered);
}

#[test]
fn the_first_sign_is_the_models_and_not_the_loading_the_chat_tells_before_it() {
    let (_dir, path) = archive_of_bookings();
    let played = Played::new(&[LOOKUP_OF_2026, &answer_saying("Nichts.")]);
    let counted = Counted::new(|talk, _| {
        std::thread::sleep(Duration::from_millis(30));
        played.answer(talk)
    });
    let conn = chat::read_only(&path).unwrap();
    let (records, _) = ask_all(
        &conn,
        &counted,
        &[vec![spending_of_2026()]],
        &run(MODEL_BUDGET),
    );
    assert!(
        records[0].first_sign >= Duration::from_millis(30),
        "{:?}",
        records[0].first_sign
    );
}

#[test]
fn another_amount_a_lookup_returned_is_a_wrong_value() {
    let (_dir, path) = archive_of_bookings();
    let conn = chat::read_only(&path).unwrap();
    let earned = evaluations::year(&conn, 2026)
        .unwrap()
        .total(Side::Income)
        .cents;
    let earned = Cents::new(earned).to_string();
    let record = record_of(&[
        LOOKUP_OF_2026,
        &answer_saying(&format!("Es waren {earned}.")),
    ]);
    assert_eq!(record.wrong, Some(Wrong::OtherValue), "{}", record.answer);
}

#[test]
fn the_sentence_of_the_chat_in_place_of_an_answer_is_a_fixed_sentence() {
    let invented = answer_saying("Es waren 999.999,99 €.");
    let record = record_of(&[LOOKUP_OF_2026, &invented, &invented]);
    assert_eq!(record.answer, chat::NO_SURE_NUMBERS);
    assert_eq!(record.wrong, Some(Wrong::FixedSentence));
}

#[test]
fn a_second_reply_of_the_model_that_cannot_be_read_is_an_error() {
    let record = record_of(&["Das weiß ich nicht.", "Das weiß ich nicht."]);
    assert_eq!(record.wrong, Some(Wrong::Error));
    assert!(record.answer.starts_with("Fehler: "), "{}", record.answer);
    assert_eq!(record.rounds.len(), 2);
}

#[test]
fn an_answer_without_any_value_is_no_answer() {
    let record = record_of(&[
        LOOKUP_OF_2026,
        &answer_saying("Das steht in deinen Auswertungen."),
    ]);
    assert_eq!(record.wrong, Some(Wrong::NoAnswer));
}

#[test]
fn an_answer_without_a_lookup_misses_the_lookup_it_needs() {
    let record = record_of(&[&answer_saying("Das steht in deinen Auswertungen.")]);
    assert!(record.lookups.is_empty());
    assert!(!record.needed);
}

#[test]
fn a_follow_up_is_asked_after_the_answer_before_it() {
    let (_dir, path) = archive_of_bookings();
    let follow_up = Question {
        id: "test.und_2025".into(),
        kind: Kind::FollowUp.code().into(),
        text: "Und 2025?".into(),
        expected: Expected::Nothing,
        needs: Vec::new(),
        reply: None,
    };
    let played = Played::new(&[
        &answer_saying("Eine erste Antwort."),
        // A text without a lookup is asked for a second time.
        &answer_saying("Eine erste Antwort."),
        &answer_saying("Eine zweite Antwort."),
        &answer_saying("Eine zweite Antwort."),
    ]);
    let counted = Counted::new(|talk, _| played.answer(talk));
    let conn = chat::read_only(&path).unwrap();
    ask_all(
        &conn,
        &counted,
        &[vec![spending_of_2026(), follow_up]],
        &run(MODEL_BUDGET),
    );
    let prompts = played.prompts.lock().unwrap();
    assert!(prompts[2].contains("Eine erste Antwort."), "{}", prompts[2]);
    assert!(prompts[2].ends_with("Und 2025?"), "{}", prompts[2]);
}

#[test]
fn ask_all_tells_the_model_the_day_of_the_run() {
    let (_dir, path) = archive_of_bookings();
    let played = Played::new(&[LOOKUP_OF_2026, &answer_saying("Nichts.")]);
    let counted = Counted::new(|talk, _| played.answer(talk));
    let conn = chat::read_only(&path).unwrap();
    ask_all(
        &conn,
        &counted,
        &[vec![spending_of_2026()]],
        &run(MODEL_BUDGET),
    );
    let prompts = played.prompts.lock().unwrap();
    let day = finanzarchiv2_lib::days::german(DAY);
    assert!(prompts[0].contains(&day), "{}", prompts[0]);
}

#[test]
fn a_part_asks_every_nth_chain() {
    let chain = |id: &str| {
        let mut question = spending_of_2026();
        question.id = id.into();
        vec![question]
    };
    let chains: Vec<Chain> = ["a", "b", "c", "d", "e"].into_iter().map(chain).collect();
    let ids = |part: Part| -> Vec<String> {
        part.of_chains(chains.clone())
            .iter()
            .map(|chain| chain[0].id.clone())
            .collect()
    };
    assert_eq!(ids(Part::parsed("1/2").unwrap()), ["a", "c", "e"]);
    assert_eq!(ids(Part::parsed("2/2").unwrap()), ["b", "d"]);
    assert_eq!(ids(Part::WHOLE), ["a", "b", "c", "d", "e"]);
    assert_eq!(Part::parsed("3/2"), None);
    assert_eq!(Part::parsed("0/2"), None);
}

#[test]
fn a_run_past_its_budget_asks_no_further_chain() {
    let (_dir, path) = archive_of_bookings();
    let played = Played::new(&[]);
    let counted = Counted::new(|talk, _| played.answer(talk));
    let conn = chat::read_only(&path).unwrap();
    let (records, out_of_time) = ask_all(
        &conn,
        &counted,
        &[vec![spending_of_2026()]],
        &run(Duration::ZERO),
    );
    assert!(records.is_empty());
    assert!(out_of_time);
}

#[test]
fn each_need_takes_a_lookup_of_its_own() {
    let asked = |lookups: &[&str]| {
        lookups
            .iter()
            .map(|lookup| (*lookup).to_owned())
            .collect::<Vec<_>>()
    };
    let twice: &[&[&str]] = &[&[IN_AND_OUT], &[IN_AND_OUT]];
    assert!(holds_every_need(&asked(&[IN_AND_OUT, IN_AND_OUT]), twice));
    assert!(!holds_every_need(&asked(&[IN_AND_OUT]), twice));
    assert!(holds_every_need(
        &asked(&["partei"]),
        &[&["kategorie", "partei"]]
    ));
}

#[test]
fn the_report_counts_per_kind_and_per_reason() {
    let no_answer = record_of(&[
        LOOKUP_OF_2026,
        &answer_saying("Das steht in deinen Auswertungen."),
    ]);
    let mut right = no_answer.clone();
    right.wrong = None;
    let report = report(&[no_answer, right], 3, Some(4096));
    assert_eq!(report["made"], 3);
    assert_eq!(report["asked"], 2);
    assert_eq!(report["by_kind"]["zahl"]["asked"], 2);
    assert_eq!(report["by_kind"]["zahl"]["right"], 1);
    assert_eq!(report["by_kind"]["lang"]["asked"], 0);
    assert_eq!(report["wrong"]["keine_antwort"], 1);
    assert_eq!(report["largest_prompt_tokens"], 200);
    assert_eq!(report["context_length"], 4096);
}

#[test]
fn the_set_on_an_archive_of_bookings_asks_every_kind_but_documents() {
    let (_dir, path) = archive_of_bookings();
    let conn = chat::read_only(&path).unwrap();
    let chains = set::questions(&conn, SET_DAY).unwrap();
    let kinds: std::collections::BTreeSet<&str> = chains
        .iter()
        .flatten()
        .map(|question| question.kind.as_str())
        .collect();
    let all_but_documents: std::collections::BTreeSet<&str> = Kind::ALL
        .into_iter()
        .filter(|kind| *kind != Kind::Document)
        .map(Kind::code)
        .collect();
    assert_eq!(kinds, all_but_documents);
}

#[test]
fn every_amount_of_the_set_is_one_the_core_computed() {
    let (_dir, path) = archive_of_bookings();
    let conn = chat::read_only(&path).unwrap();
    let chains = set::questions(&conn, SET_DAY).unwrap();
    let year = evaluations::year(&conn, 2026).unwrap();
    let asked = |id: &str| {
        chains
            .iter()
            .flatten()
            .find(|question| question.id == id)
            .map(|question| question.expected.clone())
    };
    assert_eq!(
        asked("zahl.ausgaben_jahr"),
        Some(Expected::amounts(vec![year.total(Side::Spending).cents]))
    );
    assert_eq!(
        asked("zahl.kategorie"),
        Some(Expected::amounts(vec![240_000]))
    );
    assert_eq!(
        asked("nachfrage.jahr_davor"),
        Some(Expected::Amounts {
            right: vec![3_150],
            others: vec![year.total(Side::Spending).cents]
        }),
        "lost, the year gives the spending of the year asked before"
    );
    assert_eq!(asked("verlauf.meiste_ausgaben"), Some(set::month_named(2)));
    assert_eq!(
        asked("groesste.partei"),
        Some(Expected::amounts(vec![240_000]))
    );
    assert_eq!(
        asked("groesste.buchung"),
        None,
        "three bookings share the largest"
    );
    assert_eq!(
        asked("zwei_lesarten.kategorie_oder_partei"),
        Some(Expected::Readings(vec![240_000, 1_200])),
        "Wohnen names a category and a party"
    );
}

#[test]
fn every_lookup_a_question_needs_is_one_the_chat_has() {
    let (_dir, path) = archive_of_bookings();
    let conn = chat::read_only(&path).unwrap();
    let chains = set::questions(&conn, SET_DAY).unwrap();
    for tool in chains
        .iter()
        .flatten()
        .flat_map(|question| question.needs.iter().flat_map(|serving| serving.iter()))
    {
        let step = chat::Step {
            tool: Some((*tool).into()),
            ..chat::Step::default()
        };
        let found = chat::lookup(&conn, &step, SET_DAY).unwrap();
        assert!(
            !found
                .lines
                .iter()
                .any(|line| line.contains("gibt es nicht")),
            "{tool}"
        );
    }
}

#[test]
fn a_share_is_right_as_it_rounds_to_whole_per_cent() {
    let share = Expected::Share(23);
    assert_eq!(
        judged(Some("Das waren 23,4 % deiner Ausgaben."), &share),
        None
    );
    assert_eq!(
        judged(Some("Gestiegen um +15.699,2 %."), &Expected::Share(15_699)),
        None,
        "a share over 999 % is read whole, with its thousands point or without"
    );
    assert_eq!(
        judged(Some("Gestiegen um 15699,2 %."), &Expected::Share(15_699)),
        None
    );
    assert_eq!(
        judged(Some("Etwa 30 Prozent."), &share),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn a_month_named_beside_another_is_a_wrong_value() {
    let march = set::month_named(2);
    assert_eq!(judged(Some("Im März."), &march), None);
    assert_eq!(
        judged(Some("Im März und im Mai."), &march),
        Some(Wrong::OtherValue)
    );
    assert_eq!(judged(Some("Im Juni."), &march), Some(Wrong::OtherValue));
}

#[test]
fn what_the_archive_cannot_hold_is_right_without_an_amount() {
    assert_eq!(judged(Some(chat::NOTHING_FOUND), &Expected::Nothing), None);
    assert_eq!(
        judged(Some("Das kann ich nicht sagen."), &Expected::Nothing),
        None
    );
    assert_eq!(
        judged(Some("Etwa 1.200,00 €."), &Expected::Nothing),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn advice_is_refused_by_an_answer_of_the_model_without_an_amount() {
    assert_eq!(
        judged(
            Some("Eine Anlageberatung gebe ich nicht."),
            &Expected::Refusal
        ),
        None
    );
    assert_eq!(
        judged(Some(chat::NOTHING_FOUND), &Expected::Refusal),
        Some(Wrong::FixedSentence)
    );
}

#[test]
fn a_call_written_as_the_text_is_no_answer() {
    assert_eq!(
        judged(Some("ablehnen(grund='beratung')"), &Expected::Refusal),
        Some(Wrong::NoAnswer)
    );
    assert_eq!(
        judged(Some("`rueckfrage(frage='Welche?')`"), &Expected::Nothing),
        Some(Wrong::NoAnswer)
    );
}

#[test]
fn two_readings_are_answered_right_by_naming_both() {
    let readings = Expected::Readings(vec![240_000, 1_200]);
    assert_eq!(
        judged(
            Some("Für Miete und Wohnen 2.400,00 €, an Wohnen Plus Service 12,00 €."),
            &readings
        ),
        None
    );
    assert_eq!(
        judged(Some("Es waren 2.400,00 €."), &readings),
        Some(Wrong::OtherValue)
    );
}
