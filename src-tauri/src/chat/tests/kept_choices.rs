//! A question back as the archive keeps it: its choices with what each holds, whether one or several may be taken,
//! what the owner sent to it once, and the owner's reply as a question of the chat.

use super::*;

fn of_a_party(label: &str, detail: &str, cents: i64, count: u32) -> Choice {
    Choice {
        label: label.into(),
        detail: detail.into(),
        count: Some(count),
        cents: Some(cents),
        sides: Some(ChoiceSides {
            spending: Some(cents),
            income: None,
        }),
        within: None,
        by: By::App,
        thing: Some(Thing::Party(7)),
        first_month: Some("2026-01".into()),
        last_month: Some("2026-12".into()),
        preselected: false,
    }
}

fn asking_back() -> Answer {
    Answer {
        choices: vec![
            of_a_party("Beispiel Laden", "Lebensmittel", 24_000, 3),
            of_a_party("Beispiel Laden", "", 6_000, 1),
        ],
        choosing: Some(Choosing::One),
        ..answered(
            "„Beispiel Laden“ passt auf zwei Partner. Welchen Partner meinst du?",
            &[],
        )
    }
}

/// A chat of a question and the question back after it. Answers the chat and the id of the question back.
fn kept_asking_back(conn: &Connection) -> (i64, i64) {
    let chat = new_chat(conn, "Was ging an den Laden?", testing::t0()).unwrap();
    add_question(conn, chat, "Was ging an den Laden?", testing::t0()).unwrap();
    let back = add_answer(conn, chat, &asking_back(), testing::t0()).unwrap();
    (chat, back)
}

#[test]
fn a_question_back_is_kept_with_its_choices_and_whether_one_or_several_may_be_taken() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let (chat, _) = kept_asking_back(ready.connection());
    let kept = messages(ready.connection(), chat).unwrap();
    assert_eq!(kept[1].choices, asking_back().choices);
    assert_eq!(kept[1].choosing, Some(Choosing::One));
    assert_eq!((kept[1].chosen.clone(), kept[1].reply_to), (None, None));
    assert_eq!((kept[0].choosing, kept[0].choices.len()), (None, 0));
}

#[test]
fn what_the_owner_sent_to_a_question_back_is_kept_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let (chat, back) = kept_asking_back(conn);
    let first = Chosen {
        picked: vec![1],
        other: String::new(),
    };
    let second = Chosen {
        picked: vec![0],
        other: "Den anderen".into(),
    };
    assert!(choose(conn, back, &first).unwrap());
    assert!(!choose(conn, back, &second).unwrap());
    assert_eq!(messages(conn, chat).unwrap()[1].chosen, Some(first));
}

#[test]
fn a_message_that_asks_nothing_back_keeps_no_choice() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Was ging an Miete?", testing::t0()).unwrap();
    let question = add_question(conn, chat, "Was ging an Miete?", testing::t0()).unwrap();
    let answer = add_answer(conn, chat, &answered("780,00 €.", &[]), testing::t0()).unwrap();
    for message in [question, answer] {
        assert!(!choose(conn, message, &Chosen::default()).unwrap());
    }
    assert!(
        messages(conn, chat)
            .unwrap()
            .iter()
            .all(|kept| kept.chosen.is_none())
    );
}

#[test]
fn the_owners_reply_is_told_as_a_question_of_the_chat_after_the_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let (chat, back) = kept_asking_back(conn);
    let reply = add_reply(conn, back, "Gemeint: Beispiel Laden", testing::t0()).unwrap();
    add_answer(conn, chat, &answered("240,00 €.", &[]), testing::t0()).unwrap();
    let kept = messages(conn, chat).unwrap();
    assert_eq!(kept[2].id, reply);
    assert_eq!(
        (kept[2].role, kept[2].reply_to),
        (ChatRole::Owner, Some(back))
    );
    let turns = history(conn, chat).unwrap();
    let questions: Vec<&str> = turns.iter().map(|turn| turn.question.as_str()).collect();
    assert_eq!(
        questions,
        ["Was ging an den Laden?", "Gemeint: Beispiel Laden"]
    );
    assert_eq!(turns[1].answer, "240,00 €.");
}

#[test]
fn a_question_back_is_told_again_with_what_each_choice_holds() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let (chat, _) = kept_asking_back(ready.connection());
    let turns = history(ready.connection(), chat).unwrap();
    assert_eq!(
        turns[0].answer,
        "„Beispiel Laden“ passt auf zwei Partner. Welchen Partner meinst du?\n\n\
         - Beispiel Laden (Lebensmittel): Ausgaben 240,00 € in 3 Buchungen\n\
         - Beispiel Laden: Ausgaben 60,00 € in 1 Buchung"
    );
}

#[test]
fn a_choice_is_told_with_as_much_as_it_holds() {
    let only_cents = Choice {
        count: None,
        sides: None,
        ..of_a_party("Testkategorie Auto", "", -1_250, 0)
    };
    let only_count = Choice {
        cents: None,
        sides: None,
        ..of_a_party("Testkonto", "", 0, 2)
    };
    let told = Turn::of(
        "Was?",
        &Answer {
            choices: vec![only_cents, only_count, Choice::by_the_model("Netto".into())],
            ..answered("Welche?", &[])
        },
    );
    assert_eq!(
        told.answer,
        "Welche?\n\n- Testkategorie Auto: 12,50 €\n- Testkonto: 2 Buchungen\n- Netto"
    );
}

