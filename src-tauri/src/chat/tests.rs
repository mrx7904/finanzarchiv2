use std::sync::Mutex;

use std::collections::BTreeSet;

use super::*;
use crate::archive::{self, Opened};
use crate::ollama::{Reply, Role, Said};
use crate::testing;
use serde_json::{Value, json};

/// A model that plays given steps, written as the forced schema wrote them before the chat talked with tools: a
/// lookup becomes a call of its tool with its arguments, an answer the text.
pub(super) struct Scripted {
    steps: Mutex<Vec<Value>>,
    /// Each turn of the talk as the model was given it: every message joined.
    prompts: Mutex<Vec<String>>,
    /// How many tools each turn offered.
    offered: Mutex<Vec<usize>>,
    settled: std::sync::atomic::AtomicBool,
}

impl Scripted {
    pub(super) fn new(steps: &[Value]) -> Self {
        Self {
            steps: Mutex::new(steps.iter().rev().cloned().collect()),
            prompts: Mutex::new(Vec::new()),
            offered: Mutex::new(Vec::new()),
            settled: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub(super) fn prompts(&self) -> Vec<String> {
        self.prompts.lock().unwrap().clone()
    }

    fn offered(&self) -> Vec<usize> {
        self.offered.lock().unwrap().clone()
    }
}

/// The reply a played step stands for. A step of several lookups (`calls`) is one message with several calls.
fn reply_of(step: &Value) -> Reply {
    let call_of = |step: &Value| {
        let mut arguments = serde_json::Map::new();
        for name in [
            "query",
            "year",
            "month",
            "other_year",
            "other_month",
            "what",
            "count",
            "amounts",
            "grund",
            "frage",
            "auswahl",
        ] {
            if !step[name].is_null() {
                arguments.insert(name.to_owned(), step[name].clone());
            }
        }
        crate::ollama::Call {
            name: step["tool"].as_str().unwrap_or_default().to_owned(),
            arguments: Value::Object(arguments),
        }
    };
    match step["action"].as_str() {
        Some("lookup") => Reply {
            calls: vec![call_of(step)],
            ..Reply::default()
        },
        Some("lookups") => Reply {
            calls: step["calls"]
                .as_array()
                .unwrap()
                .iter()
                .map(call_of)
                .collect(),
            ..Reply::default()
        },
        _ => Reply {
            thinking: step["thinking"].as_str().unwrap_or_default().to_owned(),
            text: step["text"].as_str().unwrap_or_default().to_owned(),
            ..Reply::default()
        },
    }
}

impl LocalModel for Scripted {
    fn name(&self) -> String {
        "scripted".into()
    }

    fn ask(&self, _question: &crate::ollama::Question) -> Result<String, ModelError> {
        Err(ModelError::BadAnswer("the chat talks".into()))
    }

    fn talk(&self, talk: &Talk, on: &mut dyn FnMut(Heard)) -> Result<Reply, ModelError> {
        let said: Vec<&str> = talk
            .messages
            .iter()
            .map(|said| said.content.as_str())
            .collect();
        self.prompts.lock().unwrap().push(said.join(
            "
",
        ));
        self.offered.lock().unwrap().push(talk.tools.len());
        let step = self
            .steps
            .lock()
            .unwrap()
            .pop()
            .ok_or_else(|| ModelError::BadAnswer("no step left".into()))?;
        let reply = reply_of(&step);
        if !reply.thinking.is_empty() {
            on(Heard::Thinking(reply.thinking.clone()));
        }
        if !reply.text.is_empty() {
            on(Heard::Text(reply.text.clone()));
        }
        Ok(reply)
    }

    fn settle(&self) {
        self.settled
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

pub(super) fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// A question without a chat before it and without a range.
pub(super) fn asked(question: &str) -> Asking<'_> {
    Asking {
        question,
        history: &[],
        today: today(),
        range: None,
        think: &THINKING,
    }
}

pub(super) fn today() -> Date {
    jiff::civil::date(2026, 11, 25)
}

fn archive_with_bookings(dir: &std::path::Path) -> (archive::Archive, Connection) {
    let ready = ready(dir);
    let conn = ready.connection();
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    for (day, cents, other, purpose) in [
        (
            "2026-03-28",
            259_440,
            "Beispiel Software GmbH",
            "Gehalt März",
        ),
        (
            "2026-03-01",
            -78_000,
            "Wohnbau Musterstadt eG",
            "Miete März",
        ),
        (
            "2026-03-12",
            -4_995,
            "Beispiel Musikhaus",
            "Gitarrensaiten Bestellung 42",
        ),
    ] {
        let party = crate::parties::party_of(conn, other, None, testing::t0()).unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Buchung', ?4, ?5, ?6)",
            params![account, day, cents, other, purpose, party],
        )
        .unwrap();
    }
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

fn guitar_strings(ready: &archive::Archive) -> i64 {
    ready
        .connection()
        .query_row(
            "SELECT id FROM bookings WHERE purpose LIKE 'Gitarren%'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

fn assign_to_arbeitsmittel(ready: &archive::Archive, booking: i64) {
    crate::taxes::assign(
        ready.connection(),
        crate::taxes::On::Booking(booking),
        &crate::taxes::Assignment {
            category: "arbeitsmittel".into(),
            share_percent: 100,
            refunded_cents: 0,
            labour_cents: None,
        },
        testing::t0(),
    )
    .unwrap();
}

/// An answer with one step, as `add_answer` keeps it.
/// An answer of the archive with its text and its sources alone.
fn answered(text: &str, sources: &[Source]) -> Answer {
    Answer {
        text: text.into(),
        sources: sources.to_vec(),
        lookups: Vec::new(),
        steps: Vec::new(),
        proofs: Vec::new(),
        checked: 0,
        asked: Vec::new(),
        thinking: String::new(),
        found: Vec::new(),
        choices: Vec::new(),
        model: String::new(),
        in_place_of: None,
    }
}

fn proved_answer() -> Answer {
    Answer {
        text: "Für die Gitarrensaiten gingen 49,95 € weg.".into(),
        sources: vec![Source::Booking(7)],
        lookups: vec!["buchungen(Gitarrensaiten, , )".into()],
        steps: vec![StepRun {
            tool: "Buchungen".into(),
            asked: "Gitarrensaiten".into(),
            found: "1 Buchungen, zusammen -49,95 €".into(),
            ms: 3,
            model_ms: 0,
        }],
        proofs: Vec::new(),
        checked: 0,
        asked: Vec::new(),
        thinking: String::new(),
        found: Vec::new(),
        choices: Vec::new(),
        model: String::new(),
        in_place_of: None,
    }
}

#[test]
fn the_lookups_run_on_a_connection_that_cannot_write() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let refused = conn.execute("DELETE FROM bookings", []);
    assert!(refused.is_err());
}

#[test]
fn an_answer_copies_the_amounts_of_its_lookup_and_names_its_sources() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "answer", "text": "Für die Gitarrensaiten gingen 49,95 € weg." }),
    ]);
    let answer = answer(
        &conn,
        &model,
        &asked("Was haben die Gitarrensaiten gekostet?"),
    )
    .unwrap();
    assert_eq!(answer.text, "Für die Gitarrensaiten gingen 49,95 € weg.");
    assert_eq!(answer.sources.len(), 1);
    assert!(matches!(answer.sources[0], Source::Booking(_)));
    assert!(model.prompts()[1].contains("-49,95 €"));
}

