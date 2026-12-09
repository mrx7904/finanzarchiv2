use jiff::civil::date;
use rusqlite::{Connection, params};

use super::*;
use crate::archive::{self, Opened};
use crate::taxes::{assign, assignment_of, unassign, year};
use crate::testing;

const UNIVERSITY: &str = "Beispiel Hochschule";
const UNIVERSITY_IBAN: &str = "DE89370400440532013000";

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// A filed invoice of the sender, which `parties::assign` gives its party.
fn fee(conn: &Connection, number: u32, gross: i64, day: &str, sender: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'invoice', 'r.pdf', 1, 'dialog', 'x', 'filed')",
        [format!("{number:064x}")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in [
        ("gross", gross.to_string()),
        ("invoice_date", day.to_owned()),
        ("sender", sender.to_owned()),
        ("iban", UNIVERSITY_IBAN.to_owned()),
    ] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'owner', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    crate::parties::assign(conn, testing::t0()).unwrap();
    id
}

fn party_of(conn: &Connection, document: i64) -> i64 {
    conn.query_row(
        "SELECT party_id FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )
    .unwrap()
}

fn booking(conn: &Connection, party: i64, day: &str, cents: i64) -> i64 {
    let account =
        crate::statements::account_of(conn, "GB82WEST12345698765432", None, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', '', ?4)",
        params![account, day, cents, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn link(conn: &Connection, document: i64, booking: i64, cents: i64) {
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, 'test', '{}', 'x')",
        params![document, booking, cents],
    )
    .unwrap();
}

fn study(party: i64, from: Option<jiff::civil::Date>, until: Option<jiff::civil::Date>) -> Rule {
    Rule {
        party,
        category: "fortbildung".to_owned(),
        share_percent: 100,
        refunded: Share::NONE,
        period: Period { from, until },
        with_bookings: false,
    }
}

fn by_rule(conn: &Connection, rule: i64) -> Vec<i64> {
    conn.prepare("SELECT coalesce(document_id, -booking_id) FROM tax_assignments WHERE rule_id = ?1 ORDER BY 1")
        .unwrap()
        .query_map([rule], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn only_the_fees_dated_inside_the_period_are_assigned() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let bachelor: Vec<i64> = ["2021-04-01", "2021-10-01", "2022-04-01", "2022-10-01"]
        .iter()
        .zip(1..)
        .map(|(day, number)| fee(conn, number, 150_000, day, UNIVERSITY))
        .collect();
    let master: Vec<i64> = ["2023-10-01", "2024-04-01", "2024-10-01", "2025-04-01"]
        .iter()
        .zip(5..)
        .map(|(day, number)| fee(conn, number, 300_000, day, UNIVERSITY))
        .collect();
    let party = party_of(conn, master[0]);
    let (rule, tally) = add(
        conn,
        &study(party, Some(date(2023, 9, 1)), None),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(by_rule(conn, rule), master);
    assert_eq!(tally.found, 4);
    assert_eq!(tally.taken, 4);
    assert_eq!(tally.gross, 1_200_000);
    for document in bachelor {
        assert_eq!(assignment_of(conn, On::Document(document)).unwrap(), None);
    }
}

#[test]
fn a_fee_filed_later_inside_the_period_is_assigned_by_itself_and_one_after_bis_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = fee(conn, 1, 300_000, "2023-10-01", UNIVERSITY);
    let party = party_of(conn, first);
    let (rule, _) = add(
        conn,
        &study(party, Some(date(2023, 9, 1)), Some(date(2025, 9, 30))),
        testing::t0(),
    )
    .unwrap();
    let inside = fee(conn, 2, 300_000, "2024-04-01", UNIVERSITY);
    on_filed(conn, inside, testing::t0()).unwrap();
    let after = fee(conn, 3, 300_000, "2025-10-01", UNIVERSITY);
    on_filed(conn, after, testing::t0()).unwrap();
    assert_eq!(by_rule(conn, rule), vec![first, inside]);
}

#[test]
fn a_document_without_a_date_waits_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let undated = fee(conn, 1, 300_000, "", UNIVERSITY);
    let (rule, tally) = add(
        conn,
        &study(party_of(conn, undated), None, None),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(tally.found, 0);
    conn.execute(
        "UPDATE field_values SET value = '2024-04-01' WHERE document_id = ?1 AND field = 'invoice_date'",
        [undated],
    )
    .unwrap();
    on_filed(conn, undated, testing::t0()).unwrap();
    assert_eq!(by_rule(conn, rule), vec![undated]);
}

#[test]
fn a_refund_of_two_thirds_counts_the_own_third_of_each_fee_to_the_cent() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let fees = [
        (100, "2024-01-10"),
        (12_345, "2024-04-10"),
        (301_000, "2024-10-10"),
    ]
    .map(|(gross, day)| fee(conn, gross as u32, gross, day, UNIVERSITY));
    let mut rule = study(party_of(conn, fees[0]), None, None);
    rule.refunded = Share::parse_de("zwei Drittel").unwrap();
    let (_, tally) = add(conn, &rule, testing::t0()).unwrap();
    let counted: Vec<i64> = year(conn, 2024).unwrap().sections[0]
        .entries
        .iter()
        .map(|entry| entry.counted)
        .collect();
    // 1,00 € less 0,67 €, 123,45 € less 82,30 €, 3.010,00 € less 2.006,67 €.
    assert_eq!(counted, vec![33, 4_115, 100_333]);
    assert_eq!(tally.counted, 104_481);
}

#[test]
fn an_assignment_of_the_owner_is_kept_and_counted_as_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let own = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let through_payment = fee(conn, 2, 300_000, "2024-10-01", UNIVERSITY);
    let party = party_of(conn, own);
    let owners = crate::taxes::Assignment {
        category: "arbeitsmittel".to_owned(),
        share_percent: 50,
        refunded_cents: 0,
        labour_cents: None,
    };
    assign(conn, On::Document(own), &owners, testing::t0()).unwrap();
    let payment = booking(conn, party, "2024-10-03", -300_000);
    link(conn, through_payment, payment, 300_000);
    assign(conn, On::Booking(payment), &owners, testing::t0()).unwrap();
    let (rule, tally) = add(conn, &study(party, None, None), testing::t0()).unwrap();
    assert_eq!(by_rule(conn, rule), Vec::<i64>::new());
    assert_eq!((tally.found, tally.taken, tally.left_out), (2, 0, 2));
    assert_eq!(
        assignment_of(conn, On::Document(own)).unwrap(),
        Some(owners)
    );
}

#[test]
fn a_fee_under_a_second_spelling_of_the_sender_is_taken() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    // Another spelling joins the party by the IBAN beside it.
    let second = fee(conn, 2, 300_000, "2024-10-01", "HOCHSCHULE BEISPIELSTADT");
    assert_eq!(party_of(conn, first), party_of(conn, second));
    let (rule, _) = add(
        conn,
        &study(party_of(conn, first), None, None),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(by_rule(conn, rule), vec![first, second]);
}

#[test]
fn two_parties_joined_later_keep_the_rule() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let first = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let (rule, _) = add(
        conn,
        &study(party_of(conn, first), None, None),
        testing::t0(),
    )
    .unwrap();
    let party = party_of(conn, first);
    conn.execute(
        "INSERT INTO parties (name, created_at) VALUES ('Beispiel Studienwerk', 'x')",
        [],
    )
    .unwrap();
    let other = conn.last_insert_rowid();
    let elsewhere = fee(conn, 2, 300_000, "2024-10-01", UNIVERSITY);
    conn.execute(
        "UPDATE documents SET party_id = ?2 WHERE id = ?1",
        params![elsewhere, other],
    )
    .unwrap();
    crate::parties::merge(conn, party, other, testing::t0()).unwrap();
    apply_all(conn, testing::t0()).unwrap();
    assert_eq!(by_rule(conn, rule), vec![first, elsewhere]);
}

