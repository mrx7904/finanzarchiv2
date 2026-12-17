use rusqlite::{Connection, params};

use super::*;
use crate::checks;
use crate::kinds::Kind;
use crate::money::Cents;
use crate::testing::{self, ready_at as ready};

fn document(conn: &Connection, number: u8, kind: Kind) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, text_state)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', ?4, 'text')",
        params![format!("{number:064x}"), kind.code(), format!("d{number}.pdf"), testing::t0().to_string()],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [id],
    )
    .unwrap();
    id
}

fn value(conn: &Connection, document: i64, reader: &str, field: &str, printed: &str, value: &str) {
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, read_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, 60.0, 520.0, 400.0, 531.0, 'x')",
        params![document, field, printed, value, reader],
    )
    .unwrap();
}

fn disputed(conn: &Connection, number: u8, invoice_number: &str) -> i64 {
    let id = document(conn, number, Kind::Invoice);
    value(conn, id, "code:3", "gross", "49,99", "4999");
    value(conn, id, "model:beispiel", "gross", "59,99", "5999");
    value(
        conn,
        id,
        "code:3",
        "invoice_number",
        invoice_number,
        invoice_number,
    );
    value(
        conn,
        id,
        "code:3",
        "sender",
        "Beispiel Stadtwerke GmbH",
        "Beispiel Stadtwerke GmbH",
    );
    checks::decide(conn, id, testing::t0()).unwrap();
    id
}

#[test]
fn what_waits_is_grouped_by_its_first_reason_with_a_question_and_the_line() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    disputed(conn, 1, "R-1");
    disputed(conn, 2, "R-2");
    let other = document(conn, 3, Kind::Other);
    checks::decide(conn, other, testing::t0()).unwrap();
    assert_eq!(
        groups(conn).unwrap(),
        [
            WaitingGroup {
                key: "check:kind".to_owned(),
                count: 1
            },
            WaitingGroup {
                key: "check:agree gross".to_owned(),
                count: 2
            }
        ]
    );
    assert_eq!(
        group_label("check:agree gross"),
        "Bruttobetrag ungleich gelesen"
    );
    let asked = questions(conn, "check:agree gross").unwrap();
    assert_eq!(asked.len(), 2);
    assert_eq!(
        asked[0].text,
        "Ist 49,99 € der Bruttobetrag von „Beispiel Stadtwerke GmbH“?"
    );
    assert_eq!(
        asked[0].readings.len(),
        2,
        "both readings beside each other"
    );
    assert_eq!(asked[0].readings[1].reader, "Modell");
    assert_eq!(asked[0].readings[0].rect, Some([60.0, 520.0, 400.0, 531.0]));
    assert_eq!(asked[0].readings[0].size, Some((595.0, 842.0)));
    assert_eq!(asked[0].pages, 1);
}

#[test]
fn every_reading_knows_its_own_page_and_the_question_all_pages() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 2, 842.0, 595.0)",
        [id],
    )
    .unwrap();
    conn.execute("UPDATE documents SET pages = 3 WHERE id = ?1", [id])
        .unwrap();
    conn.execute(
        "UPDATE field_values SET page = 2 WHERE document_id = ?1 AND reader LIKE 'model:%'",
        [id],
    )
    .unwrap();
    let asked = questions(conn, "check:agree gross").unwrap();
    assert_eq!(asked[0].page, 1, "opens on the page of the first reading");
    assert_eq!(asked[0].pages, 3);
    assert_eq!(asked[0].readings[0].page, Some(1));
    assert_eq!(asked[0].readings[0].size, Some((595.0, 842.0)));
    assert_eq!(asked[0].readings[1].page, Some(2));
    assert_eq!(asked[0].readings[1].size, Some((842.0, 595.0)));
    assert!(!asked[0].mail);
}

#[test]
fn a_mail_kept_as_its_text_is_asked_about_with_its_text() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    conn.execute(
        "UPDATE documents SET file_type = 'mail' WHERE id = ?1",
        [id],
    )
    .unwrap();
    let asked = questions(conn, "check:agree gross").unwrap();
    assert!(asked[0].mail);
}