#[test]
fn a_miscopied_amount_gets_one_correction_then_the_answer_goes_without_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let corrected = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2026, "month": 3 }),
        json!({ "action": "answer", "text": "Im März kamen 2.594,00 € herein." }),
        json!({ "action": "answer", "text": "Im März kamen 2.594,40 € herein." }),
    ]);
    let answer_one = answer(&conn, &corrected, &asked("Was kam im März herein?")).unwrap();
    assert_eq!(answer_one.text, "Im März kamen 2.594,40 € herein.");
    assert!(corrected.prompts()[2].contains("2.594,00 €"));
    let stubborn = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2026, "month": 3 }),
        json!({ "action": "answer", "text": "Im März kamen 2.594,00 € herein." }),
        json!({ "action": "answer", "text": "Es waren 2.600,00 €." }),
    ]);
    let answer_two = answer(&conn, &stubborn, &asked("Was kam im März herein?")).unwrap();
    assert_eq!(answer_two.text, NO_SURE_NUMBERS);
}

#[test]
fn when_every_lookup_finds_nothing_the_answer_is_the_fixed_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Segelboot" }),
        json!({ "action": "lookup", "tool": "dokumente", "query": "Segelboot" }),
        json!({ "action": "answer", "text": "Das Segelboot kostete sicher viel." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostete das Segelboot?")).unwrap();
    assert_eq!(answer.text, NOTHING_FOUND);
    assert!(answer.sources.is_empty());
}

#[test]
fn a_number_without_a_lookup_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "Du hast 100,00 € ausgegeben." }),
        json!({ "action": "answer", "text": "Es waren 100,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Wie viel habe ich ausgegeben?")).unwrap();
    assert_eq!(answer.text, NO_SURE_NUMBERS);
    assert!(model.prompts()[1].contains("Schlage zuerst nach"));
}

