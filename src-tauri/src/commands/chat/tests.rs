use super::*;
use crate::chat::Way;

pub(super) fn asking(question: &str, depth: chat::DepthChosen) -> ToAsk {
    ToAsk {
        path: std::path::PathBuf::new(),
        question: question.into(),
        history: Vec::new(),
        range: Some(2026),
        depth,
        reply: None,
    }
}

pub(super) fn answer(text: &str) -> Answer {
    Answer {
        text: text.into(),
        sources: Vec::new(),
        lookups: Vec::new(),
        steps: Vec::new(),
        proofs: Vec::new(),
        checked: 0,
        asked: Vec::new(),
        thinking: String::new(),
        found: Vec::new(),
        choices: Vec::new(),
        choosing: None,
        reading: None,
        model: String::new(),
        in_place_of: None,
        way: Way::default(),
    }
}

#[test]
fn a_question_whose_answer_cannot_be_kept_is_not_kept_either() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    conn.execute_batch(
        "CREATE TEMP TRIGGER no_answer BEFORE INSERT ON chat_messages WHEN NEW.role = 'archive'
         BEGIN SELECT RAISE(ABORT, 'voll'); END;",
    )
    .unwrap();
    let asking = asking("Was kostet der Strom?", chat::DepthChosen::Fitting);
    assert!(keep(conn, None, &asking, answer("Nichts gefunden.")).is_err());
    let kept: (i64, i64) = conn
        .query_row(
            "SELECT (SELECT count(*) FROM chats), (SELECT count(*) FROM chat_messages)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(kept, (0, 0));
}

#[test]
fn a_question_keeps_the_depth_chosen_with_its_chat() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let first = asking("Wie lief der Oktober?", chat::DepthChosen::Detailed);
    let kept = keep(conn, None, &first, answer("Nichts gefunden.")).unwrap();
    let chat = Some(i64::from(kept.chat));
    let depth = || chat::chats(conn).unwrap()[0].depth;
    assert_eq!(depth(), chat::DepthChosen::Detailed);
    let next = asking("Und der September?", chat::DepthChosen::Brief);
    keep(conn, chat, &next, answer("Nichts gefunden.")).unwrap();
    assert_eq!(depth(), chat::DepthChosen::Brief);
}
