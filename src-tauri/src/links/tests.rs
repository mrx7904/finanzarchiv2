use serde_json::json;

use super::in_parts::parts_of;
use super::*;
use crate::archive::{self, Opened};
use crate::kinds::Kind;
use crate::readers::means;
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn party(conn: &Connection, name: &str) -> i64 {
    crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap()
}

/// A filed document of the kind with its values as code read them.
fn document(conn: &Connection, number: u8, kind: Kind, party: i64, values: &[(&str, &str)]) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', ?2, 'd.pdf', 1, 'dialog', 'x', 'filed', ?3)",
        params![format!("{number:064x}"), kind.code(), party],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

fn booking(conn: &Connection, day: &str, cents: i64, party: Option<i64>, purpose: &str) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', ?4, ?5)",
        params![account, day, cents, purpose, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn links_of(conn: &Connection, document: i64) -> Vec<(i64, String)> {
    conn.prepare("SELECT booking_id, rule FROM links WHERE document_id = ?1 AND undone_at IS NULL")
        .unwrap()
        .query_map([document], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn the_number_in_the_purpose_links_one_or_several_invoices() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Shop");
    let one = document(
        conn,
        1,
        Kind::Invoice,
        shop,
        &[
            ("gross", "1190"),
            ("invoice_date", "2026-01-05"),
            ("invoice_number", "R-2026-0042"),
        ],
    );
    let a = document(
        conn,
        2,
        Kind::Invoice,
        shop,
        &[
            ("gross", "1000"),
            ("invoice_date", "2026-01-06"),
            ("invoice_number", "R-2026-0050"),
        ],
    );
    let b = document(
        conn,
        3,
        Kind::Invoice,
        shop,
        &[
            ("gross", "500"),
            ("invoice_date", "2026-01-06"),
            ("invoice_number", "R-2026-0051"),
        ],
    );
    let paid = booking(
        conn,
        "2026-01-12",
        -1_190,
        None,
        "Rechnung R2026 0042 Danke",
    );
    let both = booking(
        conn,
        "2026-01-20",
        -1_500,
        None,
        "R-2026-0050 und R-2026-0051",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (3, 0));
    assert_eq!(links_of(conn, one), [(paid, RULE_NUMBER.to_owned())]);
    assert_eq!(links_of(conn, a), [(both, RULE_NUMBER.to_owned())]);
    assert_eq!(
        links_of(conn, b),
        [(both, RULE_NUMBER.to_owned())],
        "one booking pays both, the sum to the cent"
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 0), "never twice");
}

#[test]
fn the_amount_with_the_party_links_and_two_that_fit_are_a_question() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let other = party(conn, "Muster Bäckerei");
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        energy,
        &[
            ("gross", "8500"),
            ("invoice_date", "2026-02-01"),
            ("due_date", "2026-02-15"),
        ],
    );
    booking(conn, "2026-02-10", -8_500, Some(other), "");
    let right = booking(conn, "2026-02-14", -8_500, Some(energy), "Abschlag");
    booking(
        conn,
        "2026-05-14",
        -8_500,
        Some(energy),
        "Abschlag, too late",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(
        links_of(conn, invoice),
        [(right, RULE_PARTY_AMOUNT.to_owned())]
    );

    let twice = document(
        conn,
        2,
        Kind::Invoice,
        energy,
        &[("gross", "4200"), ("invoice_date", "2026-03-01")],
    );
    let first = booking(conn, "2026-03-03", -4_200, Some(energy), "");
    let second = booking(conn, "2026-03-20", -4_200, Some(energy), "");
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert_eq!(asked(conn).unwrap(), [twice]);
    let candidates: Vec<i64> = question(conn, twice)
        .unwrap()
        .unwrap()
        .iter()
        .map(|(id, ..)| *id)
        .collect();
    assert_eq!(candidates, [first, second]);
    // The chosen booking gave way to a twin of a newer statement since it was offered (#151): the twin is linked.
    let twin = booking(conn, "2026-03-20", -4_200, Some(energy), "");
    conn.execute(
        "UPDATE bookings SET replaced_by = ?2 WHERE id = ?1",
        rusqlite::params![second, twin],
    )
    .unwrap();
    answer(conn, twice, Some(second), testing::t0()).unwrap();
    assert_eq!(links_of(conn, twice), [(twin, RULE_OWNER.to_owned())]);
    assert!(asked(conn).unwrap().is_empty());
}

#[test]
fn a_payslip_finds_its_netto_and_an_undone_link_is_not_made_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let employer = party(conn, "Beispiel Maschinenbau GmbH");
    let payslip = document(
        conn,
        1,
        Kind::Payslip,
        employer,
        &[("netto", "259440"), ("period", "2026-03")],
    );
    let salary = booking(conn, "2026-03-31", 259_440, Some(employer), "Lohn März");
    booking(
        conn,
        "2026-03-31",
        -259_440,
        Some(employer),
        "a refund the other way",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(links_of(conn, payslip), [(salary, RULE_PAYSLIP.to_owned())]);
    let link: i64 = conn
        .query_row("SELECT id FROM links", [], |row| row.get(0))
        .unwrap();
    assert!(undo(conn, link, testing::t0()).unwrap());
    assert!(!undo(conn, link, testing::t0()).unwrap());
    assert_eq!(
        find(conn, testing::t0()).unwrap(),
        (0, 0),
        "left to the owner"
    );
    assert!(links_of(conn, payslip).is_empty());
}

#[test]
fn a_word_of_the_sender_links_and_an_amount_alone_is_only_a_question() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // The document and the bank spell the party otherwise, so they are two parties.
    let practice = party(conn, "Zahnarztpraxis Beispiel");
    let by_bank = party(conn, "DR. BEISPIEL ZAHNARZTPRAXIS");
    let named = document(
        conn,
        1,
        Kind::Invoice,
        practice,
        &[
            ("gross", "12000"),
            ("invoice_date", "2026-04-01"),
            ("sender", "Zahnarztpraxis Beispiel"),
        ],
    );
    let paid = booking(
        conn,
        "2026-04-10",
        -12_000,
        Some(by_bank),
        "DR. BEISPIEL ZAHNARZTPRAXIS Rechnung",
    );
    booking(conn, "2026-04-11", -12_000, None, "Kaufhaus Muster");
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(links_of(conn, named), [(paid, RULE_AMOUNT_NAME.to_owned())]);

    let anonymous = document(
        conn,
        2,
        Kind::Invoice,
        practice,
        &[
            ("gross", "3300"),
            ("invoice_date", "2026-04-01"),
            ("sender", "Werkstatt Ohnename"),
        ],
    );
    booking(conn, "2026-04-12", -3_300, None, "Kartenzahlung");
    assert_eq!(
        find(conn, testing::t0()).unwrap(),
        (0, 1),
        "one booking of the amount is no proof"
    );
    assert_eq!(asked(conn).unwrap(), [anonymous]);
    assert!(links_of(conn, anonymous).is_empty());
}