#[test]
fn past_the_last_lookup_the_model_is_offered_no_tool_and_must_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let lookup = json!({ "action": "lookup", "tool": "partei", "query": "Wohnbau", "year": 2026 });
    let mut steps = vec![lookup; MAX_LOOKUPS];
    steps.push(json!({ "action": "answer", "text": "Die Miete ging an Wohnbau Musterstadt." }));
    let model = Scripted::new(&steps);
    let answer = answer(&conn, &model, &asked("Wohin ging die Miete?")).unwrap();
    assert_eq!(answer.lookups.len(), MAX_LOOKUPS);
    assert_eq!(model.offered().last(), Some(&0));
    assert_eq!(answer.text, "Die Miete ging an Wohnbau Musterstadt.");
}

#[test]
fn each_lookup_is_told_as_it_finishes_in_the_order_it_ran() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "partei", "query": "Wohnbau", "year": 2026 }),
        json!({ "action": "lookup", "tool": "partei", "query": "Gitarren", "year": 2026 }),
        json!({ "action": "answer", "text": "Die Miete ging an Wohnbau Musterstadt." }),
    ]);
    let told = std::cell::RefCell::new(Vec::new());
    let on = |heard: Told<'_>| {
        if let Told::StepDone(step) = heard {
            told.borrow_mut().push(step.clone());
        }
    };
    let never = AtomicBool::new(false);
    let heed = Heed {
        on: &on,
        stop: &never,
    };
    let answer = answer_watched(&conn, &model, &asked("Wohin ging die Miete?"), &heed).unwrap();
    let told = told.into_inner();
    assert_eq!(told.len(), 2);
    assert_eq!(
        told, answer.steps,
        "the steps told are the steps kept, in their order"
    );
    assert!(told[0].asked.starts_with("Wohnbau"));
}

#[test]
fn an_answer_on_taxes_carries_the_notice_and_the_history_goes_with_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    let booking = guitar_strings(&ready);
    assign_to_arbeitsmittel(&ready, booking);
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "steuern", "year": 2026 }),
        json!({ "action": "answer", "text": "Für Arbeitsmittel sind 49,95 € gesammelt." }),
    ]);
    let history = vec![Turn {
        question: "Was kam im März herein?".to_owned(),
        answer: "2.594,40 €.".to_owned(),
        found: Vec::new(),
    }];
    let asking = Asking {
        history: &history,
        ..asked("Und für die Steuer?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert!(
        answer.text.ends_with(crate::taxes::CHECK_NOTICE),
        "{}",
        answer.text
    );
    assert!(model.prompts()[0].contains(
        "Was kam im März herein?
2.594,40 €.
Und für die Steuer?"
    ));
}