#[test]
fn yes_confirms_the_value_and_the_document_is_filed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    let state = answer(conn, id, "check:agree gross", &Answer::Yes, testing::t0()).unwrap();
    assert_eq!(state, "filed");
    let (value, rule): (String, String) = conn
        .query_row(
            "SELECT v.value, x.rule FROM field_values v JOIN decisions x ON x.document_id = v.document_id
             WHERE v.document_id = ?1 AND v.field = 'gross' AND v.reader = 'owner'",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(value, "4999");
    assert_eq!(
        rule,
        checks::RULE_CHECKED,
        "the owner's value is a reader, no acceptance"
    );
}

#[test]
fn a_reading_or_a_typed_value_answers_no_and_a_wrong_amount_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    let refused = answer(
        conn,
        id,
        "check:agree gross",
        &Answer::Typed("12.50".into()),
        testing::t0(),
    )
    .unwrap_err();
    assert!(
        refused.to_string().contains("Punkt"),
        "the reason of Cents::parse_de: {refused}"
    );
    assert_eq!(
        answer(
            conn,
            id,
            "check:agree gross",
            &Answer::Reading(1),
            testing::t0()
        )
        .unwrap(),
        "filed"
    );
    let owner: String = conn
        .query_row(
            "SELECT value FROM field_values WHERE document_id = ?1 AND reader = 'owner'",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(owner, "5999");

    let other = disputed(conn, 2, "R-2");
    assert_eq!(
        answer(
            conn,
            other,
            "check:agree gross",
            &Answer::Typed("1.234,56 €".into()),
            testing::t0()
        )
        .unwrap(),
        "filed"
    );
    assert!(matches!(
        answer(
            conn,
            other,
            "check:agree gross",
            &Answer::Kind(Kind::Invoice),
            testing::t0()
        ),
        Err(AnswerError::Refused(Refused::Mismatch))
    ));
}

#[test]
fn an_unclear_kind_and_a_possible_duplicate_are_answered_too() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let other = document(conn, 1, Kind::Unknown);
    checks::decide(conn, other, testing::t0()).unwrap();
    assert_eq!(
        questions(conn, "check:kind").unwrap()[0].text,
        "Welche Art hat das Dokument?"
    );
    assert_eq!(
        answer(
            conn,
            other,
            "check:kind",
            &Answer::Kind(Kind::Other),
            testing::t0()
        )
        .unwrap(),
        "filed"
    );
    let rule: String = conn
        .query_row(
            "SELECT rule FROM decisions WHERE document_id = ?1",
            [other],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rule, checks::RULE_OWNER);

    let first = disputed(conn, 2, "R-7");
    let second = disputed(conn, 3, "R-7");
    answer(
        conn,
        first,
        "check:agree gross",
        &Answer::Yes,
        testing::t0(),
    )
    .unwrap();
    assert_eq!(
        answer(
            conn,
            second,
            "check:agree gross",
            &Answer::Yes,
            testing::t0()
        )
        .unwrap(),
        "waiting"
    );
    assert_eq!(
        questions(conn, "check:duplicate").unwrap().len(),
        2,
        "both wait, the owner decides"
    );
    assert!(
        matches!(
            answer(conn, second, "check:duplicate", &Answer::No, testing::t0()),
            Err(AnswerError::Refused(Refused::Mismatch))
        ),
        "a duplicate is answered no by deleting it"
    );
    assert_eq!(
        answer(conn, second, "check:duplicate", &Answer::Yes, testing::t0()).unwrap(),
        "filed"
    );
}