#[test]
fn the_nearest_of_a_subscriptions_bookings_is_linked_and_two_close_ones_are_asked() {
    // Invented, in the shape of #156: this month's and next month's booking both name the sender.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let music = party(conn, "Beispiel Musik AB");
    let receipt = document(
        conn,
        1,
        Kind::Receipt,
        music,
        &[
            ("gross", "899"),
            ("invoice_date", "2026-04-12"),
            ("sender", "Beispiel Musik AB"),
        ],
    );
    let this_month = booking(
        conn,
        "2026-04-14",
        -899,
        None,
        "PayPal Europe Beispiel Musik AB, Ihr Einkauf",
    );
    booking(
        conn,
        "2026-05-15",
        -899,
        None,
        "PayPal Europe Beispiel Musik AB, Ihr Einkauf",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(
        links_of(conn, receipt),
        [(this_month, RULE_NEAREST.to_owned())]
    );

    let rides = party(conn, "Beispiel Fahrten BV");
    let ride = document(
        conn,
        2,
        Kind::Receipt,
        rides,
        &[
            ("gross", "250"),
            ("invoice_date", "2026-02-03"),
            ("sender", "Beispiel Fahrten BV"),
        ],
    );
    booking(conn, "2026-02-05", -250, None, "Beispiel Fahrten BV");
    booking(conn, "2026-02-06", -250, None, "Beispiel Fahrten BV");
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert_eq!(
        asked(conn).unwrap(),
        [ride],
        "a day apart is no sure choice"
    );
}

#[test]
fn a_paypal_receipt_takes_its_one_paypal_booking() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let person = party(conn, "Erika Beispiel");
    let receipt = document(
        conn,
        1,
        Kind::Receipt,
        person,
        &[
            ("gross", "1250"),
            ("invoice_date", "2026-11-03"),
            ("sender", "Erika Beispiel"),
            (crate::readers::paypal::VIA, "PayPal"),
        ],
    );
    let paid = booking(
        conn,
        "2026-11-05",
        -1_250,
        None,
        "PayPal Europe S.a.r.l. 1234/PP.1111.PP/. , Ihr Einkauf bei",
    );
    booking(
        conn,
        "2026-11-10",
        -1_250,
        None,
        "Kartenzahlung Muster Kiosk",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(links_of(conn, receipt), [(paid, RULE_PAYPAL.to_owned())]);
}

#[test]
fn an_invoice_and_its_receipt_with_one_number_take_one_booking() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cloud = party(conn, "Beispiel Cloud PBC");
    let values = [
        ("gross", "1309"),
        ("invoice_date", "2026-07-02"),
        ("invoice_number", "ABCD12-0016"),
        ("sender", "Beispiel Cloud PBC"),
    ];
    let invoice = document(conn, 1, Kind::Invoice, cloud, &values);
    let receipt = document(conn, 2, Kind::Receipt, cloud, &values);
    let paid = booking(
        conn,
        "2026-07-06",
        -1_309,
        None,
        "VISA BEISPIEL CLOUD KAUFUMSATZ",
    );
    booking(
        conn,
        "2026-08-04",
        -1_309,
        None,
        "VISA BEISPIEL CLOUD KAUFUMSATZ",
    );
    let (made, asked_now) = find(conn, testing::t0()).unwrap();
    assert_eq!((made, asked_now), (2, 0));
    let invoice_links = links_of(conn, invoice);
    let receipt_links = links_of(conn, receipt);
    assert_eq!(invoice_links.len(), 1);
    assert_eq!(receipt_links.len(), 1);
    assert_eq!(invoice_links[0].0, paid);
    assert_eq!(receipt_links[0].0, paid, "never next month's booking");
}

#[test]
fn an_open_question_is_decided_again_and_an_answered_one_stays() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let music = party(conn, "Beispiel Musik AB");
    let values = |day: &'static str| {
        [
            ("gross", "899"),
            ("invoice_date", day),
            ("sender", "Beispiel Musik AB"),
        ]
    };
    let open = document(conn, 1, Kind::Receipt, music, &values("2026-04-12"));
    let answered = document(conn, 2, Kind::Receipt, music, &values("2026-06-12"));
    for (document, answered_at) in [(open, None), (answered, Some("x"))] {
        conn.execute(
            "INSERT INTO link_questions (document_id, candidates, asked_at, answered_at) VALUES (?1, '[]', 'x', ?2)",
            params![document, answered_at],
        )
        .unwrap();
    }
    booking(conn, "2026-04-14", -899, None, "Beispiel Musik AB");
    booking(conn, "2026-05-15", -899, None, "Beispiel Musik AB");
    booking(conn, "2026-06-14", -899, None, "Beispiel Musik AB");
    booking(conn, "2026-07-15", -899, None, "Beispiel Musik AB");
    find(conn, testing::t0()).unwrap();
    assert_eq!(links_of(conn, open).len(), 1, "a rule sure now answers it");
    assert!(asked(conn).unwrap().is_empty());
    assert!(
        links_of(conn, answered).is_empty(),
        "the owner's answer stays"
    );
}

#[test]
fn a_common_word_of_a_name_tells_no_party() {
    // Invented, in the shape of #156: "Payment" in a payment service's name and in a shop's.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let service = party(conn, "Beispiel Payment Ireland Limited");
    let receipt = document(
        conn,
        1,
        Kind::Receipt,
        service,
        &[
            ("gross", "1349"),
            ("invoice_date", "2026-10-09"),
            ("sender", "Beispiel Payment Ireland Limited"),
        ],
    );
    booking(
        conn,
        "2026-11-03",
        -1_349,
        None,
        "Muster Payment GmbH Baumarkt",
    );
    find(conn, testing::t0()).unwrap();
    assert!(
        links_of(conn, receipt).is_empty(),
        "no link by a common word"
    );
}

#[test]
fn the_one_booking_near_the_amount_that_names_the_sender_is_linked_and_two_are_asked() {
    // #163 and #170, invented: a payment service took its fee, so no booking has the invoice's amount.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let tools = party(conn, "Beispiel Werkzeug");
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        tools,
        &[
            ("gross", "1000"),
            ("invoice_date", "2026-03-01"),
            ("sender", "Beispiel Werkzeug"),
        ],
    );
    let closer = booking(
        conn,
        "2026-03-02",
        -1_020,
        None,
        "Kartenzahlung Muster Kiosk",
    );
    let named = booking(
        conn,
        "2026-03-03",
        -1_039,
        Some(tools),
        "Beispiel Werkzeug Einkauf",
    );
    booking(
        conn,
        "2026-03-04",
        -1_500,
        None,
        "Beispiel Werkzeug Einkauf",
    );
    booking(
        conn,
        "2026-03-05",
        1_010,
        None,
        "Beispiel Werkzeug Gutschrift",
    );
    // #170: the booking of another payee is no candidate, so the one of the invoice's own party is the only one,
    // no other document points at it, and the archive decides. None too far off or the other way.
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(
        parts_linked(conn, invoice),
        [(named, -1_039, RULE_NEAR.to_owned())],
        "linked whole, as an answer of the owner links it"
    );
    assert!(asked(conn).unwrap().is_empty());
    let free: bool = conn
        .query_row(
            "SELECT NOT EXISTS (SELECT 1 FROM links WHERE booking_id = ?1)",
            [closer],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        free,
        "a booking of another payee near the amount is left alone"
    );

    // A real doubt stays a question: two bookings near the amount, both of the party.
    let doubted = document(
        conn,
        2,
        Kind::Invoice,
        tools,
        &[
            ("gross", "5000"),
            ("invoice_date", "2026-06-01"),
            ("sender", "Beispiel Werkzeug"),
        ],
    );
    let first = booking(
        conn,
        "2026-06-02",
        -5_100,
        Some(tools),
        "Beispiel Werkzeug Laden",
    );
    let second = booking(
        conn,
        "2026-06-03",
        -5_120,
        Some(tools),
        "Beispiel Werkzeug Laden",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert!(links_of(conn, doubted).is_empty(), "never linked by itself");
    assert_eq!(candidates_of(conn, doubted), [first, second]);
    assert_eq!(difference(conn, doubted).unwrap(), Some(100));

    // So does one booking near the amount that only carries a word of the sender, as the wallet of a card does:
    // it is asked about when the word is the sender's, never decided, and a wallet's name is no word at all.
    let search = party(conn, "Google");
    let by_word = |number: u8, day: &str| {
        document(
            conn,
            number,
            Kind::Invoice,
            search,
            &[
                ("gross", "1290"),
                ("invoice_date", day),
                ("sender", "Google"),
            ],
        )
    };
    let wallet = by_word(3, "2026-04-20");
    booking(
        conn,
        "2026-04-28",
        -1_275,
        None,
        "VISA MUSTER KIOSK KAUFUMSATZ Google Pay",
    );
    let worded = by_word(4, "2026-09-05");
    let store = booking(
        conn,
        "2026-09-08",
        -1_275,
        None,
        "GOOGLE BEISPIELDIENST 12345",
    );
    find(conn, testing::t0()).unwrap();
    assert!(links_of(conn, wallet).is_empty());
    assert!(
        candidates_of(conn, wallet).is_empty(),
        "a wallet names no payee"
    );
    assert!(links_of(conn, worded).is_empty(), "a word is no decision");
    assert_eq!(candidates_of(conn, worded), [store]);

    // "Rückgängig" takes the decision back, and the rules do not make it again.
    let link: i64 = conn
        .query_row(
            "SELECT id FROM links WHERE document_id = ?1",
            [invoice],
            |row| row.get(0),
        )
        .unwrap();
    assert!(undo(conn, link, testing::t0()).unwrap());
    find(conn, testing::t0()).unwrap();
    assert!(links_of(conn, invoice).is_empty());
    assert!(candidates_of(conn, invoice).is_empty());

    assert!(near(-10_000, -10_300), "3 %");
    assert!(!near(-10_000, -10_301));
    assert!(near(-500, -551), "a fee of 2,49 % and 0,39 €");
    assert!(!near(-500, -552));
    assert!(!near(-500, -500), "the amount itself is not near, it is it");
    assert!(!near(-500, 510), "money the other way");
}