#[test]
fn an_unknown_category_returns_the_known_ones() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let step = Step {
        tool: Some("kategorie".into()),
        query: Some("Raumfahrt".into()),
        year: Some(2026),
        ..Step::default()
    };
    let found = lookup(&conn, &step, today()).unwrap();
    assert!(found.empty);
    assert!(found.lines[0].contains("Lebensmittel"));
}

#[test]
fn chats_keep_their_history_and_are_deleted_whole() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Was kam im März herein?", testing::t0()).unwrap();
    add_question(conn, chat, "Was kam im März herein?", testing::t0()).unwrap();
    add_answer(
        conn,
        chat,
        &answered("2.594,40 €.", &[Source::Booking(7), Source::Document(3)]),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(chats(conn).unwrap()[0].title, "Was kam im März herein?");
    let kept = messages(conn, chat).unwrap();
    assert_eq!(
        kept[1].sources,
        vec![Source::Booking(7), Source::Document(3)]
    );
    assert_eq!(history(conn, chat).unwrap().len(), 1);
    delete(conn, chat).unwrap();
    assert!(chats(conn).unwrap().is_empty());
    assert!(messages(conn, chat).unwrap().is_empty());
}

#[test]
fn the_amount_check_compares_without_sign() {
    let amounts: BTreeSet<String> = ["1.234,56€".to_owned()].into();
    assert!(unchecked("Es waren 1.234,56 € und -1.234,56 €.", &amounts).is_empty());
    assert_eq!(
        unchecked("Es waren 1.234,50 €.", &amounts),
        vec!["1.234,50€".to_owned()]
    );
}

#[test]
fn every_amount_of_an_answer_has_its_lookup_and_no_mark_stands_for_a_source_not_returned() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2026, "month": 3 }),
        json!({ "action": "answer", "text": "Die Gitarrensaiten kosteten 49,95 €. Im März kamen 2.594,40 € herein." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kosteten die Gitarrensaiten?")).unwrap();
    assert_eq!(answer.steps.len(), 2);
    assert_eq!(
        (answer.steps[0].tool.as_str(), answer.steps[1].tool.as_str()),
        ("Buchungen", "Einnahmen und Ausgaben")
    );
    assert_eq!(answer.checked, 2);
    assert_eq!(
        answer
            .proofs
            .iter()
            .map(|proof| (proof.amount.as_str(), proof.step))
            .collect::<Vec<_>>(),
        [("49,95€", Some(0)), ("2.594,40€", Some(1))]
    );
    let returned = &answer.sources;
    for proof in &answer.proofs {
        assert!(proof.step.is_some_and(|step| step < answer.steps.len()));
        assert!(
            proof.sources.iter().all(|source| returned.contains(source)),
            "{proof:?}"
        );
    }
    assert_eq!(
        answer.proofs[0].sources.len(),
        1,
        "the booking of the strings proves its amount"
    );
    assert_eq!(
        answer
            .asked
            .iter()
            .map(|asked| asked.tool.as_str())
            .collect::<Vec<_>>(),
        ["buchungen"]
    );
}

#[test]
fn a_lookup_outside_the_range_of_the_chat_is_refused_before_it_runs() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2025 }),
        json!({ "action": "answer", "text": "Dazu habe ich nichts." }),
    ]);
    let asking = Asking {
        range: Some(2026),
        think: &THINKING,
        ..asked("Was kam 2025 herein?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(answer.steps[0].found, "außerhalb des Bereichs 2026");
    assert!(model.prompts()[1].contains("außerhalb des Bereichs 2026"));
    assert_eq!(answer.text, NOTHING_FOUND);
}

#[test]
fn a_chat_is_found_by_its_words_pinned_renamed_and_held_to_a_year() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = new_chat(conn, "Was kostete die Miete?", testing::t0()).unwrap();
    add_question(conn, first, "Was kostete die Miete?", testing::t0()).unwrap();
    add_answer(
        conn,
        first,
        &answered("Die Miete kostete 780,00 € im Monat.", &[]),
        testing::t0(),
    )
    .unwrap();
    let second = new_chat(conn, "Gitarrensaiten", testing::t0()).unwrap();
    assert_eq!(search(conn, "miete 780").unwrap(), [first]);
    assert_eq!(search(conn, "gitarre").unwrap(), [second]);
    set_pinned(conn, second, true).unwrap();
    rename(conn, second, "  Musik  ").unwrap();
    rename(conn, first, "   ").unwrap();
    set_range(conn, first, Some(2026)).unwrap();
    let listed = chats(conn).unwrap();
    let pinned = listed.iter().find(|chat| chat.id == second).unwrap();
    assert!(pinned.pinned);
    assert_eq!(pinned.title, "Musik");
    let ranged = listed.iter().find(|chat| chat.id == first).unwrap();
    assert_eq!(
        (ranged.title.as_str(), ranged.range),
        ("Was kostete die Miete?", Some(2026))
    );
}