/// Two documents of one number, both agreed, so the second waits as a duplicate of the first, its original stored.
/// Gives the first, the second and the stored original of the second.
fn a_duplicate(conn: &Connection, root: &std::path::Path) -> (i64, i64, std::path::PathBuf) {
    let first = disputed(conn, 1, "R-7");
    let second = disputed(conn, 2, "R-7");
    answer(
        conn,
        first,
        "check:agree gross",
        &Answer::Yes,
        testing::t0(),
    )
    .unwrap();
    answer(
        conn,
        second,
        "check:agree gross",
        &Answer::Yes,
        testing::t0(),
    )
    .unwrap();
    let (sha256,): (String,) = conn
        .query_row(
            "SELECT sha256 FROM documents WHERE id = ?1",
            [second],
            |row| Ok((row.get(0)?,)),
        )
        .unwrap();
    let stored = crate::documents::stored_path(root, &sha256, crate::documents::FileType::Pdf);
    std::fs::create_dir_all(stored.parent().unwrap()).unwrap();
    std::fs::write(&stored, b"%PDF").unwrap();
    (first, second, stored)
}

#[test]
fn no_to_a_duplicate_deletes_it_into_the_trash_and_its_twin_is_filed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = dir.path().join("Archiv");
    let (first, second, stored) = a_duplicate(conn, &root);
    let moved = delete_duplicate(conn, &root, second, testing::t0())
        .unwrap()
        .to_trash(&root)
        .unwrap();
    assert!(moved.starts_with(dir.path().join(crate::documents::TRASH_FOLDER)));
    assert!(moved.to_string_lossy().ends_with("_d2.pdf"));
    assert!(!stored.exists());
    let left: i64 = conn
        .query_row(
            "SELECT count(*) FROM field_values WHERE document_id = ?1",
            [second],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0, "every row about it is gone");
    let state: String = conn
        .query_row(
            "SELECT state FROM documents WHERE id = ?1",
            [first],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "filed", "its twin is no duplicate any more");
    assert!(
        matches!(
            delete_duplicate(conn, &root, first, testing::t0()),
            Err(AnswerError::Refused(Refused::Mismatch))
        ),
        "only a document that waits as a duplicate is deleted this way"
    );
}

#[test]
fn a_deleted_duplicate_keeps_its_original_until_the_caller_moves_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = dir.path().join("Archiv");
    let (_, second, stored) = a_duplicate(conn, &root);
    delete_duplicate(conn, &root, second, testing::t0()).unwrap();
    assert!(
        stored.exists(),
        "a change taken back finds its file in place"
    );
}

#[test]
fn no_after_an_undone_filing_sets_the_document_aside() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    answer(conn, id, "check:agree gross", &Answer::Yes, testing::t0()).unwrap();
    checks::undo(conn, id, testing::t0()).unwrap();
    assert_eq!(questions(conn, "check:undone").unwrap().len(), 1);
    assert_eq!(
        answer(conn, id, "check:undone", &Answer::No, testing::t0()).unwrap(),
        "waiting"
    );
    assert!(groups(conn).unwrap().is_empty(), "it left Prüfen");
    let listed = crate::documents::list(conn).unwrap();
    assert_eq!(listed[0].state, "held");
}

#[test]
fn a_link_question_is_a_group_of_its_own_and_its_answer_links() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = document(conn, 1, Kind::Invoice);
    conn.execute("UPDATE documents SET state = 'filed' WHERE id = ?1", [id])
        .unwrap();
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    let mut bookings = Vec::new();
    for day in ["2026-03-03", "2026-03-20"] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, -4200, 'Lastschrift', 'Testhaus Energie', '')",
            params![account, day],
        )
        .unwrap();
        bookings.push(conn.last_insert_rowid());
    }
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, 'x')",
        params![id, serde_json::json!(bookings).to_string()],
    )
    .unwrap();
    assert!(groups(conn).unwrap().contains(&WaitingGroup {
        key: LINK.to_owned(),
        count: 1
    }));
    assert_eq!(group_label(LINK), "Zahlung zuordnen");
    let asked = questions(conn, LINK).unwrap();
    assert_eq!(asked[0].readings.len(), 2);
    assert!(
        asked[0].readings[1]
            .printed
            .starts_with("20.03.2026 · -42,00 €"),
        "{}",
        asked[0].readings[1].printed
    );
    answer(conn, id, LINK, &Answer::Reading(1), testing::t0()).unwrap();
    let linked: i64 = conn
        .query_row(
            "SELECT booking_id FROM links WHERE document_id = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(linked, bookings[1]);
    assert!(questions(conn, LINK).unwrap().is_empty());
}