#[test]
fn the_shipments_of_one_order_each_take_the_booking_of_their_amount() {
    // #163, invented: one order, three invoices, each charged by itself with the order's number.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Beispiel Versand");
    let order = "302-1234567-7654321";
    let invoice = |number: u8, gross: &str, day: &str, order: &str| {
        document(
            conn,
            number,
            Kind::Invoice,
            shop,
            &[
                ("gross", gross),
                ("invoice_date", day),
                ("order_number", order),
            ],
        )
    };
    let small = invoice(1, "1000", "2026-05-02", order);
    let unpaid = invoice(2, "700", "2026-05-03", order);
    let large = invoice(3, "2500", "2026-05-04", order);
    let for_large = booking(
        conn,
        "2026-05-05",
        -2_500,
        None,
        "Versand 302-1234567-7654321",
    );
    let for_small = booking(
        conn,
        "2026-05-06",
        -1_000,
        None,
        "Versand 302-1234567-7654321",
    );
    // Another order: one charge for two of its three invoices.
    let other = "028-7654321-1234567";
    let first = invoice(4, "300", "2026-05-10", other);
    let second = invoice(5, "400", "2026-05-10", other);
    let third = invoice(6, "500", "2026-05-10", other);
    let for_two = booking(
        conn,
        "2026-05-12",
        -900,
        None,
        "Versand 028-7654321-1234567",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (4, 0));
    assert_eq!(links_of(conn, small), [(for_small, RULE_NUMBER.to_owned())]);
    assert_eq!(links_of(conn, large), [(for_large, RULE_NUMBER.to_owned())]);
    assert!(links_of(conn, unpaid).is_empty());
    assert!(links_of(conn, first).is_empty());
    assert_eq!(links_of(conn, second), [(for_two, RULE_NUMBER.to_owned())]);
    assert_eq!(
        links_of(conn, third),
        [(for_two, RULE_NUMBER.to_owned())],
        "a sum of some of the order's invoices"
    );
}

#[test]
fn documents_and_candidates_have_a_fixed_order() {
    // #163: of two documents of one amount the earlier takes the booking, whichever came in first. Since #168
    // only when the booking lies as near to the one as to the other: here 4 days from each.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Shop");
    let later = document(
        conn,
        1,
        Kind::Invoice,
        shop,
        &[("gross", "1500"), ("invoice_date", "2026-06-18")],
    );
    let earlier = document(
        conn,
        2,
        Kind::Invoice,
        shop,
        &[("gross", "1500"), ("invoice_date", "2026-06-10")],
    );
    let paid = booking(conn, "2026-06-14", -1_500, Some(shop), "");
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        links_of(conn, earlier),
        [(paid, RULE_PARTY_AMOUNT.to_owned())],
        "by date, then id"
    );
    assert!(links_of(conn, later).is_empty());

    // The bookings asked about stand by their day, not by when their statement was read.
    let asked_about = document(
        conn,
        3,
        Kind::Invoice,
        shop,
        &[("gross", "4200"), ("invoice_date", "2026-09-01")],
    );
    let second = booking(conn, "2026-09-20", -4_200, Some(shop), "");
    let first = booking(conn, "2026-09-03", -4_200, Some(shop), "");
    find(conn, testing::t0()).unwrap();
    let candidates: Vec<i64> = question(conn, asked_about)
        .unwrap()
        .unwrap()
        .iter()
        .map(|(id, ..)| *id)
        .collect();
    assert_eq!(candidates, [first, second]);
}

/// The live links of a document with their parts: booking, cents, rule.
fn parts_linked(conn: &Connection, document: i64) -> Vec<(i64, i64, String)> {
    conn.prepare("SELECT booking_id, cents, rule FROM links WHERE document_id = ?1 AND undone_at IS NULL ORDER BY booking_id")
        .unwrap()
        .query_map([document], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn candidates_of(conn: &Connection, document: i64) -> Vec<i64> {
    question(conn, document)
        .unwrap()
        .unwrap_or_default()
        .iter()
        .map(|(id, ..)| *id)
        .collect()
}

#[test]
fn a_receipt_paid_from_the_balance_takes_no_bank_booking_and_pays_its_invoice() {
    // #167 Required 1, invented: a subscription paid from PayPal's balance in April and from the bank in May.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let music = party(conn, "Muster Musik AB");
    let receipt = document(
        conn,
        1,
        Kind::Receipt,
        music,
        &[
            ("gross", "899"),
            ("invoice_date", "2026-04-12"),
            ("sender", "Muster Musik AB"),
            (crate::readers::paypal::VIA, "PayPal"),
            (means::PAID_FROM, means::BALANCE),
        ],
    );
    let april = document(
        conn,
        2,
        Kind::Invoice,
        music,
        &[
            ("gross", "899"),
            ("invoice_date", "2026-04-11"),
            ("sender", "Muster Musik AB"),
        ],
    );
    assert_eq!(crate::payments::pair(conn, testing::t0()).unwrap(), 1);
    let may = document(
        conn,
        3,
        Kind::Invoice,
        music,
        &[
            ("gross", "899"),
            ("invoice_date", "2026-05-11"),
            ("sender", "Muster Musik AB"),
        ],
    );
    // The only bank booking is May's, inside the days of April's documents as well.
    let booked = booking(
        conn,
        "2026-05-13",
        -899,
        None,
        "PayPal Europe Muster Musik AB, Ihr Einkauf",
    );
    // What the rules did before the receipt was read as paid from the balance.
    for (taker, rule) in [(receipt, RULE_PAYPAL), (april, crate::payments::RULE_LINK)] {
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -899, ?3, '{}', 'x')",
            params![taker, booked, rule],
        )
        .unwrap();
    }

    find(conn, testing::t0()).unwrap();
    assert!(
        links_of(conn, receipt).is_empty(),
        "the balance paid, no bank booking belongs to the receipt"
    );
    assert!(
        links_of(conn, april).is_empty(),
        "nor to its invoice, the receipt paid it"
    );
    assert_eq!(
        links_of(conn, may),
        [(booked, RULE_AMOUNT_NAME.to_owned())],
        "the booking is free for the invoice it paid"
    );
    assert_eq!(
        crate::payments::pair_of(conn, april).unwrap(),
        Some((receipt, false))
    );
    let today: Date = "2026-12-01".parse().unwrap();
    let payments = crate::invoices::payments(conn, today).unwrap();
    assert_eq!(
        payments[&april],
        crate::invoices::Payment::Paid {
            day: Some("2026-04-12".parse().unwrap())
        },
        "paid by its receipt, on the receipt's day"
    );
    assert_eq!(
        find(conn, testing::t0()).unwrap(),
        (0, 0),
        "and it stays so at the next pass"
    );
}

