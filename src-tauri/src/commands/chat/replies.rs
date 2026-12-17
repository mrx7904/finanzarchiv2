//! The owner's reply to a question back as the window sends it: refused where it does not fit, kept with what it
//! chose and the answer in one transaction, or nothing of them.

use super::tests::{answer, asking};
use super::*;
use crate::chat::{By, Choice, ChoiceSides, Choosing, Thing};
use crate::commands::ErrorKind;

/// A choice of the app for the party `id`.
fn of_a_party(label: &str, id: i64, cents: i64) -> Choice {
    Choice {
        label: label.into(),
        detail: String::new(),
        count: Some(2),
        cents: Some(cents),
        sides: Some(ChoiceSides {
            spending: Some(cents),
            income: None,
        }),
        within: None,
        by: By::App,
        thing: Some(Thing::Party(id)),
        first_month: Some("2026-01".into()),
        last_month: Some("2026-12".into()),
        preselected: false,
    }
}

/// A chat whose question was asked back with one of two parties. Answers the chat and the question back.
fn asked_back(conn: &rusqlite::Connection) -> (i64, i64) {
    let card = Answer {
        choices: vec![
            of_a_party("Beispiel Laden Nord", 1, -24_000),
            of_a_party("Beispiel Laden Süd", 2, -6_000),
        ],
        choosing: Some(Choosing::One),
        ..answer("„Laden“ passt auf mehrere Partner. Welchen Partner meinst du?")
    };
    let kept = keep(
        conn,
        None,
        &asking("Was ging an den Laden?", chat::DepthChosen::Brief),
        card,
    )
    .unwrap();
    (i64::from(kept.chat), i64::from(kept.answer.id))
}

fn sent(message: i64, chosen: &[u32], other: &str) -> Option<ChatReply> {
    Some(ChatReply {
        message: u32::try_from(message).unwrap(),
        chosen: chosen.to_vec(),
        other: other.into(),
    })
}

/// The reply as the command asks it, after it was checked.
fn reply_asked(conn: &rusqlite::Connection, chat: i64, reply: Option<ChatReply>) -> ToAsk {
    let checked = reply_of(conn, Some(u32::try_from(chat).unwrap()), reply)
        .unwrap()
        .unwrap();
    ToAsk {
        question: checked.sentence(),
        reply: Some(checked),
        ..asking("", chat::DepthChosen::Brief)
    }
}

fn refusal(conn: &rusqlite::Connection, chat: i64, reply: Option<ChatReply>) -> String {
    let refused = reply_of(conn, Some(u32::try_from(chat).unwrap()), reply).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Refused);
    refused.message
}

#[test]
fn a_reply_is_kept_with_what_it_chose_and_the_answer_after_it() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (chat, card) = asked_back(conn);
    let asked = reply_asked(conn, chat, sent(card, &[1], ""));
    let kept = keep(conn, Some(chat), &asked, answer("An Süd gingen 60,00 €.")).unwrap();
    assert_eq!(kept.answer.text, "An Süd gingen 60,00 €.");
    let rows: Vec<ChatMessageRow> = chat::messages(conn, chat)
        .unwrap()
        .iter()
        .map(|message| message_row(conn, message).unwrap())
        .collect();
    assert_eq!(
        rows[1].chosen,
        Some(ChatChosen {
            picked: vec![1],
            other: String::new()
        })
    );
    assert_eq!(
        (rows[2].text.as_str(), rows[2].reply_to),
        (
            "Gemeint: Beispiel Laden Süd",
            Some(u32::try_from(card).unwrap())
        )
    );
    assert_eq!(rows.len(), 4);
}

#[test]
fn a_question_back_is_sent_to_the_window_with_its_typed_choices() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (chat, _) = asked_back(conn);
    let row = message_row(conn, &chat::messages(conn, chat).unwrap()[1]).unwrap();
    assert_eq!(row.choosing, Some(Choosing::One));
    assert_eq!(row.chosen, None);
    assert_eq!(
        row.choices[0],
        ChatChoice {
            label: "Beispiel Laden Nord".into(),
            detail: String::new(),
            count: Some(2),
            amount: Some("Ausgaben 240,00 €".into()),
            by: By::App,
            preselected: false,
        }
    );
}

#[test]
fn a_reply_that_does_not_fit_its_question_back_is_refused_with_why() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (chat, card) = asked_back(conn);
    let (other_chat, _) = asked_back(conn);
    let question = card - 1;
    let cases = [
        (chat, sent(card, &[2], ""), "Diese Auswahl gibt es nicht."),
        (
            chat,
            sent(card, &[0, 1], ""),
            "Hier lässt sich nur eine Antwort wählen.",
        ),
        (
            chat,
            sent(card, &[], "  "),
            "Wähle eine Antwort oder schreibe unter „Andere“.",
        ),
        (
            chat,
            sent(question, &[0], ""),
            "Diese Nachricht ist keine Rückfrage dieses Chats.",
        ),
        (
            other_chat,
            sent(card, &[0], ""),
            "Diese Nachricht ist keine Rückfrage dieses Chats.",
        ),
    ];
    for (asked_in, reply, why) in cases {
        assert_eq!(refusal(conn, asked_in, reply), why);
    }
}

#[test]
fn a_reply_sent_twice_is_kept_once() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (chat, card) = asked_back(conn);
    let first = reply_asked(conn, chat, sent(card, &[0], ""));
    let second = reply_asked(conn, chat, sent(card, &[1], ""));
    keep(conn, Some(chat), &first, answer("240,00 €.")).unwrap();
    let refused = keep(conn, Some(chat), &second, answer("60,00 €.")).unwrap_err();
    assert_eq!(refused.message, "Die Auswahl ist schon gesendet.");
    assert_eq!(chat::messages(conn, chat).unwrap().len(), 4);
    assert_eq!(
        refusal(conn, chat, sent(card, &[1], "")),
        "Die Auswahl ist schon gesendet."
    );
}

#[test]
fn a_reply_whose_answer_cannot_be_kept_keeps_nothing_of_what_it_chose() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (chat, card) = asked_back(conn);
    let asked = reply_asked(conn, chat, sent(card, &[0], "und die Filiale"));
    conn.execute_batch(
        "CREATE TEMP TRIGGER no_answer BEFORE INSERT ON chat_messages WHEN NEW.role = 'archive'
         BEGIN SELECT RAISE(ABORT, 'voll'); END;",
    )
    .unwrap();
    assert!(keep(conn, Some(chat), &asked, answer("240,00 €.")).is_err());
    let kept = chat::messages(conn, chat).unwrap();
    assert_eq!((kept.len(), kept[1].chosen.clone()), (2, None));
}

#[test]
fn a_reply_without_a_chat_is_refused() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (_, card) = asked_back(conn);
    let refused = reply_of(conn, None, sent(card, &[0], "")).unwrap_err();
    assert_eq!(
        refused.message,
        "Diese Nachricht ist keine Rückfrage dieses Chats."
    );
}
