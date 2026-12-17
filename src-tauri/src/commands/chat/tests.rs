use super::*;
use crate::chat::Way;

#[test]
fn a_question_whose_answer_cannot_be_kept_is_not_kept_either() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    conn.execute_batch(
        "CREATE TEMP TRIGGER no_answer BEFORE INSERT ON chat_messages WHEN NEW.role = 'archive'
         BEGIN SELECT RAISE(ABORT, 'voll'); END;",
    )
    .unwrap();
    let asking = ToAsk {
        path: std::path::PathBuf::new(),
        question: "Was kostet der Strom?".into(),
        history: Vec::new(),
        range: Some(2026),
    };
    let answer = Answer {
        text: "Nichts gefunden.".into(),
        sources: Vec::new(),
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
        way: Way::default(),
    };
    assert!(keep(conn, None, &asking, answer).is_err());
    let kept: (i64, i64) = conn
        .query_row(
            "SELECT (SELECT count(*) FROM chats), (SELECT count(*) FROM chat_messages)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(kept, (0, 0));
}