#[test]
fn an_invoice_paid_in_parts_is_linked_to_its_receipts_and_their_bookings() {
    // #167 Required 2, invented: a ride and its tip, each a receipt and a booking of its own.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let rides = party(conn, "Muster Fahrten BV");
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        rides,
        &[
            ("gross", "2350"),
            ("invoice_date", "2026-06-10"),
            ("sender", "Muster Fahrten BV"),
        ],
    );
    let part = |number: u8, gross: &str, day: &str| {
        document(
            conn,
            number,
            Kind::Receipt,
            rides,
            &[
                ("gross", gross),
                ("invoice_date", day),
                ("sender", "Muster Fahrten BV"),
            ],
        )
    };
    let ride = part(2, "2000", "2026-06-10");
    let tip = part(3, "350", "2026-06-11");
    // A receipt of the same payee a week later is another ride.
    let later = part(4, "350", "2026-06-18");
    let for_ride = booking(conn, "2026-06-12", -2_000, None, "Muster Fahrten BV Fahrt");
    let for_tip = booking(
        conn,
        "2026-06-12",
        -350,
        None,
        "Muster Fahrten BV Trinkgeld",
    );

    let (made, asked_now) = find(conn, testing::t0()).unwrap();
    assert_eq!(
        (made, asked_now),
        (4, 0),
        "each receipt its booking, the invoice both"
    );
    assert_eq!(
        parts_linked(conn, invoice),
        [
            (for_ride, -2_000, RULE_PARTS.to_owned()),
            (for_tip, -350, RULE_PARTS.to_owned())
        ]
    );
    let pairs: Vec<(i64, i64, String)> = conn
        .prepare("SELECT receipt_id, invoice_id, rule FROM receipts_of WHERE undone_at IS NULL ORDER BY receipt_id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        pairs,
        [
            (ride, invoice, RULE_PART_RECEIPT.to_owned()),
            (tip, invoice, RULE_PART_RECEIPT.to_owned())
        ],
        "each part a decision of its own, the later receipt is none"
    );
    assert!(links_of(conn, later).is_empty());
    assert_eq!(links_of(conn, ride).len(), 1);
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 0), "never twice");

    // One part taken back stays away, the other stays.
    let link: i64 = conn
        .query_row(
            "SELECT id FROM links WHERE document_id = ?1 AND booking_id = ?2",
            params![invoice, for_tip],
            |row| row.get(0),
        )
        .unwrap();
    assert!(undo(conn, link, testing::t0()).unwrap());
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        parts_linked(conn, invoice),
        [(for_ride, -2_000, RULE_PARTS.to_owned())]
    );
}

#[test]
fn an_invoice_paid_in_parts_without_receipts_takes_the_bookings_of_its_payee() {
    // #167 Required 2, invented: two or three bookings of one payee within two days make the gross.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let hotel = party(conn, "Muster Pension");
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        hotel,
        &[("gross", "18000"), ("invoice_date", "2026-06-10")],
    );
    let first = booking(conn, "2026-06-11", -10_000, Some(hotel), "Anzahlung");
    let second = booking(conn, "2026-06-12", -5_000, Some(hotel), "Rest");
    let third = booking(conn, "2026-06-13", -3_000, Some(hotel), "Kurtaxe");
    // The amount of a part, but of another party, and one of the payee a week later.
    booking(conn, "2026-06-12", -3_000, None, "Kaufhaus Irgendwo");
    booking(conn, "2026-06-20", -3_000, Some(hotel), "Getränke");
    assert_eq!(find(conn, testing::t0()).unwrap(), (3, 0));
    assert_eq!(
        parts_linked(conn, invoice),
        [
            (first, -10_000, RULE_PARTS.to_owned()),
            (second, -5_000, RULE_PARTS.to_owned()),
            (third, -3_000, RULE_PARTS.to_owned())
        ]
    );

    // Two choices of parts are no sure one: nothing is linked.
    let unsure = document(
        conn,
        2,
        Kind::Invoice,
        hotel,
        &[("gross", "700"), ("invoice_date", "2026-09-01")],
    );
    booking(conn, "2026-09-02", -400, Some(hotel), "");
    booking(conn, "2026-09-02", -300, Some(hotel), "");
    booking(conn, "2026-09-03", -300, Some(hotel), "");
    find(conn, testing::t0()).unwrap();
    assert!(parts_linked(conn, unsure).is_empty());
    assert_eq!(parts_of(&[], -700), None);
}

#[test]
fn an_invoice_that_names_a_credit_card_is_asked_against_the_next_settlement() {
    // #167 Required 3, invented: one booking of the month settles the card and holds several purchases.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Technik");
    let by_card = |number: u8, gross: &str, day: &str| {
        document(
            conn,
            number,
            Kind::Invoice,
            shop,
            &[
                ("gross", gross),
                ("invoice_date", day),
                (means::PAID_WITH, means::CREDIT_CARD),
            ],
        )
    };
    let invoice = by_card(1, "4990", "2026-07-03");
    // The settlement before the invoice, one too small for it, the next that holds it, and one too late.
    booking(
        conn,
        "2026-06-28",
        -30_000,
        None,
        "MASTERCARD Abrechnung 06",
    );
    let too_small = booking(conn, "2026-07-10", -4_000, None, "MASTERCARD Abrechnung");
    let settlement = booking(
        conn,
        "2026-07-28",
        -25_000,
        None,
        "MASTERCARD Abrechnung 07",
    );
    booking(
        conn,
        "2026-08-28",
        -40_000,
        None,
        "MASTERCARD Abrechnung 08",
    );
    // An invoice of the amount that names no card is not asked against a settlement, as long as it is not old and
    // names no day of its order (#168).
    let plain = document(
        conn,
        2,
        Kind::Invoice,
        shop,
        &[("gross", "4990"), ("invoice_date", "2026-07-03")],
    );
    let then: Timestamp = "2026-07-20T08:00:00Z".parse().unwrap();

    assert_eq!(find(conn, then).unwrap(), (0, 1));
    assert!(links_of(conn, invoice).is_empty(), "never linked by itself");
    assert_eq!(candidates_of(conn, invoice), [settlement]);
    assert_eq!(asked_as(conn, invoice).unwrap(), Some(Asked::Settlement));
    assert!(candidates_of(conn, plain).is_empty());

    // The owner's "Ja" takes the invoice's own amount of the settlement, not the whole of it.
    answer(conn, invoice, Some(settlement), testing::t0()).unwrap();
    assert_eq!(
        parts_linked(conn, invoice),
        [(settlement, -4_990, RULE_OWNER.to_owned())]
    );
    // What is left of it, 200,10 €, no longer holds a purchase of 210,00 €, and the next one lies past 45 days.
    let large = by_card(3, "21000", "2026-07-05");
    // A small purchase is asked against the first settlement after it that holds it.
    let small = by_card(4, "1000", "2026-07-06");
    find(conn, then).unwrap();
    assert!(candidates_of(conn, large).is_empty());
    assert_eq!(candidates_of(conn, small), [too_small]);
}

