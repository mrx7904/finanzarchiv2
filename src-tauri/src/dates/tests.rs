use jiff::civil::date;

use super::*;
use crate::archive::{self, Opened};
use crate::review::{self, Answer};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// An invented document row with one page, taken in at `t0`, the 25th of November 2026.
fn document(conn: &Connection, number: u8, kind: Kind, state: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, text_state, state)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', ?4, 'text', ?5)",
        params![
            format!("{number:064x}"),
            kind.code(),
            format!("d{number}.pdf"),
            testing::t0().to_string(),
            state
        ],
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

/// The document came with a mail of that moment: its file waited in the folder of the mail's hash.
fn from_mail(conn: &Connection, document: i64, number: u8, received: &str) {
    let hash = format!("{number:016x}{:048x}", 0);
    conn.execute(
        "INSERT INTO mail_messages (message_hash, received_at, looked_at, verdict, taken) VALUES (?1, ?2, 'x', 'Übernommen', 1)",
        params![hash, received],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO intake_jobs (source, path, name, stage, document_id, created_at, updated_at)
         VALUES ('mail', ?1, 'rechnung.pdf', 'filed', ?2, 'x', 'x')",
        params![
            format!("/beispiel/Mail-Eingang/{}/rechnung.pdf", &hash[..16]),
            document
        ],
    )
    .unwrap();
}

/// The text of page 1, line after line.
fn lines(conn: &Connection, document: i64, texts: &[&str]) {
    for (number, text) in (1u32..).zip(texts) {
        let top = 800.0 - 20.0 * f64::from(number);
        conn.execute(
            "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, ?3, 60.0, ?4, 400.0, ?5)",
            params![document, number, text, top - 11.0, top],
        )
        .unwrap();
    }
}

/// A value as a reader stored it, on a line of page 1.
fn value(conn: &Connection, document: i64, reader: &str, field: &str, printed: &str, value: &str) {
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, read_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, 60.0, 689.0, 400.0, 700.0, 'x')",
        params![document, field, printed, value, reader],
    )
    .unwrap();
}

/// An invented invoice that passes every other check: code and the model read the same gross.
fn invoice(conn: &Connection, number: u8, state: &str) -> i64 {
    let id = document(conn, number, Kind::Invoice, state);
    for reader in ["code:16", "model:beispiel"] {
        value(conn, id, reader, "gross", "11,90", "1190");
    }
    value(
        conn,
        id,
        "code:16",
        "sender",
        "Beispiel Laden GmbH",
        "Beispiel Laden GmbH",
    );
    let invoice_number = format!("R-{number}");
    value(
        conn,
        id,
        "code:16",
        "invoice_number",
        &invoice_number,
        &invoice_number,
    );
    id
}

fn state(conn: &Connection, document: i64) -> String {
    conn.query_row(
        "SELECT state FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )
    .unwrap()
}

fn stored(conn: &Connection, document: i64, reader: &str, field: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM field_values WHERE document_id = ?1 AND reader LIKE ?2 AND field = ?3",
        params![document, reader, field],
        |row| row.get(0),
    )
    .optional()
    .unwrap()
}

/// Midday, so the owner's day is the 18th of June 2026 in every time zone a test runs in.
const MAIL: &str = "2026-06-18T10:00:00Z";

