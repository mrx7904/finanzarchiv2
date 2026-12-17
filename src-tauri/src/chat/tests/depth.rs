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

/// A turn of a chat answered at `depth`.
fn turn_at(depth: Option<Depth>) -> Turn {
    Turn {
        question: "Wie lief der Herbst?".into(),
        answer: "Im Herbst ging wenig weg.".into(),
        found: Vec::new(),
        depth,
    }
}

#[test]
fn fitting_takes_detailed_for_an_overview_or_an_explanation() {
    for question in [
        "Wie lief das letzte Quartal?",
        "Erklär mir meine Ausgaben im Frühjahr",
        "Fass mein Jahr kurz zusammen",
        "Was faellt bei den Ausgaben für das Fahrrad auf?",
        "Weshalb ging im Herbst mehr weg?",
    ] {
        assert_eq!(
            DepthChosen::Fitting.resolved(question, &[]),
            Depth::Detailed,
            "{question}"
        );
    }
}

#[test]
fn fitting_takes_brief_for_one_value() {
    for question in [
        "Wie hoch war die Stromrechnung im Mai?",
        "Wann kam das letzte Gehalt?",
        "Wieviel ging für Bücher weg?",
        "Wie teuer war das Brennholz?",
    ] {
        assert_eq!(
            DepthChosen::Fitting.resolved(question, &[]),
            Depth::Brief,
            "{question}"
        );
    }
}

#[test]
fn fitting_takes_brief_for_one_value_after_a_detailed_turn() {
    let detailed = [turn_at(Some(Depth::Detailed))];
    for question in [
        "Wie teuer war das Brennholz?",
        "Wie viel Erstattung brachte die Erklärung 2024?",
        "Wann wurde die Buchung mit der Beschreibung Strom abgebucht?",
    ] {
        assert_eq!(
            DepthChosen::Fitting.resolved(question, &detailed),
            Depth::Brief,
            "{question}"
        );
    }
}

#[test]
fn fitting_reads_a_verb_of_explaining_as_a_verb_and_a_course_as_an_overview() {
    for question in [
        "Erkläre mir die Ausgaben für das Fahrrad",
        "Kannst du die Nebenkosten erklären?",
        "Beschreib den Mai",
        "Wie ist die Entwicklung meiner Ausgaben?",
        "Was ist im März aufgefallen?",
    ] {
        assert_eq!(
            DepthChosen::Fitting.resolved(question, &[]),
            Depth::Detailed,
            "{question}"
        );
    }
    assert_eq!(
        DepthChosen::Fitting.resolved("Kam die Erklärung schon zurück?", &[]),
        Depth::Brief
    );
}

#[test]
fn fitting_keeps_the_depth_of_the_turn_before_for_a_follow_up_without_a_sign() {
    let detailed = [turn_at(Some(Depth::Detailed))];
    assert_eq!(
        DepthChosen::Fitting.resolved("Und im Juni?", &detailed),
        Depth::Detailed
    );
    assert_eq!(
        DepthChosen::Fitting.resolved("Und im Juni?", &[]),
        Depth::Brief
    );
    assert_eq!(
        DepthChosen::Fitting.resolved("Und im Juni?", &[turn_at(None)]),
        Depth::Brief
    );
}

#[test]
fn fitting_never_takes_the_slow_depth_after_a_thorough_turn() {
    let thorough = [turn_at(Some(Depth::Thorough))];
    assert_eq!(
        DepthChosen::Fitting.resolved("Und im Juni?", &thorough),
        Depth::Detailed
    );
}

#[test]
fn a_chosen_depth_is_never_changed_by_the_question() {
    assert_eq!(
        DepthChosen::Brief.resolved("Weshalb ging im Herbst mehr weg?", &[]),
        Depth::Brief
    );
    assert_eq!(
        DepthChosen::Detailed.resolved("Wann kam das letzte Gehalt?", &[]),
        Depth::Detailed
    );
    assert_eq!(
        DepthChosen::Thorough.resolved("Und im Juni?", &[turn_at(Some(Depth::Brief))]),
        Depth::Thorough
    );
}

/// A model that looks up the rent of March by its party, then writes `placed` whenever it is asked.
fn placing_the_rent(placed: &str) -> Scripted {
    Scripted::new(&[
        json!({ "action": "lookup", "tool": "partei", "query": "Wohnbau Musterstadt eG", "year": 2026, "month": 3 }),
        json!({ "action": "answer", "text": placed }),
        json!({ "action": "answer", "text": placed }),
    ])
}

