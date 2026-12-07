use super::*;
use crate::categorize::test_rows::{answer, opened, party_with_bookings, with_conn};
use crate::readers::model::tests::Scripted;

fn music() -> Context {
    Context {
        party: 1,
        name: "Beispiel Musik AB".into(),
        outgoing: 1,
        incoming: 0,
        typical: None,
        rhythm: None,
        kinds: Vec::new(),
        purposes: Vec::new(),
        senders: Vec::new(),
    }
}

fn two_categories() -> Vec<(i64, String, String)> {
    vec![
        (1, "Abos und Medien".into(), "out".into()),
        (2, "Gehalt und Lohn".into(), "in".into()),
    ]
}

#[test]
fn a_reply_that_names_no_category_of_the_list_is_no_answer() {
    for reply in [
        "Abos und Medien",
        "{}",
        r#"{"category":3}"#,
        r#"{"category":"Unbekannt"}"#,
    ] {
        let model = Scripted::new(vec![Ok(reply.into())]);
        assert!(
            matches!(
                ask(&model, &music(), &two_categories()),
                Err(ModelError::BadAnswer(_))
            ),
            "{reply}"
        );
    }
    let model = Scripted::new(vec![answer(NONE_FITS)]);
    assert_eq!(ask(&model, &music(), &two_categories()), Ok(None));
}

#[test]
fn a_party_the_model_gave_a_reply_that_is_no_json_waits_to_be_asked() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
    });
    let model = Scripted::new(vec![Ok("Abos und Medien".into())]);

    assert_eq!(crate::categorize::pass(&archive, &model, 40).unwrap(), None);
    let asked: Option<String> = with_conn(&archive, |conn| {
        conn.query_row("SELECT category_asked_at FROM parties", [], |row| {
            row.get(0)
        })
        .unwrap()
    });
    assert_eq!(asked, None);
}
