use rusqlite::params;

use super::*;
use crate::archive::{self, Opened};
use crate::invoices::{Payment, payments};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

fn party(conn: &Connection, name: &str) -> i64 {
    crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap()
}

/// The one account, with a statement that begins on 2026-01-01, so an invoice of 2026 is expected to be paid.
fn account(conn: &Connection) -> i64 {
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    let known: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM statements)", [], |row| {
            row.get(0)
        })
        .unwrap();
    if !known {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
             VALUES (?1, 'pdf', 'statement', 'auszug.pdf', 1, 'dialog', '2026-02-01T08:00:00Z', 'filed')",
            [format!("{:064x}", 250)],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
             VALUES (?1, ?2, 'test', '2026-01-01', '2026-01-31', 0, 0, 0, 'x')",
            params![conn.last_insert_rowid(), account],
        )
        .unwrap();
    }
    account
}

/// A filed invoice of an invented seller with its gross and its date, due 14 days later.
fn invoice(
    conn: &Connection,
    number: u8,
    seller: i64,
    sender: &str,
    date: &str,
    gross: i64,
) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, name, size_bytes, source, imported_at, state, party_id)
         VALUES (?1, 'pdf', 'invoice', ?2, ?3, 1, 'dialog', ?4, 'filed', ?5)",
        params![
            format!("{number:064x}"),
            format!("r{number}.pdf"),
            format!("Rechnung {sender} {number}"),
            format!("{date}T08:00:00Z"),
            seller
        ],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    let due = plus(date.parse().unwrap(), 14).to_string();
    let gross = gross.to_string();
    for (field, value) in [
        ("sender", sender),
        ("invoice_date", date),
        ("due_date", due.as_str()),
        ("gross", gross.as_str()),
    ] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