#[test]
fn the_reading_an_answer_took_is_kept_with_the_others_it_offers() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let chat = new_chat(conn, "Was im Sommer?", testing::t0()).unwrap();
    let reading = Reading {
        taken: "Sommer als Juni bis August 2026".into(),
        offers: vec![Offer {
            label: "Juli bis September 2026".into(),
            question: "Und für Juli bis September 2026?".into(),
        }],
    };
    let answer = Answer {
        reading: Some(reading.clone()),
        ..answered("300,00 €.", &[])
    };
    add_answer(conn, chat, &answer, testing::t0()).unwrap();
    assert_eq!(messages(conn, chat).unwrap()[0].reading, Some(reading));
}

#[test]
fn a_reply_to_a_question_back_that_is_gone_is_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let (chat, back) = kept_asking_back(conn);
    let refused = add_reply(conn, back + 10, "Gemeint: Beispiel Laden", testing::t0());
    assert!(matches!(refused, Err(rusqlite::Error::QueryReturnedNoRows)));
    assert_eq!(messages(conn, chat).unwrap().len(), 2);
}

#[test]
fn a_question_back_an_owner_message_followed_is_sent_and_takes_no_choice() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let (chat, back) = kept_asking_back(conn);
    add_question(conn, chat, "Beispiel Laden", testing::t0()).unwrap();
    assert_eq!(
        messages(conn, chat).unwrap()[1].chosen,
        Some(Chosen::default())
    );
    assert!(!choose(conn, back, &Chosen::default()).unwrap());
    let refused = checked_reply(
        conn,
        chat,
        back,
        Chosen {
            picked: vec![0],
            other: String::new(),
        },
    )
    .unwrap();
    assert_eq!(refused, Err(Unfit::Sent));
}

#[test]
fn a_reply_is_kept_only_to_an_open_question_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = testing::ready_at(dir.path());
    let conn = ready.connection();
    let (chat, back) = kept_asking_back(conn);
    let plain = add_answer(conn, chat, &answered("780,00 €.", &[]), testing::t0()).unwrap();
    let reply = add_reply(conn, back, "Gemeint: Beispiel Laden", testing::t0()).unwrap();
    for refused in [back - 1, plain, reply, back] {
        let added = add_reply(conn, refused, "Noch einmal", testing::t0());
        assert!(
            matches!(added, Err(rusqlite::Error::QueryReturnedNoRows)),
            "{refused}"
        );
    }
    assert_eq!(messages(conn, chat).unwrap().len(), 4);
}

/// The reply sent to the question back of `kept_asking_back`.
fn reply_of(chosen: &[usize], other: &str) -> CheckedReply {
    CheckedReply {
        card: 2,
        choices: asking_back().choices,
        chosen: Chosen {
            picked: chosen.to_vec(),
            other: other.into(),
        },
    }
}

#[test]
fn a_reply_is_asked_as_what_was_meant_told_apart_where_two_choices_share_a_label() {
    assert_eq!(
        reply_of(&[0], "").sentence(),
        "Gemeint: Beispiel Laden (Lebensmittel)"
    );
    assert_eq!(reply_of(&[], "der am Markt").sentence(), "der am Markt");
    assert_eq!(
        reply_of(&[1], "nur 2026").sentence(),
        "Gemeint: Beispiel Laden. nur 2026"
    );
}

#[test]
fn a_side_whose_refunds_outweigh_it_is_told_as_refunds() {
    let refunded = Choice {
        sides: Some(ChoiceSides {
            spending: Some(-200_000),
            income: None,
        }),
        ..of_a_party("Beispiel Laden", "", -200_000, 2)
    };
    assert_eq!(
        refunded.amount().as_deref(),
        Some("Erstattungen überwiegen um 2.000,00 €"),
        "the card writes the net as what it is"
    );
    let told = Turn::of(
        "Was?",
        &Answer {
            choices: vec![refunded],
            ..answered("Welche?", &[])
        },
    );
    assert_eq!(
        told.answer,
        "Welche?\n\n- Beispiel Laden: Erstattungen überwiegen um 2.000,00 € in 2 Buchungen"
    );
}

#[test]
fn a_choice_of_both_sides_names_its_count_before_them() {
    let both = Choice {
        sides: Some(ChoiceSides {
            spending: Some(24_000),
            income: Some(2_000),
        }),
        ..of_a_party("Beispiel Laden", "", 24_000, 4)
    };
    let told = Turn::of(
        "Was?",
        &Answer {
            choices: vec![both],
            ..answered("Welche?", &[])
        },
    );
    assert_eq!(
        told.answer,
        "Welche?\n\n- Beispiel Laden: 4 Buchungen, Ausgaben 240,00 €, Einnahmen 20,00 €"
    );
}

#[test]
fn a_choice_without_a_booking_in_its_period_says_so() {
    let empty = Choice {
        sides: Some(ChoiceSides::default()),
        ..of_a_party("Beispiel Laden", "", 0, 0)
    };
    assert_eq!(
        crate::chat::kept::choice_in_words(&empty),
        "Beispiel Laden: keine Buchung"
    );
}