#[test]
fn a_booking_of_the_amount_before_the_date_is_asked_about_and_never_linked() {
    // #167 Required 4, invented: paid by card at the counter, the invoice written a week later.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let workshop = party(conn, "Muster Werkstatt");
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        workshop,
        &[("gross", "3790"), ("invoice_date", "2026-08-20")],
    );
    // Too early by more than 14 days, and the one a person would take.
    booking(conn, "2026-08-01", -3_790, None, "Kartenzahlung Irgendwo");
    let at_the_counter = booking(conn, "2026-08-12", -3_790, None, "Kartenzahlung MW 0815");
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert!(links_of(conn, invoice).is_empty(), "asked, never linked");
    assert_eq!(candidates_of(conn, invoice), [at_the_counter]);
    assert_eq!(asked_as(conn, invoice).unwrap(), Some(Asked::Early(8)));
    assert_eq!(difference(conn, invoice).unwrap(), None);

    // #170: the one booking of the amount that is the party's own is a decision, also before the days of the rules.
    let named = document(
        conn,
        2,
        Kind::Invoice,
        workshop,
        &[("gross", "5100"), ("invoice_date", "2026-10-20")],
    );
    let early = booking(conn, "2026-10-10", -5_100, Some(workshop), "");
    find(conn, testing::t0()).unwrap();
    assert_eq!(links_of(conn, named), [(early, RULE_EARLY.to_owned())]);
    assert!(candidates_of(conn, named).is_empty());
    assert_eq!(
        candidates_of(conn, invoice),
        [at_the_counter],
        "the booking that names nobody is still asked about"
    );

    answer(conn, invoice, Some(at_the_counter), testing::t0()).unwrap();
    assert_eq!(
        links_of(conn, invoice),
        [(at_the_counter, RULE_OWNER.to_owned())]
    );
}

#[test]
fn an_invoice_that_names_a_card_takes_no_paypal_booking_and_one_that_names_paypal_none_by_card() {
    // #167 Required 5, invented: two invoices of one seller and amount, one paid by card, one over PayPal.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let games = party(conn, "Muster Spiele");
    let of = |number: u8, day: &str, with: &str| {
        document(
            conn,
            number,
            Kind::Invoice,
            games,
            &[
                ("gross", "2599"),
                ("invoice_date", day),
                (means::PAID_WITH, with),
            ],
        )
    };
    let by_card = of(1, "2026-09-02", means::CREDIT_CARD);
    let by_paypal = of(2, "2026-09-03", means::PAYPAL);
    let paypal = booking(
        conn,
        "2026-09-05",
        -2_599,
        Some(games),
        "PayPal Europe Muster Spiele, Ihr Einkauf",
    );
    find(conn, testing::t0()).unwrap();
    assert!(
        links_of(conn, by_card).is_empty(),
        "the earlier invoice names a card, the PayPal booking is not its own"
    );
    assert_eq!(
        links_of(conn, by_paypal),
        [(paypal, RULE_PARTY_AMOUNT.to_owned())]
    );

    // The other way round: a booking by card is none for an invoice that names PayPal.
    let second_paypal = of(3, "2026-11-02", means::PAYPAL);
    let second_card = of(4, "2026-11-03", means::CARD);
    let card = booking(
        conn,
        "2026-11-05",
        -2_599,
        Some(games),
        "VISA MUSTER SPIELE KAUFUMSATZ",
    );
    find(conn, testing::t0()).unwrap();
    assert!(links_of(conn, second_paypal).is_empty());
    assert_eq!(
        links_of(conn, second_card),
        [(card, RULE_PARTY_AMOUNT.to_owned())]
    );
    assert!(candidates_of(conn, second_paypal).is_empty());
}

#[test]
fn a_credit_note_is_linked_to_the_booking_that_brought_its_amount() {
    // #167 Required 6, invented: a return, the money back into the account.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Versand");
    let credit = document(
        conn,
        1,
        Kind::Invoice,
        shop,
        &[
            ("gross", "2500"),
            ("invoice_date", "2026-10-05"),
            (means::CREDIT_NOTE, "1"),
        ],
    );
    // A purchase of the same amount at the same shop went out, the refund came in.
    booking(conn, "2026-10-08", -2_500, Some(shop), "Einkauf");
    let refund = booking(conn, "2026-10-09", 2_500, Some(shop), "Erstattung");
    assert_eq!(find(conn, testing::t0()).unwrap(), (1, 0));
    assert_eq!(
        parts_linked(conn, credit),
        [(refund, 2_500, RULE_PARTY_AMOUNT.to_owned())],
        "money in, never the purchase that went out"
    );
}

/// The lines of one page of a document, as the stage `text` stored them.
fn lines(conn: &Connection, document: i64, texts: &[&str]) {
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [document],
    )
    .unwrap();
    for (at, text) in texts.iter().enumerate() {
        conn.execute(
            "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, ?3, 0, 0, 1, 1)",
            params![document, i64::try_from(at).unwrap() + 1, text],
        )
        .unwrap();
    }
}

#[test]
fn the_nearer_of_two_invoices_takes_the_booking_and_a_balance_receipt_pairs_with_its_sellers_invoice()
 {
    // #168 Required 1, invented: a subscription, January paid from PayPal's balance, February from the bank.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let music = party(conn, "Muster Musik AB");
    let of = |number: u8, day: &str| {
        document(
            conn,
            number,
            Kind::Invoice,
            music,
            &[
                ("gross", "1099"),
                ("invoice_date", day),
                ("sender", "Muster Musik AB"),
            ],
        )
    };
    let january = of(1, "2026-01-01");
    let february = of(2, "2026-02-01");
    // The only booking, inside the days of both: 33 days after January's date, 2 after February's.
    let booked = booking(conn, "2026-02-03", -1_099, Some(music), "Muster Musik Abo");
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        links_of(conn, february),
        [(booked, RULE_PARTY_AMOUNT.to_owned())],
        "the invoice whose date is nearer to the booking takes it"
    );
    assert!(
        links_of(conn, january).is_empty(),
        "the other one looks further"
    );

    // January's receipt names the payment company of the seller: the first word of both names is the same.
    let company = party(conn, "Muster Finance Limited");
    let receipt = document(
        conn,
        3,
        Kind::Receipt,
        company,
        &[
            ("gross", "1099"),
            ("invoice_date", "2026-01-02"),
            ("sender", "Muster Finance Limited"),
            (crate::readers::paypal::VIA, "PayPal"),
            (means::PAID_FROM, means::BALANCE),
        ],
    );
    assert_eq!(crate::payments::pair(conn, testing::t0()).unwrap(), 1);
    assert_eq!(
        crate::payments::pair_of(conn, january).unwrap(),
        Some((receipt, false)),
        "within 3 days, never February's invoice"
    );
    let today: Date = "2026-12-01".parse().unwrap();
    assert_eq!(
        crate::invoices::payments(conn, today).unwrap()[&january],
        crate::invoices::Payment::Paid {
            day: Some("2026-01-02".parse().unwrap())
        }
    );

    // Another name altogether, but the number of the invoice stands in the text of the receipt.
    let cinema = party(conn, "Beispiel Kino GmbH");
    let service = party(conn, "Zahlwerk Limited");
    let ticket = document(
        conn,
        4,
        Kind::Invoice,
        cinema,
        &[
            ("gross", "800"),
            ("invoice_date", "2026-03-01"),
            ("sender", "Beispiel Kino GmbH"),
            ("invoice_number", "KINO-2026-0301"),
        ],
    );
    let from_balance = document(
        conn,
        5,
        Kind::Receipt,
        service,
        &[
            ("gross", "800"),
            ("invoice_date", "2026-03-02"),
            ("sender", "Zahlwerk Limited"),
            (crate::readers::paypal::VIA, "PayPal"),
            (means::PAID_FROM, means::BALANCE),
        ],
    );
    lines(
        conn,
        from_balance,
        &[
            "Sie haben 8,00 € an Zahlwerk Limited gezahlt",
            "Rechnungsnummer KINO-2026-0301",
        ],
    );
    // The same from the bank, not from the balance: its booking decides, no pair by a first word or a text.
    let snack = document(
        conn,
        6,
        Kind::Invoice,
        cinema,
        &[
            ("gross", "450"),
            ("invoice_date", "2026-03-01"),
            ("sender", "Beispiel Kino GmbH"),
            ("invoice_number", "KINO-2026-0302"),
        ],
    );
    let from_bank = document(
        conn,
        7,
        Kind::Receipt,
        service,
        &[
            ("gross", "450"),
            ("invoice_date", "2026-03-02"),
            ("sender", "Zahlwerk Limited"),
            (crate::readers::paypal::VIA, "PayPal"),
        ],
    );
    lines(conn, from_bank, &["Rechnungsnummer KINO-2026-0302"]);
    assert_eq!(crate::payments::pair(conn, testing::t0()).unwrap(), 1);
    assert_eq!(
        crate::payments::pair_of(conn, ticket).unwrap(),
        Some((from_balance, false))
    );
    assert_eq!(crate::payments::pair_of(conn, snack).unwrap(), None);
}