/// A transfer of the owner to a party.
fn transfer(conn: &Connection, day: &str, cents: i64, to: i64, name: &str, purpose: &str) -> i64 {
    let account = account(conn);
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Überweisung', ?4, ?5, ?6)",
        params![account, day, -cents, name, purpose, to],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// The live links of a document: booking, cents, rule.
fn links_of(conn: &Connection, document: i64) -> Vec<(i64, i64, String)> {
    conn.prepare("SELECT booking_id, cents, rule FROM links WHERE document_id = ?1 AND undone_at IS NULL ORDER BY id")
        .unwrap()
        .query_map([document], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn offered(conn: &Connection, document: i64, person: i64) -> Vec<Transfer> {
    offer(conn, document)
        .unwrap()
        .unwrap()
        .persons
        .into_iter()
        .find(|one| one.party == person)
        .map(|one| one.transfers)
        .unwrap_or_default()
}

#[test]
fn one_transfer_of_the_whole_gross_pays_the_invoice_by_the_person_and_undo_opens_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let seller = party(conn, "Beispiel Reisen GmbH");
    let erika = party(conn, "Erika Beispiel");
    let bill = invoice(
        conn,
        1,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-02",
        48_000,
    );
    let back = transfer(
        conn,
        "2026-03-20",
        48_000,
        erika,
        "Erika Beispiel",
        "Danke fuer die Auslage",
    );
    let today = date("2026-06-01");
    assert_eq!(
        payments(conn, today).unwrap()[&bill],
        Payment::Overdue {
            due: date("2026-03-16")
        }
    );
    assert_eq!(crate::invoices::overdue(conn, today).unwrap(), 1);

    let found = offer(conn, bill).unwrap().unwrap();
    assert_eq!(found.gross, 48_000);
    assert_eq!(
        found
            .persons
            .iter()
            .map(|person| person.name.as_str())
            .collect::<Vec<_>>(),
        ["Erika Beispiel"],
        "the seller is a firm and no payer"
    );
    assert_eq!(found.suggested, Some(erika));
    assert!(found.persons[0].transfers[0].ticked, "it is the gross");

    assert_eq!(
        mark(conn, bill, erika, &[back], testing::t0()).unwrap(),
        48_000
    );
    assert_eq!(
        payments(conn, today).unwrap()[&bill],
        Payment::PaidBy {
            party: erika,
            name: "Erika Beispiel".into(),
            day: Some(date("2026-03-20")),
            share: 48_000
        }
    );
    assert_eq!(
        crate::invoices::overdue(conn, today).unwrap(),
        0,
        "no step on Start"
    );
    assert_eq!(
        links_of(conn, bill),
        [(back, -48_000, RULE_LINK.to_owned())]
    );
    // A second decision on a paid invoice is refused, and the firm is no person.
    assert!(matches!(
        mark(conn, bill, erika, &[], testing::t0()),
        Err(MarkError::Refused(Refused::Invoice))
    ));

    assert!(undo(conn, bill, testing::t0()).unwrap());
    assert_eq!(
        payments(conn, today).unwrap()[&bill],
        Payment::Overdue {
            due: date("2026-03-16")
        }
    );
    assert!(links_of(conn, bill).is_empty());
    assert_eq!(
        offered(conn, bill, erika)[0].free,
        48_000,
        "the transfer is free again"
    );
    assert!(!undo(conn, bill, testing::t0()).unwrap());
    assert!(matches!(
        mark(conn, bill, seller, &[], testing::t0()),
        Err(MarkError::Refused(Refused::Person))
    ));
}

#[test]
fn three_transfers_that_make_about_half_are_the_owners_share() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let seller = party(conn, "Beispiel Reisen GmbH");
    let erika = party(conn, "Erika Beispiel");
    let bill = invoice(
        conn,
        1,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-02",
        120_000,
    );
    let first = transfer(
        conn,
        "2026-03-10",
        20_000,
        erika,
        "Erika Beispiel",
        "Urlaub Teil 1",
    );
    let second = transfer(
        conn,
        "2026-04-15",
        20_000,
        erika,
        "Erika Beispiel",
        "Urlaub Teil 2",
    );
    let third = transfer(
        conn,
        "2026-06-28",
        19_950,
        erika,
        "Erika Beispiel",
        "Urlaub Rest",
    );
    // Outside the window: more than 120 days after the due day, and more than 30 days before the invoice.
    transfer(
        conn,
        "2026-09-01",
        5_000,
        erika,
        "Erika Beispiel",
        "Geburtstag",
    );
    transfer(conn, "2026-01-15", 5_000, erika, "Erika Beispiel", "Kino");

    let listed = offered(conn, bill, erika);
    assert_eq!(
        listed
            .iter()
            .map(|one| (one.booking, one.ticked))
            .collect::<Vec<_>>(),
        [(first, true), (second, true), (third, true)],
        "the three of the window, ticked: together they are half the gross within 1 €"
    );

    assert_eq!(
        mark(conn, bill, erika, &[third, first, second], testing::t0()).unwrap(),
        59_950
    );
    assert_eq!(
        payments(conn, date("2026-08-01")).unwrap()[&bill],
        Payment::PaidBy {
            party: erika,
            name: "Erika Beispiel".into(),
            day: Some(date("2026-06-28")),
            share: 59_950
        },
        "the day of the last transfer"
    );
    assert_eq!(
        links_of(conn, bill)
            .iter()
            .map(|(_, cents, _)| *cents)
            .sum::<i64>(),
        -59_950
    );

    // One transfer taken back lowers the share, the invoice keeps its payer and no question is left behind.
    let link: i64 = conn
        .query_row(
            "SELECT id FROM links WHERE document_id = ?1 AND booking_id = ?2",
            params![bill, third],
            |row| row.get(0),
        )
        .unwrap();
    assert!(crate::links::undo(conn, link, testing::t0()).unwrap());
    assert_eq!(
        payments(conn, date("2026-08-01")).unwrap()[&bill]
            .payer()
            .unwrap(),
        ("Erika Beispiel", 40_000)
    );
    let questions: i64 = conn
        .query_row("SELECT count(*) FROM link_questions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(questions, 0);
}

#[test]
fn without_a_transfer_the_owner_paid_nothing_back_and_the_day_is_the_day_of_the_decision() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let seller = party(conn, "Beispiel Reisen GmbH");
    let erika = party(conn, "Erika Beispiel");
    let bill = invoice(
        conn,
        1,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-02",
        30_000,
    );
    // The person is known by a transfer of another time, far outside the window.
    let old = transfer(conn, "2026-11-20", 1_000, erika, "Erika Beispiel", "Kaffee");
    assert!(offered(conn, bill, erika).is_empty());
    assert!(matches!(
        mark(conn, bill, erika, &[old], testing::t0()),
        Err(MarkError::Refused(Refused::Transfer))
    ));

    let decided: Timestamp = "2026-11-25T12:00:00Z".parse().unwrap();
    assert_eq!(mark(conn, bill, erika, &[], decided).unwrap(), 0);
    let found = payments(conn, date("2026-11-27")).unwrap();
    let Payment::PaidBy {
        name, day, share, ..
    } = &found[&bill]
    else {
        panic!("{:?}", found[&bill])
    };
    assert_eq!(name, "Erika Beispiel");
    assert_eq!(*share, 0);
    // Noon of UTC is the same civil day in every zone a test machine of the owner stands in.
    assert_eq!(*day, Some(date("2026-11-25")));
    assert!(links_of(conn, bill).is_empty());
    // The rules leave an invoice with a payer alone.
    transfer(
        conn,
        "2026-03-05",
        30_000,
        seller,
        "Beispiel Reisen GmbH",
        "Rechnung",
    );
    crate::links::find(conn, testing::t0()).unwrap();
    assert!(links_of(conn, bill).is_empty());

    assert!(undo(conn, bill, decided).unwrap());
    assert!(matches!(
        payments(conn, date("2026-11-27")).unwrap()[&bill],
        Payment::Overdue { .. }
    ));
}

#[test]
fn a_transfer_split_over_two_invoices_gives_each_its_part_and_never_more_than_it_has() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let seller = party(conn, "Beispiel Reisen GmbH");
    let hotel = party(conn, "Musterhotel AG");
    let erika = party(conn, "Erika Beispiel");
    let flight = invoice(
        conn,
        1,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-02",
        30_000,
    );
    let rooms = invoice(conn, 2, hotel, "Musterhotel AG", "2026-03-04", 50_000);
    let back = transfer(conn, "2026-03-25", 45_000, erika, "Erika Beispiel", "Reise");

    // The first invoice takes its whole gross of the transfer, the second what is left of it.
    assert_eq!(
        mark(conn, flight, erika, &[back], testing::t0()).unwrap(),
        30_000
    );
    assert_eq!(offered(conn, rooms, erika)[0].free, 15_000);
    assert_eq!(
        mark(conn, rooms, erika, &[back], testing::t0()).unwrap(),
        15_000
    );
    assert_eq!(
        links_of(conn, flight),
        [(back, -30_000, RULE_LINK.to_owned())]
    );
    assert_eq!(
        links_of(conn, rooms),
        [(back, -15_000, RULE_LINK.to_owned())]
    );
    let given: i64 = conn
        .query_row(
            "SELECT -sum(cents) FROM links WHERE booking_id = ?1 AND undone_at IS NULL",
            [back],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(given, 45_000, "never more than the transfer");

    let today = date("2026-06-01");
    let found = payments(conn, today).unwrap();
    assert_eq!(found[&flight].payer(), Some(("Erika Beispiel", 30_000)));
    assert_eq!(found[&rooms].payer(), Some(("Erika Beispiel", 15_000)));
    // Nothing is left of the transfer: a third invoice is not offered it.
    let third = invoice(conn, 3, seller, "Beispiel Reisen GmbH", "2026-03-06", 9_000);
    assert!(offered(conn, third, erika).is_empty());

    // "Rückgängig" of one gives its part back and leaves the other.
    assert!(undo(conn, flight, testing::t0()).unwrap());
    let found = payments(conn, today).unwrap();
    assert!(matches!(found[&flight], Payment::Overdue { .. }));
    assert_eq!(found[&rooms].payer(), Some(("Erika Beispiel", 15_000)));
    assert_eq!(offered(conn, third, erika)[0].free, 30_000);
}

#[test]
fn a_firm_an_own_account_and_a_sender_of_documents_are_no_person() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let account = account(conn);
    let firm = party(conn, "Beispiel Reisen GmbH");
    let shop = party(conn, "Beispiel Markt");
    let erika = party(conn, "Erika Beispiel");
    let jonas = party(conn, "Jonas Muster");
    // The owner's savings account, known by its IBAN as the other side of a transfer.
    let own = crate::parties::party_of(
        conn,
        "Max Mustermann",
        Some("GB82WEST12345698765432"),
        testing::t0(),
    )
    .unwrap()
    .unwrap();
    crate::statements::account_of(
        conn,
        "GB82WEST12345698765432",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    for (to, name) in [
        (firm, "Beispiel Reisen GmbH"),
        (shop, "Beispiel Markt"),
        (erika, "Erika Beispiel"),
        (own, "Max Mustermann"),
    ] {
        transfer(conn, "2026-03-10", 1_000, to, name, "x");
    }
    // The shop sent a document: a sender is no private payer. Jonas only got money from nobody: no transfer to him.
    invoice(conn, 1, shop, "Beispiel Markt", "2026-03-02", 1_000);
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, '2026-03-11', 2000, 'Gutschrift', 'Jonas Muster', 'x', ?2)",
        params![account, jonas],
    )
    .unwrap();
    assert_eq!(
        persons(conn)
            .unwrap()
            .into_iter()
            .map(|payer| payer.party)
            .collect::<Vec<_>>(),
        [erika]
    );
}

