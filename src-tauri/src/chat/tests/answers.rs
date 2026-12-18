//! An answer that is whole, has a form and holds in a talk: what a follow-up sees, an answer in parts and what of it
//! stays after a correction, a question back and a refusal.

use super::*;

/// The turn an answer makes, as the history of its chat gives it to the next question.
fn turn_of(question: &str, answer: &Answer) -> Turn {
    Turn {
        question: question.to_owned(),
        answer: answer.text.clone(),
        found: answer.found.clone(),
        depth: None,
    }
}

fn first_answer(conn: &Connection) -> Answer {
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "answer", "text": "Für Gitarrensaiten gingen 49,95 € weg." }),
    ]);
    answer(conn, &model, &asked("Was kosteten die Gitarrensaiten?")).unwrap()
}

#[test]
fn a_follow_up_names_an_amount_of_the_turn_before_and_passes_the_check_with_its_proof() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    let before = first_answer(&conn);
    let history = vec![turn_of("Was kosteten die Gitarrensaiten?", &before)];
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "Es waren 49,95 € in einer Buchung." }),
    ]);
    let asking = Asking {
        history: &history,
        ..asked("Wie viel war das noch mal?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(answer.text, "Es waren 49,95 € in einer Buchung.");
    let booking = Source::Booking(guitar_strings(&ready));
    assert_eq!(
        answer.proofs,
        [Proof {
            amount: "49,95€".into(),
            step: None,
            sources: vec![booking],
        }]
    );
    assert_eq!(answer.sources, [booking]);
    assert!(
        model.prompts()[0].contains("-49,95 €"),
        "the follow-up sees what the lookup before returned"
    );
}

#[test]
fn an_amount_of_an_earlier_turn_keeps_an_answer_whose_own_lookups_found_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let before = first_answer(&conn);
    let history = vec![turn_of("Was kosteten die Gitarrensaiten?", &before)];
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Segelboot" }),
        json!({ "action": "answer", "text": "Für Gitarrensaiten gingen 49,95 € weg, für ein Segelboot nichts." }),
    ]);
    let asking = Asking {
        history: &history,
        ..asked("Und für das Segelboot?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(
        answer.text,
        "Für Gitarrensaiten gingen 49,95 € weg, für ein Segelboot nichts."
    );
}

#[test]
fn a_question_with_one_part_found_and_one_not_keeps_its_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let text =
        "Für Gitarrensaiten gingen 49,95 € weg. Zu einem Segelboot habe ich nichts gefunden.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "lookup", "tool": "buchungen", "query": "Segelboot" }),
        json!({ "action": "answer", "text": text }),
    ]);
    let answer = answer(
        &conn,
        &model,
        &asked("Was kosteten Gitarrensaiten und das Segelboot?"),
    )
    .unwrap();
    assert_eq!(answer.text, text);
    assert_eq!(answer.checked, 1);
}

#[test]
fn a_table_whose_one_amount_is_wrong_is_corrected_once_then_loses_that_row_and_keeps_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let table = "| Buchung | Betrag |\n|---|---|\n| Gehalt | 2.594,40 € |\n| Miete | 780,00 € |\n| Strom | 99,99 € |";
    let model = Scripted::new(&[
        json!({ "action": "lookups", "calls": [
            { "tool": "buchungen", "query": "Gehalt" },
            { "tool": "buchungen", "query": "Miete" },
        ] }),
        json!({ "action": "answer", "text": format!("Im März 2026:\n\n{table}") }),
        json!({ "action": "answer", "text": format!("Im März 2026:\n\n{table}") }),
    ]);
    let answer = answer(&conn, &model, &asked("Was ging im März ein und aus?")).unwrap();
    assert!(model.prompts()[2].contains("99,99 €"), "one correction");
    assert_eq!(
        parts::of(&answer.text),
        [
            parts::Part::Text("Im März 2026:".into()),
            parts::Part::Table {
                columns: vec!["Buchung".into(), "Betrag".into()],
                rows: vec![
                    vec!["Gehalt".into(), "2.594,40 €".into()],
                    vec!["Miete".into(), "780,00 €".into()],
                ],
            },
            parts::Part::Text(LEFT_OUT.into()),
        ]
    );
    assert_eq!(answer.checked, 2);
}