const RENT_PLACED: &str = "Die Miete im März 2026 war 780,00 €. Das sind 94,0 % aller Ausgaben. Im Februar waren es 12,5 % weniger.";

#[test]
fn a_detailed_answer_loses_the_sentence_with_a_percent_no_lookup_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = placing_the_rent(RENT_PLACED);
    let asking = Asking {
        depth: Depth::Detailed,
        ..asked("Wie viel ging im März an die Wohnbau Musterstadt eG?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(
        answer.text,
        format!(
            "Die Miete im März 2026 war 780,00 €. Das sind 94,0 % aller Ausgaben.\n\n{LEFT_OUT}"
        )
    );
    assert_eq!(answer.way.corrected, ["12,5 %"]);
}

#[test]
fn a_brief_answer_is_judged_as_before_whatever_percent_it_names() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = placing_the_rent(RENT_PLACED);
    let asking = asked("Wie viel ging im März an die Wohnbau Musterstadt eG?");
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(answer.text, RENT_PLACED);
    assert!(answer.way.corrected.is_empty());
}

#[test]
fn a_percent_is_read_with_its_decimals_and_without_its_sign() {
    let read: Vec<u64> = crate::chat::percents::percents_in(
        "24,4 % und +8,3 % und 24,40 % und 100 Prozent und 1.234,5 %",
    )
    .collect();
    assert_eq!(read, [2440, 830, 2440, 10_000, 123_450]);
}

#[test]
fn a_percent_with_two_decimals_is_no_amount() {
    let read: Vec<String> = crate::chat::amounts::written_in(
        "24,40 % von 1.234,56 € und 8,30 Prozent, aber 12,50 Prozentpunkte",
    )
    .collect();
    assert_eq!(read, ["1.234,56€", "12,50€"]);
}

#[test]
fn a_detailed_answer_keeps_a_percent_a_lookup_wrote_with_a_second_decimal() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let placed = "Die Miete im März 2026 war 780,00 €. Das sind 94,00 % aller Ausgaben.";
    let model = placing_the_rent(placed);
    let asking = Asking {
        depth: Depth::Detailed,
        ..asked("Wie viel ging im März an die Wohnbau Musterstadt eG?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(answer.text, placed);
    assert!(answer.way.corrected.is_empty());
}

/// A played model that cannot think.
struct WithoutThinking(Scripted);

impl LocalModel for WithoutThinking {
    fn name(&self) -> String {
        self.0.name()
    }

    fn ask(&self, question: &crate::ollama::Question) -> Result<String, ModelError> {
        self.0.ask(question)
    }

    fn talk(&self, talk: &Talk, on: &mut dyn FnMut(Heard)) -> Result<Reply, ModelError> {
        self.0.talk(talk, on)
    }

    fn thinks(&self) -> bool {
        false
    }
}

#[test]
fn a_thorough_question_on_a_model_that_cannot_think_is_answered_in_detail() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_with_bookings(dir.path());
    let model = WithoutThinking(looking_up_once());
    let asking = Asking {
        depth: Depth::Thorough,
        ..asked("Was kosteten die Gitarrensaiten?")
    };
    let answer = answer(&conn, &model, &asking).unwrap();
    assert_eq!(answer.way.depth, Some(Depth::Detailed));
    assert!(
        model
            .0
            .asked_with()
            .iter()
            .all(|turn| turn.think == Think::Off)
    );
}

#[test]
fn a_chat_keeps_the_depth_chosen_for_it_and_a_new_one_takes_passend() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let chosen = new_chat(conn, "Wie lief der Oktober?", testing::t0()).unwrap();
    let new = new_chat(conn, "Was kostete das Notenpult?", testing::t0()).unwrap();
    set_depth(conn, chosen, DepthChosen::Thorough).unwrap();
    let listed = chats(conn).unwrap();
    let depth_of = |id: i64| listed.iter().find(|chat| chat.id == id).unwrap().depth;
    assert_eq!(depth_of(chosen), DepthChosen::Thorough);
    assert_eq!(depth_of(new), DepthChosen::Fitting);
}

#[test]
fn a_depth_the_archive_does_not_know_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Wie lief der Oktober?", testing::t0()).unwrap();
    assert!(
        conn.execute("UPDATE chats SET depth = 'lang' WHERE id = ?1", [chat])
            .is_err()
    );
}
