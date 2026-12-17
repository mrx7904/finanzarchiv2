//! The depth of an answer: what each depth tells the model, how it thinks and picks its words, what code keeps of a
//! longer answer, and the depth kept for the next question.

use super::*;
use crate::ollama::Sampling;

/// A model that looks up the guitar strings, then answers with what it found.
fn looking_up_once() -> Scripted {
    Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "answer", "text": "Für Gitarrensaiten gingen 49,95 € weg." }),
    ])
}

/// How the model was asked in each turn of one question at `depth`, which it answers after one lookup.
fn asked_at(depth: Depth) -> Vec<AskedWith> {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = looking_up_once();
    let asking = Asking {
        depth,
        ..asked("Was kosteten die Gitarrensaiten?")
    };
    answer(&conn, &model, &asking).unwrap();
    model.asked_with()
}

#[test]
fn a_brief_question_is_told_and_asked_as_before() {
    let turns = asked_at(Depth::Brief);
    assert_eq!(turns.len(), 2);
    for turn in turns {
        assert_eq!(turn.system, instructions::on(today()));
        assert_eq!(turn.think, Think::Off);
        assert_eq!(turn.sampling, Sampling::Repeatable);
    }
}

#[test]
fn a_detailed_question_varies_its_words_only_after_a_lookup_returned() {
    let turns = asked_at(Depth::Detailed);
    let samplings: Vec<Sampling> = turns.iter().map(|turn| turn.sampling).collect();
    assert_eq!(
        samplings,
        [Sampling::Repeatable, Sampling::Varied(DETAILED_TEMPERATURE)]
    );
    for turn in turns {
        assert_eq!(turn.system, instructions::detailed(today()));
        assert_eq!(turn.think, Think::Off);
    }
}

#[test]
fn a_thorough_question_thinks_on_every_turn() {
    let turns = asked_at(Depth::Thorough);
    assert_eq!(turns.len(), 2);
    for turn in turns {
        assert_eq!(turn.system, instructions::detailed(today()));
        assert_eq!(turn.think, Think::On);
    }
}

#[test]
fn a_thinking_a_measurement_sets_goes_in_place_of_the_depths() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = looking_up_once();
    let level = Think::Level("low".into());
    let asking = Asking {
        depth: Depth::Thorough,
        think: Some(&level),
        ..asked("Was kosteten die Gitarrensaiten?")
    };
    answer(&conn, &model, &asking).unwrap();
    assert_eq!(model.asked_with()[0].think, level);
}

#[test]
fn a_detailed_answer_loses_the_sentence_with_an_amount_no_lookup_returned_and_keeps_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let placed = "Für Gitarrensaiten gingen 2026 49,95 € weg. Im Jahr davor waren es 12,34 €. Es war eine Buchung.";
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "buchungen", "query": "Gitarrensaiten" }),
        json!({ "action": "answer", "text": placed }),
        json!({ "action": "answer", "text": placed }),
    ]);
    let asking = Asking {
        depth: Depth::Detailed,
        ..asked("Was kosteten die Gitarrensaiten?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(
        answer.text,
        format!("Für Gitarrensaiten gingen 2026 49,95 € weg. Es war eine Buchung.\n\n{LEFT_OUT}")
    );
    assert_eq!(answer.way.replaced, ["12,34€"]);
    assert_eq!(answer.way.depth, Some(Depth::Detailed));
}

#[test]
fn an_answer_keeps_the_depth_it_was_answered_at_for_the_next_question() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, read) = archive_with_bookings(dir.path());
    let conn = ready.connection();
    let model = looking_up_once();
    let asking = Asking {
        depth: Depth::Detailed,
        ..asked("Was kosteten die Gitarrensaiten?")
    };
    let answered = answer(&read, &model, &asking).unwrap();
    assert_eq!(
        Turn::of(asking.question, &answered).depth,
        Some(Depth::Detailed)
    );
    let chat = new_chat(conn, asking.question, testing::t0()).unwrap();
    add_question(conn, chat, asking.question, testing::t0()).unwrap();
    add_answer(conn, chat, &answered, testing::t0()).unwrap();
    assert_eq!(history(conn, chat).unwrap()[0].depth, Some(Depth::Detailed));
}