#[test]
fn a_receipt_and_an_invoice_of_one_order_pair_when_their_gross_differs_by_a_cent() {
    // #168 Required 2, invented: the shop's invoice rounds otherwise than the payment.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Versand");
    let of = |number: u8, kind: Kind, gross: &str, day: &str, order: &str| {
        document(
            conn,
            number,
            kind,
            shop,
            &[
                ("gross", gross),
                ("invoice_date", day),
                ("sender", "Muster Versand"),
                ("order_number", order),
            ],
        )
    };
    let receipt = of(1, Kind::Receipt, "2499", "2026-05-04", "B-2026-0815");
    let invoice = of(2, Kind::Invoice, "2500", "2026-05-05", "B-2026-0815");
    // Too far apart for one order number to join them: 2,01 € of 27,00 €.
    let far_receipt = of(3, Kind::Receipt, "2499", "2026-05-04", "B-2026-0900");
    let far_invoice = of(4, Kind::Invoice, "2700", "2026-05-05", "B-2026-0900");
    let paid = booking(conn, "2026-05-06", -2_499, None, "Lastschrift B-2026-0815");
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        crate::payments::pair_of(conn, invoice).unwrap(),
        Some((receipt, false))
    );
    assert_eq!(links_of(conn, receipt), [(paid, RULE_NUMBER.to_owned())]);
    let of_invoice = parts_linked(conn, invoice);
    assert_eq!(
        of_invoice
            .iter()
            .map(|(booking, cents, _)| (*booking, *cents))
            .collect::<Vec<_>>(),
        [(paid, -2_499)],
        "the receipt's amount is what was paid"
    );
    assert_eq!(crate::payments::pair_of(conn, far_invoice).unwrap(), None);
    assert_eq!(crate::payments::pair_of(conn, far_receipt).unwrap(), None);
}

#[test]
fn a_receipt_whose_order_number_stands_in_the_text_of_an_invoice_is_asked_about() {
    // #168 Required 3, invented: the receipt names the shop's online company, the invoice its store, and the
    // reader of the invoice did not take the order number.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let online = party(conn, "Muster Online GmbH");
    let store = party(conn, "Beispiel Markt Filiale Nord");
    let receipt = document(
        conn,
        1,
        Kind::Receipt,
        online,
        &[
            ("gross", "5990"),
            ("invoice_date", "2026-03-10"),
            ("sender", "Muster Online GmbH"),
            ("order_number", "WEB-4711-2233"),
        ],
    );
    let invoice = document(
        conn,
        2,
        Kind::Invoice,
        store,
        &[
            ("gross", "5990"),
            ("invoice_date", "2026-03-12"),
            ("sender", "Beispiel Markt Filiale Nord"),
        ],
    );
    lines(
        conn,
        invoice,
        &[
            "Rechnungsdatum Bestellnummer Bestelldatum Zahlungsmittel",
            "12.03.2026 WEB-4711-2233 08.03.2026 Onlinezahlung",
        ],
    );
    // An invoice of the gross whose text names another order, and one with the number but a week later.
    let other = document(
        conn,
        3,
        Kind::Invoice,
        store,
        &[("gross", "5990"), ("invoice_date", "2026-03-11")],
    );
    lines(conn, other, &["Bestellnummer WEB-4711-9999"]);
    let late = document(
        conn,
        4,
        Kind::Invoice,
        store,
        &[("gross", "5990"), ("invoice_date", "2026-03-17")],
    );
    lines(conn, late, &["Bestellnummer WEB-4711-2233"]);
    assert_eq!(
        crate::payments::pair_questions(conn).unwrap(),
        [crate::payments::Asked {
            receipt,
            invoice,
            day: "2026-03-12".into(),
            cents: 5990
        }]
    );
    assert_eq!(
        crate::payments::pair_of(conn, receipt).unwrap(),
        None,
        "asked, never paired by itself"
    );
    assert!(crate::payments::answer_pair(conn, receipt, true, testing::t0()).unwrap());
    assert_eq!(
        crate::payments::pair_of(conn, receipt).unwrap(),
        Some((invoice, true))
    );
    assert!(crate::payments::pair_questions(conn).unwrap().is_empty());
}

#[test]
fn a_paypal_booking_that_names_its_payee_is_taken_only_by_a_document_of_that_name() {
    // #168 Required 4, invented: the tip of a ride, and receipts of 1 € and more of a kiosk days before it.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let kiosk = party(conn, "Beispiel Kiosk");
    let rides = party(conn, "Muster Fahrten BV");
    let receipt_of = |number: u8, party: i64, sender: &str, gross: &str, day: &str| {
        document(
            conn,
            number,
            Kind::Receipt,
            party,
            &[
                ("gross", gross),
                ("invoice_date", day),
                ("sender", sender),
                (crate::readers::paypal::VIA, "PayPal"),
            ],
        )
    };
    let named_booking = |day: &str, cents: i64| {
        booking(
            conn,
            day,
            cents,
            None,
            "PayPal Europe S.a.r.l. 1234/PP.1111.PP/. Muster Fahrten BV, Ihr Einkauf bei Muster Fahrten BV",
        )
    };
    let before = |document: i64, booking: i64, cents: i64, rule: &str| {
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, '{}', 'x')",
            params![document, booking, cents, rule],
        )
        .unwrap();
    };
    // The one PayPal booking of 1 € in the days of the kiosk's receipt names the ride service.
    let other = receipt_of(1, kiosk, "Beispiel Kiosk", "100", "2026-09-01");
    let tip = named_booking("2026-09-19", -100);
    // What the rule did before the purpose was read so, what the owner chose, and a link to the payee itself.
    let released = receipt_of(2, kiosk, "Beispiel Kiosk", "250", "2026-09-02");
    let taken = named_booking("2026-09-20", -250);
    before(released, taken, -250, RULE_PAYPAL);
    let owners = receipt_of(3, kiosk, "Beispiel Kiosk", "375", "2026-09-03");
    let chosen = named_booking("2026-09-21", -375);
    before(owners, chosen, -375, RULE_OWNER);
    let ride = receipt_of(4, rides, "Muster Fahrten BV", "480", "2026-09-04");
    let own = named_booking("2026-09-05", -480);
    before(ride, own, -480, RULE_PAYPAL);

    find(conn, testing::t0()).unwrap();
    assert!(
        links_of(conn, other).is_empty(),
        "a document of another sender gets no such link"
    );
    assert_eq!(candidates_of(conn, other), [tip], "it is asked about");
    assert!(
        links_of(conn, released).is_empty(),
        "the link made against the rule is let go"
    );
    assert_eq!(links_of(conn, owners), [(chosen, RULE_OWNER.to_owned())]);
    assert_eq!(links_of(conn, ride), [(own, RULE_PAYPAL.to_owned())]);
    // A receipt of the payee takes its booking, by the word of its name.
    let second_ride = receipt_of(5, rides, "Muster Fahrten BV", "620", "2026-10-04");
    let second = named_booking("2026-10-05", -620);
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        links_of(conn, second_ride)
            .iter()
            .map(|(booking, _)| *booking)
            .collect::<Vec<_>>(),
        [second]
    );
}