#[test]
fn a_statement_that_does_not_add_up_is_asked_and_can_be_filed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = document(conn, 1, Kind::Statement);
    // No layout the archive knows: its balance check fails.
    checks::decide(conn, id, testing::t0()).unwrap();
    assert_eq!(
        groups(conn).unwrap(),
        [WaitingGroup {
            key: "check:balance".to_owned(),
            count: 1
        }],
        "it waits in a group of its own"
    );
    assert_eq!(group_label("check:balance"), "Kontostand geht nicht auf");
    let asked = questions(conn, "check:balance").unwrap();
    assert!(
        asked[0].text.ends_with("Trotzdem ablegen?"),
        "{}",
        asked[0].text
    );
    assert_eq!(
        answer(conn, id, "check:balance", &Answer::Yes, testing::t0()).unwrap(),
        "filed"
    );
}

#[test]
fn a_second_undo_is_not_filed_again_by_the_first_yes() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    answer(conn, id, "check:agree gross", &Answer::Yes, testing::t0()).unwrap();
    checks::undo(conn, id, testing::t0()).unwrap();
    assert_eq!(
        answer(conn, id, "check:undone", &Answer::Yes, testing::t0()).unwrap(),
        "filed"
    );
    checks::undo(conn, id, testing::t0()).unwrap();
    checks::decide(conn, id, testing::t0()).unwrap();
    let state: String = conn
        .query_row("SELECT state FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(state, "waiting");
}

fn booking(conn: &Connection, day: &str, cents: i64, other_side: &str) -> i64 {
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, ?3, 'Lastschrift', ?4, '')",
        params![account, day, cents, other_side],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn a_filed_document_without_a_date_is_asked_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = disputed(conn, 1, "R-1");
    assert_eq!(
        answer(conn, id, "check:agree gross", &Answer::Yes, testing::t0()).unwrap(),
        "filed"
    );
    let paid = booking(conn, "2026-03-05", -4999, "Beispiel Stadtwerke");
    assert_eq!(
        groups(conn).unwrap(),
        [WaitingGroup {
            key: DATE.to_owned(),
            count: 1
        }]
    );
    assert_eq!(group_label(DATE), "Datum fehlt");
    let asked = questions(conn, DATE).unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].document, id);
    assert_eq!(
        asked[0].text,
        "Welches Datum hat das Dokument von „Beispiel Stadtwerke GmbH“?"
    );
    assert!(matches!(
        answer(
            conn,
            id,
            DATE,
            &Answer::Typed("irgendwann".into()),
            testing::t0()
        ),
        Err(AnswerError::Refused(_))
    ));
    assert_eq!(
        answer(
            conn,
            id,
            DATE,
            &Answer::Typed("03.03.2026".into()),
            testing::t0()
        )
        .unwrap(),
        "filed"
    );
    let linked: i64 = conn
        .query_row(
            "SELECT booking_id FROM links WHERE document_id = ?1 AND undone_at IS NULL",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(linked, paid, "with its date the rules find its booking");
    assert!(groups(conn).unwrap().is_empty());

    let other = disputed(conn, 2, "R-2");
    answer(
        conn,
        other,
        "check:agree gross",
        &Answer::Yes,
        testing::t0(),
    )
    .unwrap();
    assert_eq!(
        groups(conn).unwrap(),
        [WaitingGroup {
            key: DATE.to_owned(),
            count: 1
        }]
    );
    assert_eq!(
        answer(conn, other, DATE, &Answer::No, testing::t0()).unwrap(),
        "filed"
    );
    assert!(groups(conn).unwrap().is_empty());
    assert!(matches!(
        answer(conn, other, DATE, &Answer::No, testing::t0()),
        Err(AnswerError::Refused(Refused::Mismatch))
    ));
}