#[test]
fn a_question_back_with_its_choices_is_kept_as_a_turn_and_answered_by_the_next() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[json!({
        "action": "lookup",
        "tool": "rueckfrage",
        "frage": "Meinst du die Kategorie Musik oder das Musikhaus?",
        "auswahl": ["Kategorie Musik", "Beispiel Musikhaus"],
    })]);
    let question = "Was ging an Musik?";
    let back = answer(&conn, &model, &asked(question)).unwrap();
    assert_eq!(
        back.text,
        "Meinst du die Kategorie Musik oder das Musikhaus?"
    );
    assert_eq!(
        back.choices,
        [
            Choice::by_the_model("Kategorie Musik".into()),
            Choice::by_the_model("Beispiel Musikhaus".into())
        ]
    );
    assert_eq!(back.choosing, Some(Choosing::One));
    let kept = ready.connection();
    let chat = new_chat(kept, question, testing::t0()).unwrap();
    add_question(kept, chat, question, testing::t0()).unwrap();
    add_answer(kept, chat, &back, testing::t0()).unwrap();
    let history = history(kept, chat).unwrap();
    let next = Scripted::new(&[
        json!({ "action": "lookup", "tool": "partei", "query": "Beispiel Musikhaus", "year": 2026 }),
        json!({ "action": "answer", "text": "An das Beispiel Musikhaus gingen 2026 49,95 €." }),
    ]);
    let asking = Asking {
        history: &history,
        ..asked("Beispiel Musikhaus")
    };
    let answered = answer(&conn, &next, &asking).unwrap();
    assert_eq!(
        answered.text,
        "An das Beispiel Musikhaus gingen 2026 49,95 €."
    );
    assert!(next.prompts()[0].contains("- Kategorie Musik\n- Beispiel Musikhaus"));
}

#[test]
fn advice_is_refused_in_the_fixed_way_and_after_taxes_with_their_notice() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    let refusing =
        Scripted::new(&[json!({ "action": "lookup", "tool": "ablehnen", "grund": "beratung" })]);
    let refused = answer(&conn, &refusing, &asked("Soll ich in Aktien anlegen?")).unwrap();
    assert_eq!(refused.text, ADVICE);
    assert!(refused.sources.is_empty());
    assign_to_arbeitsmittel(&ready, guitar_strings(&ready));
    let after_taxes = Scripted::new(&[
        json!({ "action": "lookup", "tool": "steuern", "year": 2026 }),
        json!({ "action": "lookup", "tool": "ablehnen", "grund": "beratung" }),
    ]);
    let refused = answer(&conn, &after_taxes, &asked("Wie spare ich Steuern?")).unwrap();
    assert_eq!(
        refused.text,
        format!("{ADVICE}\n\n{}", crate::taxes::CHECK_NOTICE)
    );
    let outside =
        Scripted::new(&[json!({ "action": "lookup", "tool": "ablehnen", "grund": "fremd" })]);
    let refused = answer(&conn, &outside, &asked("Wie wird das Wetter?")).unwrap();
    assert_eq!(refused.text, OUTSIDE);
}

#[test]
fn a_question_back_without_choices_is_answered_with_why_and_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "rueckfrage", "frage": "Welche?", "auswahl": ["Nur eine"] }),
        json!({ "action": "answer", "text": "Dazu brauche ich mehr." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was ging an Musik?")).unwrap();
    assert!(model.prompts()[1].contains("rueckfrage braucht frage und auswahl"));
    assert!(answer.choices.is_empty());
}

#[test]
fn an_answer_is_kept_in_its_parts_without_bold_letters_and_headings() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookups", "calls": [
            { "tool": "buchungen", "query": "Gehalt" },
            { "tool": "buchungen", "query": "Miete" },
            { "tool": "buchungen", "query": "Gitarrensaiten" },
        ] }),
        json!({ "action": "answer", "text": "## März\n**Gehalt:** 2.594,40 €\n\n* Miete 780,00 €\n* Gitarrensaiten 49,95 €" }),
    ]);
    let answer = answer(&conn, &model, &asked("Was war im März?")).unwrap();
    assert_eq!(
        answer.text,
        "März\nGehalt: 2.594,40 €\n\n- Miete 780,00 €\n- Gitarrensaiten 49,95 €"
    );
}

#[test]
fn a_turn_kept_with_its_lookups_goes_whole_when_the_talk_is_too_long() {
    let found = Found {
        tool: "buchungen".into(),
        arguments: json!({ "query": "Miete" }),
        result: "x".repeat(60_000),
        amounts: Vec::new(),
        sources: Vec::new(),
        counts: Vec::new(),
        signed: Vec::new(),
    };
    let history = [Turn {
        question: "Was kostet die Miete?".into(),
        answer: "780,00 €.".into(),
        found: vec![found],
        depth: None,
    }];
    let asking = Asking {
        history: &history,
        ..asked("Und die Gitarrensaiten?")
    };
    let mut underway = underway::Underway::begin("Anweisungen".into(), &asking);
    assert_eq!(underway.question_at, 5);
    assert!(room::fit(
        &mut underway.messages,
        &[],
        room::CONTEXT,
        &mut underway.question_at
    ));
    assert_eq!(underway.question_at, 1);
    assert_eq!(underway.messages[1].content, "Und die Gitarrensaiten?");
}