#[test]
fn every_way_of_writing_an_amount_is_checked() {
    let amounts: BTreeSet<String> = ["1.234,56€".to_owned(), "1.200,00€".to_owned()].into();
    // Each of these names an amount no lookup returned.
    for answer in [
        "Es waren rund 1.300 €.",
        "Es waren 1.234,57 EUR.",
        "Es waren € 99,00.",
        "Es waren 12,50 im Monat.",
        "Es waren 45 Euro.",
    ] {
        assert_eq!(unchecked(answer, &amounts).len(), 1, "{answer}");
    }
    // A year or a count is no amount.
    for answer in [
        "Es waren 1.234,56 € in 2026.",
        "Es waren rund 1.200 €, in 3 Buchungen.",
        "Es waren € 1.234,56.",
    ] {
        assert!(unchecked(answer, &amounts).is_empty(), "{answer}");
    }
}

#[test]
fn an_amount_without_its_thousands_point_is_checked_whole() {
    let only_the_tail: BTreeSet<String> = ["234,56€".to_owned()].into();
    assert_eq!(
        unchecked("Es waren 1234,56 €.", &only_the_tail),
        vec!["1.234,56€".to_owned()]
    );
    let the_whole: BTreeSet<String> = ["1.234,56€".to_owned()].into();
    assert!(unchecked("Es waren 1234,56 €.", &the_whole).is_empty());
}

#[test]
fn a_lookup_the_archive_cannot_run_is_told_as_a_fault_of_the_archive() {
    let no_tables = Connection::open_in_memory().unwrap();
    let model =
        Scripted::new(&[json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" })]);
    let failed = answer(&no_tables, &model, &asked("Was kostete die Miete?")).unwrap_err();
    assert_eq!(
        failed.to_string(),
        "Das Archiv ließ sich für die Antwort nicht lesen."
    );
}

#[test]
fn an_answer_without_sure_numbers_after_a_lookup_of_taxes_carries_the_notice() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    assign_to_arbeitsmittel(&ready, guitar_strings(&ready));
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "steuern", "year": 2026 }),
        json!({ "action": "answer", "text": "Gesammelt sind 50,00 €." }),
        json!({ "action": "answer", "text": "Gesammelt sind 51,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was ist für die Steuer?")).unwrap();
    assert!(answer.text.starts_with(NO_SURE_NUMBERS), "{}", answer.text);
    assert!(
        answer.text.ends_with(crate::taxes::CHECK_NOTICE),
        "{}",
        answer.text
    );
}

#[test]
fn an_answer_without_a_text_after_a_lookup_of_taxes_carries_the_notice() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    assign_to_arbeitsmittel(&ready, guitar_strings(&ready));
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "steuern", "year": 2026 }),
        json!({ "action": "answer" }),
        json!({ "action": "answer", "text": "  " }),
    ]);
    let answer = answer(&conn, &model, &asked("Was ist für die Steuer?")).unwrap();
    assert!(
        answer.text.ends_with(crate::taxes::CHECK_NOTICE),
        "{}",
        answer.text
    );
}

#[test]
fn a_model_that_writes_no_text_is_not_answered_with_a_sentence_about_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer" }),
        json!({ "action": "answer", "text": "" }),
    ]);
    let answer = answer(&conn, &model, &asked("Wie geht es dir?")).unwrap();
    assert!(!answer.text.contains("Zahlen"), "{}", answer.text);
    assert!(!answer.text.is_empty());
}