#[test]
fn a_near_booking_and_a_receipt_of_another_gross_are_questions_of_their_own() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let filed = |number: u8, kind: Kind, gross: &str, day: &str| {
        let id = document(conn, number, kind);
        conn.execute("UPDATE documents SET state = 'filed' WHERE id = ?1", [id])
            .unwrap();
        value(conn, id, "code:3", "gross", gross, gross);
        value(conn, id, "code:3", "invoice_date", day, day);
        value(
            conn,
            id,
            "code:3",
            "sender",
            "Beispiel Musik",
            "Beispiel Musik",
        );
        id
    };
    let invoice = filed(1, Kind::Invoice, "1000", "2026-11-19");
    let receipt = filed(2, Kind::Receipt, "1039", "2026-11-20");
    let near = booking(conn, "2026-11-22", -1039, "Kartenzahlung");
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, 'x')",
        params![invoice, serde_json::json!([near]).to_string()],
    )
    .unwrap();
    let asked = questions(conn, LINK).unwrap();
    assert_eq!(
        asked[0].text,
        format!(
            "Betrag weicht um {} ab. Welche Buchung hat das Dokument von „Beispiel Musik“ bezahlt?",
            Cents::new(39)
        )
    );

    assert!(groups(conn).unwrap().contains(&WaitingGroup {
        key: PAIR.to_owned(),
        count: 1
    }));
    assert_eq!(group_label(PAIR), "Beleg und Rechnung");
    let pairs = questions(conn, PAIR).unwrap();
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].document, receipt);
    assert_eq!(pairs[0].text, "Gehört dieser Beleg zu dieser Rechnung?");
    assert_eq!(pairs[0].readings.len(), 1, "the invoice asked about");
    assert_eq!(pairs[0].readings[0].value, invoice.to_string());
    assert!(
        pairs[0].readings[0].printed.starts_with("19.11.2026 · "),
        "{}",
        pairs[0].readings[0].printed
    );
    assert!(matches!(
        answer(
            conn,
            receipt,
            PAIR,
            &Answer::Typed("ja".into()),
            testing::t0()
        ),
        Err(AnswerError::Refused(Refused::Mismatch))
    ));
    assert_eq!(
        answer(conn, receipt, PAIR, &Answer::Yes, testing::t0()).unwrap(),
        "filed"
    );
    assert_eq!(
        crate::payments::pair_of(conn, receipt).unwrap(),
        Some(crate::payments::DocumentPair::its_invoice(invoice))
    );
    assert!(questions(conn, PAIR).unwrap().is_empty());
}

#[test]
fn a_settlement_and_a_booking_before_the_date_say_what_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let filed = |number: u8, gross: &str, day: &str| {
        let id = document(conn, number, Kind::Invoice);
        conn.execute("UPDATE documents SET state = 'filed' WHERE id = ?1", [id])
            .unwrap();
        value(conn, id, "code:3", "gross", gross, gross);
        value(conn, id, "code:3", "invoice_date", day, day);
        value(
            conn,
            id,
            "code:3",
            "sender",
            "Muster Technik",
            "Muster Technik",
        );
        id
    };
    let by_card = filed(1, "4990", "2026-07-03");
    let settlement = booking(conn, "2026-07-28", -25_000, "MASTERCARD Abrechnung");
    value(
        conn,
        by_card,
        "code:3",
        crate::readers::means::PAID_WITH,
        "Kreditkarte",
        crate::readers::means::CREDIT_CARD,
    );
    let at_the_counter = filed(2, "3790", "2026-08-20");
    let early = booking(conn, "2026-08-12", -3_790, "Kartenzahlung");
    let unnamed = filed(3, "2590", "2026-07-05");
    for (asked, candidate) in [
        (by_card, settlement),
        (at_the_counter, early),
        (unnamed, settlement),
    ] {
        conn.execute(
            "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, 'x')",
            params![asked, serde_json::json!([candidate]).to_string()],
        )
        .unwrap();
    }
    let asked = questions(conn, LINK).unwrap();
    let text_of = |document: i64| {
        asked
            .iter()
            .find(|question| question.document == document)
            .map(|question| question.text.clone())
            .unwrap()
    };
    assert_eq!(
        text_of(by_card),
        "Mit Kreditkarte bezahlt. Gehört das Dokument von „Muster Technik“ zu dieser Abrechnung?"
    );
    assert_eq!(
        text_of(at_the_counter),
        "Buchung 8 Tage vor dem Datum. Welche Buchung hat das Dokument von „Muster Technik“ bezahlt?"
    );
    assert_eq!(
        text_of(unnamed),
        "Vielleicht mit Kreditkarte bezahlt. Gehört das Dokument von „Muster Technik“ zu dieser Abrechnung?"
    );
    answer(conn, by_card, LINK, &Answer::Yes, testing::t0()).unwrap();
    let part: i64 = conn
        .query_row(
            "SELECT cents FROM links WHERE document_id = ?1 AND undone_at IS NULL",
            [by_card],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(part, -4_990, "its own amount of the settlement");
}

