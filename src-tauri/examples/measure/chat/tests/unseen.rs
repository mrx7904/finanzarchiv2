//! The unseen questions read from their file, the result kept for judging by hand, and how alike answers begin. Every
//! question and answer here is written for the test.

use super::super::starts::{SameStarts, same_starts};
use super::super::unseen::{self, first_sentence_kept};
use super::*;

#[test]
fn a_file_of_questions_is_read_into_chains_with_their_follow_ups() {
    let text = "# Fragen zum Test\n\
                Wie lief der Oktober?\n\
                \x20 Und der September?\n\
                \t Und davor?\n\
                \n\
                Was kostete die Versicherung im Jahr?\n";
    let chains = unseen::chains(text);
    let read: Vec<Vec<(&str, &str)>> = chains
        .iter()
        .map(|chain| {
            chain
                .iter()
                .map(|question| (question.id.as_str(), question.text.as_str()))
                .collect()
        })
        .collect();
    assert_eq!(
        read,
        [
            vec![
                ("ungesehen.1.1", "Wie lief der Oktober?"),
                ("ungesehen.1.2", "Und der September?"),
                ("ungesehen.1.3", "Und davor?"),
            ],
            vec![("ungesehen.2.1", "Was kostete die Versicherung im Jahr?")],
        ]
    );
    assert!(
        chains
            .iter()
            .flatten()
            .all(|question| question.kind == unseen::KIND && question.expected == Expected::ByHand)
    );
    assert_eq!(unseen::chains("  Und dann?")[0][0].id, "ungesehen.1.1");
}

#[test]
fn a_reply_line_is_no_follow_up_and_stays_with_the_question_above_it() {
    let text = "> vor jeder Frage\n\
                Wie viel ging an den Markt?\n\
                \x20 > den im Norden\n\
                \x20 Und im Jahr davor?\n\
                \x20 > erst der eine\n\
                \x20 > dann beide\n\
                Was kostete die Miete?\n\
                > die Wohnung\n";
    let read: Vec<Vec<(String, String, Option<String>)>> = unseen::chains(text)
        .into_iter()
        .map(|chain| {
            chain
                .into_iter()
                .map(|question| (question.id, question.text, question.reply))
                .collect()
        })
        .collect();
    let asked = |id: &str, text: &str, reply: &str| (id.into(), text.into(), Some(reply.into()));
    assert_eq!(
        read,
        [
            vec![
                asked(
                    "ungesehen.1.1",
                    "Wie viel ging an den Markt?",
                    "den im Norden"
                ),
                asked("ungesehen.1.2", "Und im Jahr davor?", "dann beide"),
            ],
            vec![asked(
                "ungesehen.2.1",
                "Was kostete die Miete?",
                "die Wohnung"
            )],
        ]
    );
}

#[test]
fn a_line_that_begins_with_the_mark_of_a_reply_is_never_a_question() {
    let text = "Wie viel ging an den Markt?\n\
                >den im Norden\n\
                >\n\
                \x20 >   \n\
                Was kostete die Miete?\n";
    let read: Vec<Vec<(String, String, Option<String>)>> = unseen::chains(text)
        .into_iter()
        .map(|chain| {
            chain
                .into_iter()
                .map(|question| (question.id, question.text, question.reply))
                .collect()
        })
        .collect();
    assert_eq!(
        read,
        [
            vec![(
                "ungesehen.1.1".to_owned(),
                "Wie viel ging an den Markt?".to_owned(),
                Some("den im Norden".to_owned())
            )],
            vec![(
                "ungesehen.2.1".to_owned(),
                "Was kostete die Miete?".to_owned(),
                None
            )],
        ]
    );
}

/// The question of the spending of 2026, with the owner's reply to a question back.
fn spending_with_reply() -> Question {
    Question {
        reply: Some("Nur die Ausgaben".into()),
        ..spending_of_2026()
    }
}

/// A call of the question back with two choices, as the model writes it.
fn asking_back() -> String {
    serde_json::json!({
        "action": "call",
        "tool": "rueckfrage",
        "arguments": {
            "frage": "Meinst du die Ausgaben oder alles?",
            "auswahl": ["Nur die Ausgaben", "Ausgaben und Einnahmen"],
        },
    })
    .to_string()
}