#[test]
fn bookings_of_a_month_without_a_year_are_kept_with_the_year_they_were_searched_in() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete", "month": 3 }),
        json!({ "action": "answer", "text": "Die Miete im März war 780,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostete die Miete im März?")).unwrap();
    assert_eq!(answer.asked.len(), 1);
    assert_eq!(answer.asked[0].year, Some(2026));
    assert_eq!(answer.asked[0].month, Some(3));
}

#[test]
fn the_line_of_steps_names_no_year_for_a_lookup_that_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "lookup", "tool": "offene_rechnungen" }),
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete", "month": 3 }),
        json!({ "action": "answer", "text": "Die Miete war 780,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostete die Miete?")).unwrap();
    let asked: Vec<&str> = answer
        .steps
        .iter()
        .map(|step| step.asked.as_str())
        .collect();
    assert_eq!(asked, ["Miete", "", "Miete, 2026, 03"]);
}

#[test]
fn an_answer_is_kept_with_what_proves_it_or_not_at_all() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Was kosteten die Saiten?", testing::t0()).unwrap();
    conn.execute_batch(
        "CREATE TEMP TRIGGER no_change BEFORE UPDATE ON chat_messages BEGIN SELECT RAISE(ABORT, 'refused'); END;",
    )
    .unwrap();
    let proved = proved_answer();
    // Whether the archive kept it is not asked here, only that nothing is kept half.
    let _ = add_answer(conn, chat, &proved, testing::t0());
    for kept in messages(conn, chat).unwrap() {
        assert_eq!(kept.steps, proved.steps);
    }
}

#[test]
fn a_chat_that_cannot_be_deleted_keeps_its_messages() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Was kosteten die Saiten?", testing::t0()).unwrap();
    add_question(conn, chat, "Was kosteten die Saiten?", testing::t0()).unwrap();
    conn.execute_batch(
        "CREATE TEMP TRIGGER no_delete BEFORE DELETE ON chats BEGIN SELECT RAISE(ABORT, 'refused'); END;",
    )
    .unwrap();
    assert!(delete(conn, chat).is_err());
    assert_eq!(messages(conn, chat).unwrap().len(), 1);
}

#[test]
fn a_proof_is_kept_with_each_source_as_its_kind_and_its_id() {
    let proof = Proof {
        amount: "49,95€".into(),
        step: Some(0),
        sources: vec![Source::Document(5), Source::Booking(7)],
    };
    let kept = serde_json::to_value(&proof).unwrap();
    assert_eq!(
        kept,
        json!({ "amount": "49,95€", "step": 0, "sources": [["document", 5], ["booking", 7]] })
    );
    assert_eq!(serde_json::from_value::<Proof>(kept).unwrap(), proof);
}

#[test]
fn a_proof_kept_with_a_source_of_no_kind_is_not_read() {
    let kept = json!({ "amount": "1,00€", "step": 0, "sources": [["order", 1]] });
    assert!(serde_json::from_value::<Proof>(kept).is_err());
}

/// Every step of the chat as `answer_watched` tells it, in words, and the flag that stops it set at `stop_at`.
fn told_of(
    conn: &Connection,
    model: &Scripted,
    asking: &Asking<'_>,
    stop_at: Option<&str>,
) -> (Result<Answer, ChatError>, Vec<String>) {
    let told = std::cell::RefCell::new(Vec::new());
    let stop = AtomicBool::new(false);
    let on = |heard: Told<'_>| {
        let said = match heard {
            Told::Thinking(text) => format!("denkt: {text}"),
            Told::Writing(text) => format!("schreibt: {text}"),
            Told::CallBegun { tool, asked } => format!("ruft: {tool} {asked}"),
            Told::StepDone(step) => format!("fertig: {}", step.tool),
            Told::End { stopped } => format!("Ende, angehalten: {stopped}"),
        };
        if stop_at.is_some_and(|at| said.starts_with(at)) {
            stop.store(true, Ordering::SeqCst);
        }
        told.borrow_mut().push(said);
    };
    let heed = Heed {
        on: &on,
        stop: &stop,
    };
    let answered = answer_watched(conn, model, asking, &heed);
    (answered, told.into_inner())
}