#[test]
fn a_refusal_of_who_paid_an_invoice_says_its_reason() {
    for reason in [
        crate::paid_by::Refused::Invoice,
        crate::paid_by::Refused::Person,
        crate::paid_by::Refused::Transfer,
    ] {
        let told = reason.to_string();
        let answered = AnswerError::from(crate::paid_by::MarkError::Refused(reason));
        assert_eq!(answered.to_string(), told);
    }
}

#[test]
fn a_group_names_its_field_as_the_checks_name_it() {
    for field in [
        "gross",
        "vat_rate",
        "erstattung",
        "invoice_number",
        "period",
        "invoice_date",
    ] {
        assert_eq!(
            group_label(&key(checks::PRESENT, Some(field))),
            format!("{} fehlt", checks::field_label(field)),
            "{field}"
        );
    }
}

fn link_question(conn: &Connection, document: i64) {
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    let mut bookings = Vec::new();
    for day in ["2026-03-03", "2026-03-20"] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, -4200, 'Lastschrift', 'Testhaus Energie', '')",
            params![account, day],
        )
        .unwrap();
        bookings.push(conn.last_insert_rowid());
    }
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, 'x')",
        params![document, serde_json::json!(bookings).to_string()],
    )
    .unwrap();
}

#[test]
fn the_sequence_goes_through_the_groups_in_their_order_and_asks_each_document_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = disputed(conn, 1, "R-1");
    let second = disputed(conn, 2, "R-2");
    let unclear = document(conn, 3, Kind::Other);
    checks::decide(conn, unclear, testing::t0()).unwrap();
    link_question(conn, first);
    assert_eq!(questions(conn, LINK).unwrap()[0].document, first);

    let order: Vec<i64> = sequence(conn)
        .unwrap()
        .iter()
        .map(|question| question.document)
        .collect();
    assert_eq!(order, [unclear, first, second]);
}

#[test]
fn the_questions_waiting_count_a_document_asked_for_two_reasons_in_each() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = disputed(conn, 1, "R-1");
    disputed(conn, 2, "R-2");
    link_question(conn, first);

    let groups = groups(conn).unwrap();
    assert_eq!(questions_waiting(&groups), 3);
    assert_eq!(questions_waiting(&[]), 0);
}

#[test]
fn a_question_is_answered_by_the_kind_its_key_names_as_the_window_read_it() {
    let cases = [
        ("check:kind", AnswerKind::Kind, "kind"),
        ("link:choose", AnswerKind::Link, "link"),
        ("link:pair", AnswerKind::Pair, "pair"),
        ("link:paid-by", AnswerKind::PaidBy, "paidBy"),
        ("link:date", AnswerKind::MissingDate, "missingDate"),
        ("check:date invoice_date", AnswerKind::Date, "date"),
        ("check:duplicate", AnswerKind::Duplicate, "duplicate"),
        ("check:undone", AnswerKind::Undone, "undone"),
        ("check:balance", AnswerKind::Undone, "undone"),
        ("check:agree gross", AnswerKind::Check, "check"),
    ];
    for (key, kind, text) in cases {
        assert_eq!(answer_kind(key), kind, "{key}");
        assert_eq!(serde_json::to_value(kind).unwrap(), text);
    }
}

#[test]
fn a_key_this_version_does_not_know_is_answered_yes_or_no() {
    assert_eq!(answer_kind("check:something-new"), AnswerKind::Check);
}