#[test]
fn an_invoice_long_overdue_is_asked_about_with_the_right_transfers_first_and_never_decided_by_itself()
 {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let seller = party(conn, "Beispiel Reisen GmbH");
    let erika = party(conn, "Erika Beispiel");
    let bill = invoice(
        conn,
        1,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-02",
        90_000,
    );
    // A transfer that says nothing of the invoice, one that names the seller's word, one that is a third of the gross.
    let other = transfer(conn, "2026-03-05", 1_250, erika, "Erika Beispiel", "Pizza");
    let named = transfer(
        conn,
        "2026-03-12",
        20_000,
        erika,
        "Erika Beispiel",
        "Anteil Reisen Sommer",
    );
    let third = transfer(
        conn,
        "2026-04-02",
        30_050,
        erika,
        "Erika Beispiel",
        "wie besprochen",
    );

    // Overdue since 2026-03-16: not asked before 30 days have passed.
    assert!(questions(conn, date("2026-04-10")).unwrap().is_empty());
    let today = date("2026-05-01");
    let asked = questions(conn, today).unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].document, asked[0].party, asked[0].name.as_str()),
        (bill, erika, "Erika Beispiel")
    );
    assert_eq!(
        asked[0]
            .transfers
            .iter()
            .map(|one| (one.booking, one.ticked))
            .collect::<Vec<_>>(),
        [(named, true), (third, true), (other, false)],
        "the ticked first, then by day"
    );

    // The rules run and decide nothing: no payer, no link, the invoice stays overdue.
    crate::links::find(conn, testing::t0()).unwrap();
    assert!(payers(conn).unwrap().is_empty());
    assert!(links_of(conn, bill).is_empty());
    assert!(matches!(
        payments(conn, today).unwrap()[&bill],
        Payment::Overdue { .. }
    ));

    // In "Prüfen" it is a group of its own, the person stands with each transfer.
    let groups = crate::review::groups(conn).unwrap();
    assert!(
        groups.contains(&(crate::review::PAID_BY.to_owned(), 1)),
        "{groups:?}"
    );
    let question = &crate::review::questions(conn, crate::review::PAID_BY).unwrap()[0];
    assert_eq!(question.document, bill);
    assert_eq!(question.text, "Hat Erika Beispiel diese Rechnung bezahlt?");
    assert_eq!(question.readings.len(), 3);
    assert_eq!(question.readings[0].value, named.to_string());
    assert_eq!(question.readings[0].reader, "Erika Beispiel");

    // "Nein": it stays overdue and is not asked again.
    crate::review::answer(
        conn,
        bill,
        crate::review::PAID_BY,
        &crate::review::Answer::No,
        testing::t0(),
    )
    .unwrap();
    assert!(questions(conn, today).unwrap().is_empty());
    assert!(payers(conn).unwrap().is_empty());

    // A second invoice, answered with "Ja": the person paid it with the ticked transfers.
    let next = invoice(
        conn,
        2,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-03",
        40_000,
    );
    let asked = questions(conn, today).unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].document, next);
    crate::review::answer(
        conn,
        next,
        crate::review::PAID_BY,
        &crate::review::Answer::Yes,
        testing::t0(),
    )
    .unwrap();
    let found = payments(conn, today).unwrap();
    // Only the transfer that names "Reisen" and is half the gross was ticked, so it alone is the share.
    assert_eq!(found[&next].payer(), Some(("Erika Beispiel", 20_000)));
    assert_eq!(
        links_of(conn, next),
        [(named, -20_000, RULE_LINK.to_owned())]
    );
    assert!(questions(conn, today).unwrap().is_empty());
    // Undone, it is not asked again either: the owner knows the invoice.
    assert!(undo(conn, next, testing::t0()).unwrap());
    assert!(questions(conn, today).unwrap().is_empty());
}