#[test]
fn a_booking_without_a_document_is_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let party = party_of(conn, document);
    let paid = booking(conn, party, "2024-04-03", -300_000);
    link(conn, document, paid, 300_000);
    let alone = booking(conn, party, "2024-10-03", -300_000);
    let mut rule = study(party, None, None);
    rule.with_bookings = true;
    let (id, tally) = add(conn, &rule, testing::t0()).unwrap();
    apply_all(conn, testing::t0()).unwrap();
    assert_eq!(by_rule(conn, id), vec![-alone, document]);
    assert_eq!(tally.found, 2);
    assert_eq!(year(conn, 2024).unwrap().sections[0].entries.len(), 2);
}

#[test]
fn a_rule_removed_keeps_the_entry_the_owner_changed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let kept = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let gone = fee(conn, 2, 300_000, "2024-10-01", UNIVERSITY);
    let (rule, _) = add(
        conn,
        &study(party_of(conn, kept), None, None),
        testing::t0(),
    )
    .unwrap();
    let mut changed = assignment_of(conn, On::Document(kept)).unwrap().unwrap();
    changed.share_percent = 80;
    assign(conn, On::Document(kept), &changed, testing::t0()).unwrap();
    assert_eq!(remove(conn, rule).unwrap(), 1);
    assert_eq!(
        assignment_of(conn, On::Document(kept)).unwrap(),
        Some(changed)
    );
    assert_eq!(assignment_of(conn, On::Document(gone)).unwrap(), None);
    assert!(rules(conn).unwrap().is_empty());
}