#[test]
fn each_event_is_told_in_the_order_it_happens() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "thinking": "Die Miete steht da.", "text": "Die Miete war 780,00 €." }),
    ]);
    let (answered, told) = told_of(&conn, &model, &asked("Was kostet die Miete?"), None);
    answered.unwrap();
    assert_eq!(
        told,
        [
            "ruft: Buchungen Miete",
            "fertig: Buchungen",
            "denkt: Die Miete steht da.",
            "schreibt: Die Miete war 780,00 €.",
            "Ende, angehalten: false",
        ]
    );
}

#[test]
fn a_question_stopped_keeps_nothing_and_gives_the_model_its_short_time_again() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": "Die Miete war 780,00 €." }),
    ]);
    let (answered, told) = told_of(
        &conn,
        &model,
        &asked("Was kostet die Miete?"),
        Some("fertig"),
    );
    assert!(matches!(
        answered,
        Err(ChatError::Model(ModelError::Stopped))
    ));
    assert_eq!(model.prompts().len(), 1, "the model is not asked again");
    assert!(model.settled.load(Ordering::SeqCst));
    assert_eq!(told.last().unwrap(), "Ende, angehalten: true");
}

#[test]
fn several_calls_of_one_message_run_in_their_order() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookups", "calls": [
            { "tool": "buchungen", "query": "Miete" },
            { "tool": "partei", "query": "Beispiel Software", "year": 2026 },
        ] }),
        json!({ "action": "answer", "text": "Miete 780,00 €, Gehalt 2.594,40 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Miete und Gehalt?")).unwrap();
    let tools: Vec<&str> = answer.steps.iter().map(|step| step.tool.as_str()).collect();
    assert_eq!(tools, ["Buchungen", "Partner"]);
    assert!(answer.steps[0].model_ms <= u64::from(u32::MAX));
    assert_eq!(answer.steps[1].model_ms, 0, "the model wrote both at once");
    let second = &model.prompts()[1];
    assert!(second.find("780,00 €").unwrap() < second.find("2.594,40 €").unwrap());
}

#[test]
fn a_call_that_cannot_be_read_is_answered_with_why_and_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 202_603 }),
        json!({ "action": "lookup", "tool": "einnahmen_ausgaben", "year": 2026, "month": 3 }),
        json!({ "action": "answer", "text": "Im März kamen 2.594,40 € herein." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kam im März herein?")).unwrap();
    assert!(model.prompts()[1].contains("202603 ist kein Jahr"));
    assert_eq!(answer.steps.len(), 1);
    assert_eq!(answer.text, "Im März kamen 2.594,40 € herein.");
}

#[test]
fn a_second_call_that_cannot_be_read_ends_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "kategorie" }),
        json!({ "action": "lookup", "tool": "suche", "query": "Miete" }),
        json!({ "action": "answer", "text": "Nie gelesen." }),
    ]);
    let answered = answer(&conn, &model, &asked("Was ging für Miete weg?"));
    assert!(matches!(answered, Err(ChatError::Unreadable)));
    assert!(model.prompts()[1].contains("kategorie braucht query"));
}