#[test]
fn an_invoice_with_a_booking_of_its_amount_or_transfers_to_two_persons_is_not_asked() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let seller = party(conn, "Beispiel Reisen GmbH");
    let erika = party(conn, "Erika Beispiel");
    let jonas = party(conn, "Jonas Muster");
    let today = date("2026-08-01");

    // Transfers to two persons in the window: the archive cannot tell who, so it does not ask.
    let two = invoice(
        conn,
        1,
        seller,
        "Beispiel Reisen GmbH",
        "2026-03-02",
        90_000,
    );
    transfer(
        conn,
        "2026-03-12",
        20_000,
        erika,
        "Erika Beispiel",
        "Reisen",
    );
    let to_jonas = transfer(conn, "2026-03-14", 20_000, jonas, "Jonas Muster", "Reisen");
    assert!(questions(conn, today).unwrap().is_empty());
    // With one of them gone it is asked.
    conn.execute("DELETE FROM bookings WHERE id = ?1", [to_jonas])
        .unwrap();
    assert_eq!(questions(conn, today).unwrap()[0].document, two);

    // A booking of its amount in its days is the question "Zahlung zuordnen", not this one.
    let account = account(conn);
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-20', -90000, 'Lastschrift', 'Unbekannt', 'x')",
        [account],
    )
    .unwrap();
    assert!(questions(conn, today).unwrap().is_empty());
}