#[test]
fn a_date_twenty_years_before_the_mail_is_asked_with_the_date_of_the_text_first() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = invoice(conn, 1, "open");
    from_mail(conn, id, 1, MAIL);
    lines(
        conn,
        id,
        &[
            "Beispiel Laden GmbH",
            "Kunde seit 17.07.06",
            "Lieferdatum 17.06.2026",
            "Rechnungsbetrag 11,90",
        ],
    );
    // The model took the line of the customer for the date.
    value(
        conn,
        id,
        "model:beispiel",
        "invoice_date",
        "17.07.06",
        "2006-07-17",
    );
    let verdict = checks::decide(conn, id, testing::t0()).unwrap();
    assert!(
        !verdict.filed(),
        "a date of 2006 never files a document of 2026"
    );
    let failed: Vec<(&str, &str)> = verdict
        .outcomes
        .iter()
        .filter(|outcome| !outcome.passed)
        .map(|outcome| (outcome.check, outcome.detail.as_str()))
        .collect();
    assert_eq!(
        failed,
        [(
            checks::PLAUSIBLE,
            "Das Datum 17.07.2006 passt nicht zum Eingang am 18.06.2026."
        )]
    );
    let key = format!("{} invoice_date", checks::PLAUSIBLE);
    assert_eq!(review::groups(conn).unwrap(), [(key.clone(), 1)]);
    assert_eq!(review::group_label(&key), "Datum unplausibel");
    let asked = review::questions(conn, &key).unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].text,
        "Welches Datum hat das Dokument von „Beispiel Laden GmbH“?"
    );
    let offered: Vec<(&str, &str)> = asked[0]
        .readings
        .iter()
        .map(|reading| (reading.reader.as_str(), reading.value.as_str()))
        .collect();
    assert_eq!(
        offered,
        [("Text", "2026-06-17"), ("Mail", "2026-06-18")],
        "the date near a date word first, then the day of the mail"
    );
    assert_eq!(asked[0].readings[0].page, Some(1), "with its line");
    assert!(
        review::answer(conn, id, &key, &Answer::No, testing::t0()).is_err(),
        "a date that is asked is answered with a date"
    );
    assert_eq!(
        review::answer(conn, id, &key, &Answer::Reading(0), testing::t0()).unwrap(),
        "filed"
    );
    assert_eq!(
        stored(conn, id, "owner", "invoice_date").as_deref(),
        Some("2026-06-17")
    );
    // The owner's answer is a correction and stays, whatever is checked later.
    assert!(checks::decide(conn, id, testing::t0()).unwrap().filed());
    assert_eq!(
        stored(conn, id, "owner", "invoice_date").as_deref(),
        Some("2026-06-17")
    );
    assert!(review::groups(conn).unwrap().is_empty());
}

#[test]
fn a_date_that_is_not_plausible_stays_the_owners_when_typed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // An invoice of a mail that names a day years before: the owner says its date is right.
    let id = invoice(conn, 1, "open");
    from_mail(conn, id, 1, MAIL);
    value(
        conn,
        id,
        "code:16",
        "invoice_date",
        "02.03.2019",
        "2019-03-02",
    );
    assert!(!checks::decide(conn, id, testing::t0()).unwrap().filed());
    let key = format!("{} invoice_date", checks::PLAUSIBLE);
    assert_eq!(
        review::answer(
            conn,
            id,
            &key,
            &Answer::Typed("02.03.2019".into()),
            testing::t0()
        )
        .unwrap(),
        "filed"
    );
    assert_eq!(
        stored(conn, id, "owner", "invoice_date").as_deref(),
        Some("2019-03-02")
    );
}