#[test]
fn a_call_is_read_with_its_arguments_where_its_lookup_takes_them() {
    let call = |name: &str, arguments: Value| crate::ollama::Call {
        name: name.into(),
        arguments,
    };
    let read = calls::read(&call(
        "buchungen",
        json!({ "query": " Miete ", "year": "2026", "month": 3 }),
    ))
    .unwrap();
    assert_eq!(
        (read.query.as_deref(), read.year, read.month),
        (Some("Miete"), Some(2026), Some(3))
    );
    let balance = calls::read(&call("kontostand", json!({ "year": 2026, "month": 3 }))).unwrap();
    assert_eq!((balance.year, balance.month), (None, None));
    let text = calls::read(&call("gehalt", json!("{\"year\": 2025}"))).unwrap();
    assert_eq!(text.year, Some(2025));
    for (name, arguments, why) in [
        (
            "einnahmen_ausgaben",
            json!({ "month": 13 }),
            "13 ist kein Monat",
        ),
        (
            "einnahmen_ausgaben",
            json!({ "year": "dieses" }),
            "year muss eine ganze Zahl sein",
        ),
        ("partei", json!({}), "partei braucht query"),
        ("partei", json!([1]), "kein JSON-Objekt"),
        ("tabelle", json!({}), "gibt es nicht"),
    ] {
        let refused = calls::read(&call(name, arguments)).unwrap_err();
        assert!(refused.contains(why), "{refused}");
    }
}

#[test]
fn each_lookup_is_a_tool_with_a_year_only_where_it_takes_one() {
    let specs = calls::specs();
    assert_eq!(
        specs.len(),
        18,
        "the sixteen lookups, the refusal and the question back"
    );
    let parameters = |name: &str| {
        let spec = specs.iter().find(|spec| spec.name == name).unwrap();
        assert!(!spec.description.is_empty());
        let mut names: Vec<String> = spec.parameters["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        names.sort();
        names
    };
    assert_eq!(parameters("einnahmen_ausgaben"), ["month", "year"]);
    assert_eq!(parameters("buchungen"), ["month", "query", "year"]);
    assert_eq!(parameters("kategorie"), ["month", "query", "year"]);
    assert_eq!(parameters("dokumente"), ["query"]);
    assert_eq!(
        parameters("vergleich"),
        ["month", "other_month", "other_year", "query", "year"]
    );
    assert_eq!(parameters("verlauf"), ["query", "year"]);
    assert_eq!(parameters("rechnen"), ["amounts", "what"]);
    assert!(parameters("kontostand").is_empty());
}

#[test]
fn a_talk_too_long_loses_its_oldest_turns_first_then_its_oldest_results() {
    let long = "x".repeat(3_000);
    let mut messages = vec![
        Said::by(Role::System, "Anweisungen"),
        Said::by(Role::User, format!("alt {long}")),
        Said::by(Role::Assistant, long.clone()),
        Said::by(Role::User, format!("neu {long}")),
        Said::by(Role::Assistant, long.clone()),
        Said::by(Role::User, "Die Frage"),
        Said::calls(Vec::new()),
        Said::result("buchungen", long.clone()),
        Said::result("partei", long.clone()),
    ];
    let mut question_at = 5;
    let context = |tokens: usize| u32::try_from(tokens).unwrap();
    // Room for the instructions, the question, the newer turn and both results.
    let room = room::estimate(&messages, &[]) - 2_000 + 4_096;
    assert!(room::fit(
        &mut messages,
        &[],
        context(room),
        &mut question_at
    ));
    assert_eq!(question_at, 3);
    assert!(messages[1].content.starts_with("neu"));
    let room = room::estimate(&messages, &[]) - 2_500 + 4_096;
    assert!(room::fit(
        &mut messages,
        &[],
        context(room),
        &mut question_at
    ));
    assert_eq!(
        (question_at, messages[1].content.as_str()),
        (1, "Die Frage")
    );
    assert_eq!(messages[3].content, room::SHORTENED);
    assert!(messages[4].content == long, "the newer result is kept");
    assert!(!room::fit(
        &mut messages,
        &[],
        context(4_096),
        &mut question_at
    ));
    assert_eq!(messages[0].content, "Anweisungen");
}

#[test]
fn the_thinking_is_kept_with_its_answer() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let now = testing::t0();
    let chat = new_chat(conn, "Was kostet die Miete?", now).unwrap();
    let mut thought = answered("Die Miete war 780,00 €.", &[]);
    thought.thinking = "Die Miete steht in den Buchungen.".into();
    add_answer(conn, chat, &thought, now).unwrap();
    let kept = messages(conn, chat).unwrap();
    assert_eq!(kept[0].thinking, "Die Miete steht in den Buchungen.");
}

mod answers;