#[test]
fn a_whole_of_a_ride_and_its_tip_takes_both_bookings_and_the_ride_is_named_as_its_part() {
    // #168 Required 5, invented: the service sends one invoice of the ride and one of the ride with its tip.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let rides = party(conn, "Muster Fahrten BV");
    let of = |number: u8, gross: &str, day: &str, invoice_number: &str| {
        document(
            conn,
            number,
            Kind::Invoice,
            rides,
            &[
                ("gross", gross),
                ("invoice_date", day),
                ("sender", "Muster Fahrten BV"),
                ("invoice_number", invoice_number),
            ],
        )
    };
    let purpose = "PayPal Europe Muster Fahrten BV, Ihr Einkauf bei Muster Fahrten BV";
    // The whole comes first in the order of the documents: it must not take the ride's booking as a part of its own.
    let whole = of(1, "2040", "2026-09-18", "F-1002");
    let ride = of(2, "1840", "2026-09-18", "F-1001");
    let ride_booking = booking(conn, "2026-09-18", -1_840, Some(rides), purpose);
    let tip = booking(conn, "2026-09-19", -200, Some(rides), purpose);
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        links_of(conn, ride),
        [(ride_booking, RULE_PARTY_AMOUNT.to_owned())],
        "the smaller invoice stays linked to its booking"
    );
    assert_eq!(
        parts_linked(conn, whole),
        [
            (ride_booking, -1_840, RULE_PARTS.to_owned()),
            (tip, -200, RULE_PARTS.to_owned())
        ]
    );
    assert_eq!(crate::checks::whole_of(conn, ride).unwrap(), Some(whole));
    assert_eq!(crate::checks::whole_of(conn, whole).unwrap(), None);
    let verdict = crate::checks::judge(conn, ride).unwrap();
    let duplicate = verdict
        .outcomes
        .iter()
        .find(|outcome| outcome.check == crate::checks::DUPLICATE)
        .unwrap();
    assert!(duplicate.passed, "a part is no double");
    assert!(
        duplicate.detail.contains("Teil der Rechnung"),
        "{}",
        duplicate.detail
    );
    assert_eq!(
        find(conn, testing::t0()).unwrap().0,
        0,
        "and it stays so at the next pass"
    );

    // Two free bookings of the rest are no sure choice.
    let unsure = of(3, "1800", "2026-10-02", "F-2002");
    let second_ride = of(4, "1500", "2026-10-02", "F-2001");
    let second_booking = booking(conn, "2026-10-02", -1_500, Some(rides), purpose);
    booking(conn, "2026-10-02", -300, Some(rides), purpose);
    booking(conn, "2026-10-03", -300, Some(rides), purpose);
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        links_of(conn, second_ride),
        [(second_booking, RULE_PARTY_AMOUNT.to_owned())]
    );
    assert!(parts_linked(conn, unsure).is_empty());
}

#[test]
fn an_invoice_without_a_means_of_payment_is_asked_against_the_settlements_from_its_order_on() {
    // #168 Required 6, invented: ordered and charged in September, the invoice written in November and its means
    // of payment printed only as "Onlinezahlung".
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Möbel");
    let settled = |day: &str, cents: i64| booking(conn, day, cents, None, "MASTERCARD Abrechnung");
    let before_the_order = settled("2026-08-28", -90_000);
    let first = settled("2026-09-28", -60_000);
    settled("2026-10-28", -30_000);
    let second = settled("2026-11-28", -80_000);
    let ordered = document(
        conn,
        1,
        Kind::Invoice,
        shop,
        &[
            ("gross", "45900"),
            ("invoice_date", "2026-11-20"),
            (crate::readers::invoice::ORDER_DATE, "2026-09-18"),
        ],
    );
    // Older than 30 days and no day of an order: the settlements 45 days around its date, the nearest first.
    let old = document(
        conn,
        2,
        Kind::Invoice,
        shop,
        &[("gross", "12000"), ("invoice_date", "2026-09-10")],
    );
    // Neither old nor with the day of an order, and one that names how it was paid: not asked.
    let young = document(
        conn,
        3,
        Kind::Invoice,
        shop,
        &[("gross", "5000"), ("invoice_date", "2026-11-10")],
    );
    let by_paypal = document(
        conn,
        4,
        Kind::Invoice,
        shop,
        &[
            ("gross", "7000"),
            ("invoice_date", "2026-09-10"),
            (means::PAID_WITH, means::PAYPAL),
        ],
    );

    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 2));
    assert!(links_of(conn, ordered).is_empty(), "never linked by itself");
    assert_eq!(
        candidates_of(conn, ordered),
        [first, second],
        "from the day of the order on, the ones that hold its amount"
    );
    assert_eq!(
        asked_as(conn, ordered).unwrap(),
        Some(Asked::MaybeSettlement)
    );
    assert_eq!(candidates_of(conn, old), [before_the_order, first]);
    assert!(candidates_of(conn, young).is_empty());
    assert!(candidates_of(conn, by_paypal).is_empty());

    // The owner's "Ja" takes the invoice's own amount of the settlement.
    answer(conn, ordered, Some(first), testing::t0()).unwrap();
    assert_eq!(
        parts_linked(conn, ordered),
        [(first, -45_900, RULE_OWNER.to_owned())]
    );
}

#[test]
fn a_booking_two_documents_point_at_is_asked_about_and_an_answer_stays() {
    // #170 Required 2 and 5, invented: the seller's receipt and PayPal's receipt of one stay, and one booking a
    // little below both. Each has one candidate that names it, but they share it: the owner says.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let travel = party(conn, "Beispiel Reisen");
    let sellers = document(
        conn,
        1,
        Kind::Receipt,
        travel,
        &[
            ("gross", "80000"),
            ("invoice_date", "2026-05-11"),
            ("sender", "Beispiel Reisen"),
        ],
    );
    let paypals = document(
        conn,
        2,
        Kind::Receipt,
        travel,
        &[
            ("gross", "80000"),
            ("invoice_date", "2026-05-11"),
            ("sender", "Beispiel Reisen"),
            (crate::readers::paypal::VIA, "PayPal"),
        ],
    );
    let charged = booking(
        conn,
        "2026-05-13",
        -79_100,
        Some(travel),
        "PayPal Europe S.a.r.l. 1234/PP.1111.PP/. Beispiel Reisen, Ihr Einkauf bei Beispiel Reisen",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 2));
    for document in [sellers, paypals] {
        assert!(
            links_of(conn, document).is_empty(),
            "never linked by itself"
        );
        assert_eq!(candidates_of(conn, document), [charged]);
    }

    // The owner's answer is a link of the owner, and no rule gives the booking to the other document.
    answer(conn, sellers, Some(charged), testing::t0()).unwrap();
    find(conn, testing::t0()).unwrap();
    assert_eq!(links_of(conn, sellers), [(charged, RULE_OWNER.to_owned())]);
    assert!(links_of(conn, paypals).is_empty());
    assert!(
        candidates_of(conn, paypals).is_empty(),
        "the booking is taken, nothing is left to ask about"
    );
}

