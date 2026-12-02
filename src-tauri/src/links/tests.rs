use super::*;
use crate::archive::{self, Opened};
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
fn a_booking_near_the_amount_is_asked_about_and_never_linked() {
    // #163, invented: a payment service took its fee, so no booking has the invoice's amount.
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
        None,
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
    assert_eq!(find(conn, testing::t0()).unwrap(), (0, 1));
    assert!(links_of(conn, invoice).is_empty(), "never linked by itself");
    let candidates: Vec<i64> = question(conn, invoice)
        .unwrap()
        .unwrap()
        .iter()
        .map(|(id, ..)| *id)
        .collect();
    assert_eq!(
        candidates,
        [named, closer],
        "the booking that names the sender first, none too far off or the other way"
    );
    assert_eq!(difference(conn, invoice).unwrap(), Some(39));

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
    // #163: of two documents of one amount the earlier takes the booking, whichever came in first.
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Shop");
    let later = document(
        conn,
        1,
        Kind::Invoice,
        shop,
        &[("gross", "1500"), ("invoice_date", "2026-06-20")],
    );
    let earlier = document(
        conn,
        2,
        Kind::Invoice,
        shop,
        &[("gross", "1500"), ("invoice_date", "2026-06-01")],
    );
    let paid = booking(conn, "2026-06-22", -1_500, Some(shop), "");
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
