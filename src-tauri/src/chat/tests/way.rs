//! The way to an answer as the chat tells it and keeps it: what happens in its order, the loading of the model, the
//! thinking and the rows of each step, and the amounts the model wrote again or code replaced.

use super::*;

/// Every step of the chat as `answer_watched` tells it, in words, and the flag that stops it set at `stop_at`.
pub(super) fn told_of(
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
            Told::Loading => "lädt".to_owned(),
            Told::Loaded { .. } => "geladen".to_owned(),
            Told::CallBegun { tool, asked, .. } => format!("ruft: {tool} {asked}"),
            Told::Again { amounts } => format!("noch einmal: {}", amounts.join(", ")),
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

/// A model with nothing to look up is asked a second time.
fn greeting_twice() -> [serde_json::Value; 2] {
    std::array::from_fn(|_| json!({ "action": "answer", "text": "Hallo." }))
}

#[test]
fn a_model_not_in_memory_is_told_as_loading_until_its_first_sign_and_kept_so() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&greeting_twice());
    model.cold.store(true, Ordering::SeqCst);
    let (answered, told) = told_of(&conn, &model, &asked("Hallo?"), None);
    assert_eq!(told[..3], ["lädt", "geladen", "schreibt: Hallo."]);
    assert!(answered.unwrap().way.loaded_ms.is_some());
}

#[test]
fn a_model_in_memory_is_not_told_as_loading() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&greeting_twice());
    let (answered, told) = told_of(&conn, &model, &asked("Hallo?"), None);
    assert!(!told.iter().any(|said| said == "lädt"));
    assert_eq!(answered.unwrap().way.loaded_ms, None);
}

#[test]
fn a_step_keeps_the_thinking_before_its_call_and_the_answer_the_thinking_after_the_last() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete", "thinking": "Ich suche die Miete." }),
        json!({ "action": "answer", "thinking": "Die Miete steht da.", "text": "Die Miete war 780,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostet die Miete?")).unwrap();
    assert_eq!(answer.steps[0].thinking, "Ich suche die Miete.");
    assert_eq!(answer.way.closing.as_deref(), Some("Die Miete steht da."));
    assert_eq!(answer.thinking, "Ich suche die Miete.Die Miete steht da.");
}

#[test]
fn a_step_keeps_what_it_asked_as_chips_and_the_bookings_it_found_as_rows() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete", "year": 2026, "month": 3 }),
        json!({ "action": "answer", "text": "Die Miete war 780,00 €." }),
    ]);
    let (answered, told) = told_of(&conn, &model, &asked("Was kostet die Miete?"), None);
    let step = &answered.unwrap().steps[0];
    assert_eq!(step.chips, ["Miete", "März 2026"]);
    assert_eq!(step.rows.len(), 1);
    assert_eq!(step.rows[0].label, "Wohnbau Musterstadt");
    assert_eq!(step.rows[0].amount, "-780,00 €");
    assert_eq!(step.bookings.len(), 1);
    assert_eq!(step.rows[0].booking, Some(step.bookings[0]));
    assert!(told.contains(&"fertig: Buchungen".to_owned()));
}

#[test]
fn amounts_the_model_wrote_again_are_told_and_kept_and_its_text_stands() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": "Die Miete war 999,00 €." }),
        json!({ "action": "answer", "text": "Die Miete war 780,00 €." }),
    ]);
    let (answered, told) = told_of(&conn, &model, &asked("Was kostet die Miete?"), None);
    let answer = answered.unwrap();
    assert!(
        told.iter()
            .any(|said| said.starts_with("noch einmal: 999,00"))
    );
    assert_eq!(answer.way.corrected.len(), 1);
    assert!(answer.way.replaced.is_empty());
    assert_eq!(answer.text, "Die Miete war 780,00 €.");
}

#[test]
fn amounts_still_in_no_lookup_after_the_correction_are_kept_as_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Miete" }),
        json!({ "action": "answer", "text": "Die Miete war 999,00 €." }),
        json!({ "action": "answer", "text": "Die Miete war 998,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kostet die Miete?")).unwrap();
    assert_eq!(answer.text, NO_SURE_NUMBERS);
    assert_eq!(answer.way.replaced.len(), 1);
    assert!(answer.way.replaced[0].starts_with("998,00"));
}

#[test]
fn the_way_is_kept_with_its_answer_and_an_answer_kept_before_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Miete?", testing::t0()).unwrap();
    let mut kept = answered("Die Miete war 780,00 €.", &[]);
    kept.way = Way {
        ms: 6400,
        loaded_ms: Some(1300),
        corrected: vec!["999,00€".into()],
        replaced: Vec::new(),
        closing: Some("Die Miete steht da.".into()),
        depth: Some(Depth::Detailed),
    };
    add_answer(conn, chat, &kept, testing::t0()).unwrap();
    conn.execute("INSERT INTO chat_messages (chat_id, role, text, sources, asked_at) VALUES (?1, 'archive', 'Alt.', '[]', '')", [chat])
        .unwrap();
    let messages = messages(conn, chat).unwrap();
    assert_eq!(messages[0].way, kept.way);
    assert_eq!(messages[1].way, Way::default());
}