#[test]
fn a_booking_of_another_payee_near_the_amount_is_no_question() {
    // #170 Required 1, invented, in the shape of most questions measured: a receipt, and a booking of another
    // shop that happens to lie a few cents from its amount.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let games = party(conn, "Beispiel Spiele");
    let market = party(conn, "Muster Markt");
    let grocer = party(conn, "Beispiel Supermarkt");
    let by_paypal = |number: u8, gross: &str, day: &str| {
        document(
            conn,
            number,
            Kind::Receipt,
            games,
            &[
                ("gross", gross),
                ("invoice_date", day),
                ("sender", "Beispiel Spiele"),
                (crate::readers::paypal::VIA, "PayPal"),
            ],
        )
    };
    let receipt = by_paypal(1, "1890", "2026-03-12");
    // By card, a debit of another shop, and a PayPal booking that names another payee.
    let card = booking(
        conn,
        "2026-04-02",
        -1_870,
        None,
        "VISA MUSTER IMBISS KAUFUMSATZ",
    );
    booking(
        conn,
        "2026-03-15",
        -1_860,
        None,
        "Muster Versand 111-2223334 Einkauf",
    );
    booking(
        conn,
        "2026-03-16",
        -1_850,
        Some(market),
        "PayPal Europe S.a.r.l. 1234/PP.1111.PP/. Muster Markt, Ihr Einkauf bei Muster Markt",
    );
    // What an older pass asked, before the booking was known as one by card.
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, 'x')",
        params![receipt, json!([card]).to_string()],
    )
    .unwrap();
    let till = document(
        conn,
        2,
        Kind::Receipt,
        grocer,
        &[
            ("gross", "3120"),
            ("invoice_date", "2026-02-14"),
            ("sender", "Beispiel Supermarkt"),
        ],
    );
    booking(
        conn,
        "2026-02-20",
        -3_090,
        None,
        "Muster Garten Center Lastschrift",
    );
    // A real doubt stays: a booking of PayPal near the amount that names no payee at all.
    let doubted = by_paypal(3, "3000", "2026-10-01");
    let unnamed = booking(
        conn,
        "2026-10-03",
        -2_950,
        None,
        "PayPal Europe S.a.r.l. 5555 Lastschrift",
    );

    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert!(
        candidates_of(conn, receipt).is_empty(),
        "the old question went"
    );
    assert!(candidates_of(conn, till).is_empty());
    assert_eq!(candidates_of(conn, doubted), [unnamed]);
    assert_eq!(asked(conn).unwrap(), [doubted]);
    for document in [receipt, till, doubted] {
        assert!(links_of(conn, document).is_empty());
    }
}

#[test]
fn an_invoice_and_its_receipt_are_asked_once() {
    // #170, invented: a pair is one payment, so it is one question. The answer links both.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cloud = party(conn, "Beispiel Cloud PBC");
    let values = [
        ("gross", "1309"),
        ("invoice_date", "2026-07-02"),
        ("invoice_number", "ABCD12-0016"),
        ("sender", "Beispiel Cloud PBC"),
    ];
    let invoice = document(conn, 1, Kind::Invoice, cloud, &values);
    let receipt = document(conn, 2, Kind::Receipt, cloud, &values);
    // Two bookings of the amount in the days that name nobody: nothing tells them apart.
    let first = booking(conn, "2026-07-06", -1_309, None, "Kartenzahlung 0815");
    let second = booking(conn, "2026-07-09", -1_309, None, "Kartenzahlung 0816");
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert_eq!(asked(conn).unwrap(), [invoice], "one question for the pair");
    assert_eq!(candidates_of(conn, invoice), [first, second]);

    answer(conn, invoice, Some(first), testing::t0()).unwrap();
    find(conn, testing::t0()).unwrap();
    assert_eq!(links_of(conn, invoice), [(first, RULE_OWNER.to_owned())]);
    assert_eq!(links_of(conn, receipt), [(first, RULE_PAIR.to_owned())]);
    assert!(asked(conn).unwrap().is_empty());
}

#[test]
fn an_authorisation_takes_a_sure_booking_or_the_charge_of_its_order_and_is_never_asked() {
    // #170 Required 3, invented: a filling station authorises 15 € at the pump and charges what was filled.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let station = party(conn, "Beispiel Tankstelle");
    let receipt_of = |number: u8, gross: &str, day: &str, order: &str, authorised: bool| {
        let mut values = vec![
            ("gross", gross),
            ("invoice_date", day),
            ("sender", "Beispiel Tankstelle"),
            ("order_number", order),
            (crate::readers::paypal::VIA, "PayPal"),
        ];
        if authorised {
            values.push((crate::readers::paypal::AUTHORISED, "1"));
        }
        document(conn, number, Kind::Receipt, station, &values)
    };
    let charge = |day: &str, cents: i64, reference: &str| {
        booking(
            conn,
            day,
            cents,
            None,
            &format!(
                "PayPal Europe S.a.r.l. {reference}/. Beispiel Tankstelle, Ihr Einkauf bei Beispiel Tankstelle"
            ),
        )
    };
    // Two authorisations and two charges near their amount that name the payee: a receipt would be asked which
    // of them paid it, an authorisation is not.
    let first = receipt_of(1, "1500", "2026-10-04", "aaaa1111bbbb", true);
    let second = receipt_of(2, "1500", "2026-10-07", "cccc2222dddd", true);
    charge("2026-10-09", -1_485, "1001");
    charge("2026-10-10", -1_470, "1002");
    // What was authorised is what was charged: the rules of every receipt link it.
    let exact = receipt_of(3, "3260", "2026-11-12", "eeee3333ffff", true);
    let paid = charge("2026-11-14", -3_260, "1003");
    // The charge names the order and takes less than was authorised.
    let by_order = receipt_of(4, "1500", "2027-01-10", "ordk7m2p9x4", true);
    let less = charge("2027-01-13", -812, "ORDK7M2P9X4");
    // The final receipt of the order has its booking, the authorisation takes the same one.
    let with_receipt = receipt_of(5, "1500", "2027-02-20", "finq3w8e5r1", true);
    let final_receipt = receipt_of(6, "745", "2027-02-22", "finq3w8e5r1", false);
    let charged = charge("2027-02-23", -745, "1004");

    find(conn, testing::t0()).unwrap();
    assert!(
        asked(conn).unwrap().is_empty(),
        "an authorisation asks nothing"
    );
    assert!(links_of(conn, first).is_empty());
    assert!(links_of(conn, second).is_empty());
    assert_eq!(links_of(conn, exact).len(), 1);
    assert_eq!(links_of(conn, exact)[0].0, paid);
    assert_eq!(
        parts_linked(conn, by_order),
        [(less, -812, RULE_AUTHORISED.to_owned())]
    );
    assert_eq!(links_of(conn, final_receipt).len(), 1);
    assert_eq!(links_of(conn, final_receipt)[0].0, charged);
    assert_eq!(
        parts_linked(conn, with_receipt),
        [(charged, -745, RULE_AUTHORISED.to_owned())]
    );

    // "Rückgängig" takes it back, and the rules do not make it again.
    let link: i64 = conn
        .query_row(
            "SELECT id FROM links WHERE document_id = ?1",
            [by_order],
            |row| row.get(0),
        )
        .unwrap();
    assert!(undo(conn, link, testing::t0()).unwrap());
    find(conn, testing::t0()).unwrap();
    assert!(links_of(conn, by_order).is_empty());
}