/// The records of the question with a reply, the model playing `answers`, and the prompts the model was asked.
fn asked_with_reply(answers: &[&str]) -> (Vec<Record>, Vec<String>) {
    let (_dir, path) = archive_of_bookings();
    let played = Played::new(answers);
    let counted = Counted::new(|talk, _| played.answer(talk));
    let conn = chat::read_only(&path).unwrap();
    let (records, out_of_time) = ask_all(
        &conn,
        &counted,
        &[vec![spending_with_reply()]],
        &run(MODEL_BUDGET),
    );
    assert!(!out_of_time);
    let prompts = played.prompts.lock().unwrap().clone();
    (records, prompts)
}

#[test]
fn a_reply_is_sent_after_a_question_back_and_the_answer_after_it_is_kept() {
    let (records, prompts) = asked_with_reply(&[
        &asking_back(),
        LOOKUP_OF_2026,
        &answer_saying("Gemeint waren die Ausgaben."),
    ]);
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.answer, "Meinst du die Ausgaben oder alles?");
    assert_eq!(
        record.labels(),
        ["Nur die Ausgaben", "Ausgaben und Einnahmen"]
    );
    let reply = record.reply.as_deref().unwrap();
    assert_eq!(reply.id, "test.ausgaben.antwort");
    assert_eq!(reply.question, "Gemeint: Nur die Ausgaben");
    assert_eq!(reply.answer, "Gemeint waren die Ausgaben.");
    assert!(
        prompts[1].contains("Meinst du die Ausgaben oder alles?"),
        "{}",
        prompts[1]
    );
    assert!(
        prompts[1].ends_with("Gemeint: Nur die Ausgaben"),
        "{}",
        prompts[1]
    );

    let result = unseen::result(&records, 1, None);
    assert_eq!(result["asked"], 1);
    assert_eq!(
        [
            &result["asked_back"],
            &result["asked_back_by_app"],
            &result["asked_back_by_model"],
            &result["replied"],
            &result["replied_picked"],
            &result["replied_other"],
            &result["readings_named"],
        ],
        [1, 0, 1, 1, 1, 0, 0]
    );
    let kept = &result["questions"][0];
    assert_eq!(kept["asked_back"], true);
    assert_eq!(kept["choices"][1], "Ausgaben und Einnahmen");
    assert_eq!(kept["reply"]["question"], "Gemeint: Nur die Ausgaben");
    assert_eq!(
        kept["reply"]["card"],
        serde_json::json!({ "by": "model", "picked": 1, "other": false })
    );
    assert_eq!(kept["reply"]["answer"], "Gemeint waren die Ausgaben.");
}

#[test]
fn a_reply_that_names_no_choice_goes_under_andere_as_written() {
    let (_dir, path) = archive_of_bookings();
    let played = Played::new(&[
        &asking_back(),
        LOOKUP_OF_2026,
        &answer_saying("Alles zusammen."),
    ]);
    let counted = Counted::new(|talk, _| played.answer(talk));
    let conn = chat::read_only(&path).unwrap();
    let question = Question {
        reply: Some("  beides zusammen ".into()),
        ..spending_of_2026()
    };
    let (records, _) = ask_all(&conn, &counted, &[vec![question]], &run(MODEL_BUDGET));
    let reply = records[0].reply.as_deref().unwrap();
    assert_eq!(reply.question, "beides zusammen");
    let result = unseen::result(&records, 1, None);
    assert_eq!(
        (&result["replied_picked"], &result["replied_other"]),
        (&0.into(), &1.into())
    );
    assert_eq!(
        result["questions"][0]["reply"]["card"],
        serde_json::json!({ "by": "model", "picked": 0, "other": true })
    );
}

#[test]
fn a_question_answered_without_a_question_back_sends_no_reply() {
    let (records, prompts) = asked_with_reply(&[LOOKUP_OF_2026, &answer_saying("Nichts.")]);
    assert_eq!(records.len(), 1);
    assert!(records[0].reply.is_none());
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts
            .iter()
            .all(|prompt| !prompt.contains("Nur die Ausgaben"))
    );

    let result = unseen::result(&records, 1, None);
    assert_eq!(result["asked_back"], 0);
    assert_eq!(result["replied"], 0);
    assert_eq!(result["questions"][0]["asked_back"], false);
    assert!(result["questions"][0]["reply"].is_null());
}