#[test]
fn a_plausible_date_files_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let dated = |number: u8, day: &str| {
        let id = invoice(conn, number, "open");
        value(conn, id, "code:16", "invoice_date", day, day);
        id
    };
    // The day before its mail.
    let by_mail = dated(1, "2026-06-17");
    from_mail(conn, by_mail, 1, MAIL);
    let verdict = checks::decide(conn, by_mail, testing::t0()).unwrap();
    assert!(verdict.filed(), "{:?}", verdict.outcomes);
    assert!(
        verdict
            .outcomes
            .iter()
            .any(|outcome| outcome.check == checks::PLAUSIBLE && outcome.passed)
    );
    // Of a mail: from 3 years before its day to 3 days after.
    let mailed = |number: u8, day: &str| {
        let id = dated(number, day);
        from_mail(conn, id, number, MAIL);
        id
    };
    let days_after = mailed(2, "2026-06-21");
    let years_before = mailed(3, "2023-06-18");
    let too_late = mailed(4, "2026-06-22");
    let too_early = mailed(5, "2023-06-17");
    // Without a mail no day of arrival says anything of the date: a paper of years ago taken in from a folder files.
    let from_a_folder = dated(7, "2015-03-02");
    // No date: nothing to check, the filed document is asked for it.
    let undated_one = invoice(conn, 6, "open");
    let filed = |id: i64| checks::decide(conn, id, testing::t0()).unwrap().filed();
    assert!(filed(days_after));
    assert!(filed(years_before));
    assert!(!filed(too_late));
    assert!(!filed(too_early));
    assert!(filed(from_a_folder));
    assert!(filed(undated_one));
    assert_eq!(undated(conn).unwrap(), [undated_one]);
    assert!(plausible(date(2026, 6, 21), date(2026, 6, 18)));
    assert!(!plausible(date(2026, 6, 22), date(2026, 6, 18)));
    assert!(plausible(date(2023, 6, 18), date(2026, 6, 18)));
    assert!(!plausible(date(2023, 6, 17), date(2026, 6, 18)));
}

#[test]
fn a_date_the_text_layer_split_is_the_one_day_it_can_be() {
    let arrived = date(2026, 6, 18);
    assert_eq!(
        mend_split("Rechnungsdatum 17.7.06.2026", arrived),
        "Rechnungsdatum 17.06.2026"
    );
    assert_eq!(
        mend_split("Rechnungsdatum 1.7.06.2026", arrived),
        "Rechnungsdatum 1.7.06.2026",
        "the 1st and the 7th of June are both plausible"
    );
    assert_eq!(
        mend_split("Rechnungsdatum 17.7.06.2026", date(2021, 1, 4)),
        "Rechnungsdatum 17.7.06.2026",
        "no reading is plausible"
    );
    assert_eq!(
        mend_split("Rechnungsdatum 17.06.2026", arrived),
        "Rechnungsdatum 17.06.2026"
    );
    assert_eq!(
        mend_split("Nr. 4.17.7.06.2026", arrived),
        "Nr. 4.17.7.06.2026",
        "figures go on before it"
    );

    // The reader by code reads the mended line.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = document(conn, 1, Kind::Invoice, "open");
    from_mail(conn, id, 1, MAIL);
    lines(
        conn,
        id,
        &[
            "Beispiel Laden GmbH",
            "Rechnungsnummer R-7",
            "Rechnungsdatum 17.7.06.2026",
            "Rechnungsbetrag 11,90",
        ],
    );
    crate::readers::read_document(conn, id, Kind::Invoice, testing::t0()).unwrap();
    assert_eq!(
        stored(conn, id, "code:%", "invoice_date").as_deref(),
        Some("2026-06-17")
    );
    let line: String = conn
        .query_row(
            "SELECT text FROM page_lines WHERE document_id = ?1 AND line = 3",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(line, "Rechnungsdatum 17.7.06.2026", "the stored text stays");
}

#[test]
fn a_contract_and_a_delivery_note_without_a_date_are_asked_with_the_day_of_the_mail_first() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let contract = document(conn, 1, Kind::Contract, "filed");
    from_mail(conn, contract, 1, MAIL);
    value(conn, contract, "code:16", "title", "Vertrag", "Vertrag");
    let note = document(conn, 2, Kind::Delivery, "filed");
    let dated = document(conn, 3, Kind::Contract, "filed");
    value(conn, dated, "code:16", "date", "02.03.2026", "2026-03-02");
    // A notice is not asked.
    document(conn, 4, Kind::Notice, "filed");
    assert_eq!(undated(conn).unwrap(), [contract, note]);
    assert_eq!(
        review::groups(conn).unwrap(),
        [(review::DATE.to_owned(), 2)]
    );
    let asked = review::questions(conn, review::DATE).unwrap();
    assert_eq!(asked[0].document, contract);
    assert_eq!(asked[0].text, "Welches Datum hat das Dokument?");
    assert_eq!(asked[0].field.as_deref(), Some("date"));
    assert_eq!(
        (
            asked[0].readings[0].reader.as_str(),
            asked[0].readings[0].value.as_str()
        ),
        ("Mail", "2026-06-18")
    );
    assert!(asked[1].readings.is_empty(), "no mail, nothing to offer");
    assert_eq!(
        review::answer(
            conn,
            contract,
            review::DATE,
            &Answer::Reading(0),
            testing::t0()
        )
        .unwrap(),
        "filed"
    );
    assert_eq!(
        stored(conn, contract, "owner", "date").as_deref(),
        Some("2026-06-18")
    );
    // "Ohne Datum" stays possible.
    assert_eq!(
        review::answer(conn, note, review::DATE, &Answer::No, testing::t0()).unwrap(),
        "filed"
    );
    assert!(undated(conn).unwrap().is_empty());
    assert!(review::groups(conn).unwrap().is_empty());
}