#[test]
fn an_entry_taken_back_stays_back_and_the_rule_stays() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let back = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let stays = fee(conn, 2, 300_000, "2024-10-01", UNIVERSITY);
    let (rule, _) = add(
        conn,
        &study(party_of(conn, back), None, None),
        testing::t0(),
    )
    .unwrap();
    unassign(conn, On::Document(back), testing::t0()).unwrap();
    apply_all(conn, testing::t0()).unwrap();
    assert_eq!(by_rule(conn, rule), vec![stays]);
    assert_eq!(rules(conn).unwrap().len(), 1);
}

#[test]
fn changing_the_period_sets_the_entries_anew() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let early = fee(conn, 1, 300_000, "2022-04-01", UNIVERSITY);
    let late = fee(conn, 2, 300_000, "2024-04-01", UNIVERSITY);
    let party = party_of(conn, early);
    let (rule, _) = add(conn, &study(party, None, None), testing::t0()).unwrap();
    let mut narrower = study(party, Some(date(2023, 1, 1)), None);
    narrower.category = "erstausbildung".to_owned();
    let tally = change(conn, rule, &narrower, testing::t0()).unwrap();
    assert_eq!(by_rule(conn, rule), vec![late]);
    assert_eq!(tally.taken, 1);
    assert_eq!(
        assignment_of(conn, On::Document(late))
            .unwrap()
            .unwrap()
            .category,
        "erstausbildung"
    );
}

#[test]
fn a_preview_tells_what_the_rule_takes_and_keeps_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let mut rule = study(party_of(conn, document), None, None);
    rule.refunded = Share { parts: 2, whole: 3 };
    let tally = preview(conn, &rule, None, testing::t0()).unwrap();
    assert_eq!(
        tally,
        Tally {
            found: 1,
            gross: 300_000,
            taken: 1,
            counted: 100_000,
            left_out: 0
        }
    );
    assert!(rules(conn).unwrap().is_empty());
    assert_eq!(assignment_of(conn, On::Document(document)).unwrap(), None);
}

#[test]
fn a_bis_before_its_von_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = fee(conn, 1, 300_000, "2024-04-01", UNIVERSITY);
    let rule = study(
        party_of(conn, document),
        Some(date(2024, 1, 1)),
        Some(date(2023, 1, 1)),
    );
    assert!(matches!(
        add(conn, &rule, testing::t0()),
        Err(RuleError::Period)
    ));
}
