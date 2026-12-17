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