#[test]
fn a_refusal_or_a_question_back_written_as_the_text_is_read_as_its_call() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let refusing =
        Scripted::new(&[json!({ "action": "answer", "text": "ablehnen(grund='beratung')" })]);
    let refused = answer(&conn, &refusing, &asked("Soll ich in Aktien anlegen?")).unwrap();
    assert_eq!(refused.text, ADVICE);
    let future =
        Scripted::new(&[json!({ "action": "answer", "text": "`ablehnen(grund=\"fremd\")`" })]);
    let refused = answer(&conn, &future, &asked("Wie hoch wird meine Rente?")).unwrap();
    assert_eq!(refused.text, OUTSIDE);
    let asking_back = Scripted::new(&[json!({
        "action": "answer",
        "text": "rueckfrage(frage='Brutto oder Netto?', auswahl=['Brutto', 'Netto'])",
    })]);
    let back = answer(&conn, &asking_back, &asked("Wie hoch war mein Gehalt?")).unwrap();
    assert_eq!(back.text, "Brutto oder Netto?");
    assert_eq!(
        back.choices,
        [
            Choice::by_the_model("Brutto".into()),
            Choice::by_the_model("Netto".into())
        ]
    );
}

#[test]
fn a_question_back_written_as_the_text_without_its_choices_is_answered_with_why() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "rueckfrage(frage='Welche?')" }),
        json!({ "action": "answer", "text": "Dazu brauche ich mehr." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was ging an Musik?")).unwrap();
    assert!(model.prompts()[1].contains("rueckfrage braucht frage und auswahl"));
    assert_eq!(answer.text, "Dazu brauche ich mehr.");
}

#[test]
fn an_answer_keeps_the_model_that_wrote_it_and_the_one_it_stood_in_for() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "answer", "text": "Für die Gitarrensaiten gingen 49,95 € weg." }),
    ]);
    let mut written = answer(
        &conn,
        &model,
        &asked("Was haben die Gitarrensaiten gekostet?"),
    )
    .unwrap();
    assert_eq!(written.model, "scripted");
    written.in_place_of = Some("fragt:9b".into());
    let archive = ready.connection();
    let chat = new_chat(archive, "Was kosteten die Saiten?", testing::t0()).unwrap();
    add_question(archive, chat, "Was kosteten die Saiten?", testing::t0()).unwrap();
    add_answer(archive, chat, &written, testing::t0()).unwrap();
    let kept = messages(archive, chat).unwrap();
    assert_eq!(
        (kept[0].model.as_str(), kept[0].in_place_of.as_deref()),
        ("", None)
    );
    assert_eq!(
        (kept[1].model.as_str(), kept[1].in_place_of.as_deref()),
        ("scripted", Some("fragt:9b"))
    );
}

#[test]
fn the_role_of_a_message_crosses_the_border_as_the_word_it_is_stored_as() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = archive_with_bookings(dir.path());
    let written = first_answer(&conn);
    let archive = ready.connection();
    let chat = new_chat(archive, "Was kosteten die Saiten?", testing::t0()).unwrap();
    add_question(archive, chat, "Was kosteten die Saiten?", testing::t0()).unwrap();
    add_answer(archive, chat, &written, testing::t0()).unwrap();
    let stored: Vec<String> = archive
        .prepare("SELECT role FROM chat_messages WHERE chat_id = ?1 ORDER BY id")
        .unwrap()
        .query_map([chat], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(stored, ["owner", "archive"]);
    let kept: Vec<ChatRole> = messages(archive, chat)
        .unwrap()
        .iter()
        .map(|message| message.role)
        .collect();
    assert_eq!(kept, [ChatRole::Owner, ChatRole::Archive]);
    assert_eq!(
        serde_json::to_value(kept).unwrap(),
        json!(["owner", "archive"])
    );
}

#[test]
fn a_text_without_a_lookup_is_asked_again_with_the_instructions_for_looking_up_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "Ich kann dir sagen, wie hoch die Miete war." }),
        json!({ "action": "lookup", "tool": "partei", "query": "Wohnbau", "year": 2026 }),
        json!({ "action": "answer", "text": "Die Miete war 2026 bisher 780,00 €." }),
    ]);
    let answer = answer(&conn, &model, &asked("Wie hoch war die Miete?")).unwrap();
    assert_eq!(answer.text, "Die Miete war 2026 bisher 780,00 €.");
    let prompts = model.prompts();
    let told_the_form = |prompt: &String| prompt.contains("Dann antworte mit Text");
    assert_eq!(
        prompts.iter().map(told_the_form).collect::<Vec<_>>(),
        [true, false, true]
    );
    assert!(!prompts[1].contains("Ich kann dir sagen"));
}

#[test]
fn a_text_without_a_lookup_stands_when_the_model_has_nothing_to_look_up_a_second_time() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "answer", "text": "Gern." }),
        json!({ "action": "answer", "text": "Gern geschehen." }),
    ]);
    let answer = answer(&conn, &model, &asked("Danke!")).unwrap();
    assert_eq!(answer.text, "Gern geschehen.");
    assert_eq!(model.prompts().len(), 2);
}