#[test]
fn the_documents_already_filed_are_checked_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // The model's date of 2006 on a document of a mail of 2026.
    let old = invoice(conn, 1, "filed");
    from_mail(conn, old, 1, MAIL);
    value(
        conn,
        old,
        "model:beispiel",
        "invoice_date",
        "17.07.06",
        "2006-07-17",
    );
    // The code of before read a split date as a day of 2006.
    let split = document(conn, 2, Kind::Invoice, "filed");
    from_mail(conn, split, 2, MAIL);
    lines(
        conn,
        split,
        &[
            "Beispiel Werkstatt GmbH",
            "Rechnungsnummer W-2",
            "Rechnungsdatum 17.7.06.2026",
            "Rechnungsbetrag 11,90",
        ],
    );
    value(
        conn,
        split,
        "code:16",
        "invoice_date",
        "17.7.06",
        "2006-07-17",
    );
    value(conn, split, "model:beispiel", "gross", "11,90", "1190");
    // The owner's date stays, whatever it is.
    let owners = invoice(conn, 3, "filed");
    value(
        conn,
        owners,
        "owner",
        "invoice_date",
        "17.07.2006",
        "2006-07-17",
    );
    // A plausible date is not touched.
    let fine = invoice(conn, 4, "filed");
    value(
        conn,
        fine,
        "code:16",
        "invoice_date",
        "20.11.2026",
        "2026-11-20",
    );
    let decisions = |conn: &Connection| -> i64 {
        conn.query_row("SELECT count(*) FROM decisions", [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(recheck_once(conn, testing::t0()).unwrap(), 2);
    assert_eq!(state(conn, old), "waiting");
    let reason: String = conn
        .query_row(
            "SELECT detail FROM field_checks WHERE document_id = ?1 AND check_id = ?2 AND passed = 0",
            params![old, checks::PLAUSIBLE],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        reason,
        "Das Datum 17.07.2006 passt nicht zum Eingang am 18.06.2026."
    );
    assert_eq!(
        stored(conn, split, "code:%", "invoice_date").as_deref(),
        Some("2026-06-17"),
        "read again by code, the split date is mended"
    );
    let passed: bool = conn
        .query_row(
            "SELECT passed FROM field_checks WHERE document_id = ?1 AND check_id = ?2",
            params![split, checks::PLAUSIBLE],
            |row| row.get(0),
        )
        .unwrap();
    assert!(passed);
    assert_eq!(state(conn, owners), "filed");
    assert_eq!(state(conn, fine), "filed");
    let after = decisions(conn);
    assert_eq!(
        recheck_once(conn, testing::t0()).unwrap(),
        0,
        "once, never again"
    );
    assert_eq!(decisions(conn), after);
}