#[test]
fn an_unseen_question_is_judged_by_hand_and_code_tells_only_an_error() {
    assert_eq!(judged(Some("Irgendeine Antwort."), &Expected::ByHand), None);
    assert_eq!(judged(None, &Expected::ByHand), Some(Wrong::Error));
    assert_eq!(
        judged(Some("ablehnen(grund='beratung')"), &Expected::ByHand),
        Some(Wrong::NoAnswer)
    );
}

#[test]
fn same_starts_counts_answers_that_begin_alike_without_their_amounts() {
    let answers = [
        "Im Oktober 2026 hast du 812,40 € ausgegeben.",
        "Im oktober 2025 hast du 17,00 € ausgegeben!",
        "**Im Oktober** hast du nichts bekommen.",
        "Für Strom gingen 2026 49,95 € weg.",
        "Für Strom gingen 61,20 € weg.",
        "Die Miete war gleich.",
        "2026 1.200,00 €",
    ];
    assert_eq!(
        same_starts(&answers),
        SameStarts {
            answers: 6,
            sharing: 5,
            largest: 3
        }
    );
    assert_eq!(
        same_starts(&["Eine Antwort.", "Eine andere Antwort."]),
        SameStarts {
            answers: 2,
            sharing: 0,
            largest: 0
        }
    );
}

/// The record of a question whose model wrote `written` last, of which code took `replaced` out to leave `answer`.
fn record_with(written: &str, replaced: &[&str], answer: &str) -> Record {
    let mut record = record_of(&[&answer_saying("Nichts."), &answer_saying("Nichts.")]);
    record.rounds.push(Round {
        tokens: Tokens::default(),
        calls: Vec::new(),
        text: written.into(),
        temperature: 0.0,
    });
    record.way = Some(chat::Way {
        replaced: replaced.iter().map(|amount| (*amount).to_owned()).collect(),
        ..chat::Way::default()
    });
    record.answer = answer.into();
    record
}

#[test]
fn the_first_sentence_is_lost_only_where_code_took_it_out() {
    let written = "Im Oktober waren es 812,40 €. Im September waren es 9,99 € mehr.";
    assert!(first_sentence_kept(&record_with(
        written,
        &["9,99 €"],
        "Im Oktober waren es 812,40 €."
    )));
    assert!(!first_sentence_kept(&record_with(
        written,
        &["812,40 €"],
        "Im September waren es 9,99 € mehr."
    )));
    assert!(first_sentence_kept(&record_with(
        written,
        &[],
        chat::NO_SURE_NUMBERS
    )));
    assert!(!first_sentence_kept(&record_with(
        "- Strom: 49,95 €\n- Gas: 12,34 €",
        &["49,95 €"],
        "- Gas: 12,34 €"
    )));
}

#[test]
fn the_unseen_result_keeps_each_answer_and_counts_what_code_did() {
    let lost = record_with(
        "Im Oktober waren es 812,40 €. Mehr nicht.",
        &["812,40 €"],
        "Mehr nicht.",
    );
    let mut kept = lost.clone();
    kept.way = Some(chat::Way {
        depth: Some(chat::Depth::Detailed),
        corrected: vec!["5,00 €".into()],
        ..chat::Way::default()
    });
    let result = unseen::result(&[lost, kept], 3, Some(4096));
    assert_eq!(result["made"], 3);
    assert_eq!(result["asked"], 2);
    assert_eq!(result["replaced"], 1);
    assert_eq!(result["corrected"], 1);
    assert_eq!(result["first_sentence_lost"], 1);
    assert_eq!(result["by_depth"]["detailed"], 1);
    assert_eq!(result["by_depth"]["keine"], 1);
    assert!(result.get("right").is_none());
    let questions = result["questions"].as_array().unwrap();
    assert_eq!(questions[0]["answer"], "Mehr nicht.");
    assert_eq!(questions[0]["first_sentence_kept"], false);
    assert_eq!(questions[1]["depth"], "detailed");
}
