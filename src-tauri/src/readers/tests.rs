use super::*;
use crate::archive;
use crate::documents::{self, Outcome, Source};
use crate::testing::{self, ready_at as ready};

fn invoice(ready: &archive::Archive, root: &std::path::Path) -> i64 {
    invoice_numbered(ready, root, "R-7")
}

fn invoice_numbered(ready: &archive::Archive, root: &std::path::Path, number: &str) -> i64 {
    let bytes = testing::pdf(&[
        "Beispiel Stadtwerke GmbH",
        &format!("Rechnungsnummer {number}"),
        "Umsatzsteuer 19 % 1,90",
        "Rechnungsbetrag 11,90",
    ]);
    let Outcome::Added { id } = documents::import_bytes(
        ready.connection(),
        root,
        Some(testing::pdfium()),
        &bytes,
        "r.pdf",
        Source::Dialog,
        testing::t0(),
    ) else {
        panic!("not added")
    };
    let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
    documents::save_pages(ready.connection(), id, &read, "text").unwrap();
    id
}

#[test]
fn a_value_without_a_reader_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let id = invoice(&ready, &dir.path().join("Archiv"));
    let refused = ready.connection().execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'gross', '1,00', '100', '', 'x')",
            [id],
        );
    assert!(refused.is_err(), "an empty reader must be refused");
}

#[test]
fn reading_stores_each_value_with_its_line_and_keeps_the_owners() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let id = invoice(&ready, &dir.path().join("Archiv"));
    let conn = ready.connection();
    conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'gross', '11,90', '1190', 'owner', 'x')",
            [id],
        )
        .unwrap();
    assert!(read_document(conn, id, crate::kinds::Kind::Invoice, testing::t0()).unwrap() >= 4);
    assert!(
        read_document(conn, id, crate::kinds::Kind::Invoice, testing::t0()).unwrap() >= 4,
        "reading again replaces, never doubles"
    );
    let (printed, page, top): (String, i64, f64) = conn
            .query_row("SELECT printed, page, top FROM field_values WHERE document_id = ?1 AND field = 'gross' AND reader LIKE 'code:%'", [id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
    assert_eq!((printed.as_str(), page), ("11,90", 1));
    assert!(top > 0.0);
    let owners: i64 = conn
        .query_row(
            "SELECT count(*) FROM field_values WHERE reader = 'owner'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(owners, 1, "the owner's value stays");
    let doubled: i64 = conn
            .query_row("SELECT count(*) FROM field_values WHERE document_id = ?1 AND field = 'gross' AND reader LIKE 'code:%'", [id], |row| row.get(0))
            .unwrap();
    assert_eq!(doubled, 1);
}

#[test]
fn a_newer_version_replaces_the_values_of_the_older_one() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let id = invoice(&ready, &dir.path().join("Archiv"));
    let conn = ready.connection();
    conn.execute(            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'gross', '9,99', '999', 'code:1', 'x')",            [id],        )        .unwrap();
    read_document(conn, id, crate::kinds::Kind::Invoice, testing::t0()).unwrap();
    let old: i64 = conn
        .query_row(
            "SELECT count(*) FROM field_values WHERE reader = 'code:1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(old, 0);
}
#[test]
fn the_attachments_of_older_pdfs_are_looked_for_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let root = dir.path().join("Archiv");
    let bytes = testing::pdf_with_xml(
        &["Rechnungsnummer R-1"],
        "factur-x.xml",
        testing::E_INVOICE_XML,
    );
    let Outcome::Added { id } = documents::import_bytes(
        ready.connection(),
        &root,
        Some(testing::pdfium()),
        &bytes,
        "e.pdf",
        Source::Dialog,
        testing::t0(),
    ) else {
        panic!("not added")
    };
    let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
    documents::save_pages(ready.connection(), id, &read, "text").unwrap();
    let conn = ready.connection();
    assert_eq!(
        e_invoice::extract_missing(conn, &root, testing::pdfium()).unwrap(),
        1
    );
    assert_eq!(
        e_invoice::extract_missing(conn, &root, testing::pdfium()).unwrap(),
        0
    );
    let xml = e_invoice::attachment_of(conn, id).unwrap().unwrap();
    assert_eq!(xml, testing::E_INVOICE_XML.as_bytes());
}
#[test]
fn documents_of_an_older_reader_are_read_again_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let id = invoice(&ready, &dir.path().join("Archiv"));
    let conn = ready.connection();
    documents::set_kind(conn, id, crate::kinds::Kind::Invoice, &["rechnungsnummer"]).unwrap();
    assert_eq!(read_outdated(conn, testing::t0()).unwrap(), 1);
    assert_eq!(read_outdated(conn, testing::t0()).unwrap(), 0);
    let values: i64 = conn
        .query_row(
            "SELECT count(*) FROM field_values WHERE document_id = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(values >= 4);
}

#[test]
fn a_kind_the_owner_chooses_between_two_documents_stays() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = dir.path().join("Archiv");
    let first = invoice_numbered(&ready, &root, "R-1");
    let second = invoice_numbered(&ready, &root, "R-2");
    for id in [first, second] {
        documents::set_kind(conn, id, crate::kinds::Kind::Invoice, &["rechnungsnummer"]).unwrap();
    }
    assert_eq!(
        read_next_outdated(conn, 0, testing::t0()).unwrap(),
        Some(first)
    );
    documents::set_kind(conn, second, crate::kinds::Kind::Contract, &["owner"]).unwrap();
    assert_eq!(
        read_next_outdated(conn, first, testing::t0()).unwrap(),
        Some(second)
    );
    let kind: String = conn
        .query_row(
            "SELECT kind FROM documents WHERE id = ?1",
            [second],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kind, "contract");
}

#[test]
fn a_document_the_owner_deletes_between_two_documents_is_passed_over() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = dir.path().join("Archiv");
    let ids = ["R-1", "R-2", "R-3"].map(|number| invoice_numbered(&ready, &root, number));
    for id in ids {
        documents::set_kind(conn, id, crate::kinds::Kind::Invoice, &["rechnungsnummer"]).unwrap();
    }
    let next = |after| read_next_outdated(conn, after, testing::t0()).unwrap();
    assert_eq!(next(0), Some(ids[0]));
    documents::delete(conn, &root, ids[1]).unwrap();
    assert_eq!(next(ids[0]), Some(ids[2]));
    assert_eq!(next(ids[2]), None);
}

#[test]
fn a_payment_mail_of_paypal_read_again_is_a_receipt_whatever_its_mail_was_called() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let bytes = testing::pdf(&[
        "Von: service@paypal.de <service@paypal.de>",
        "Datum: 14.04.2026 09:30",
        "Betreff: Beleg für Ihre PayPal-Zahlung",
        "Zahlung an",
        "Beispiel Kino GmbH",
        "Summe 12,50 € EUR",
    ]);
    let Outcome::Added { id } = documents::import_bytes(
        ready.connection(),
        &dir.path().join("Archiv"),
        Some(testing::pdfium()),
        &bytes,
        "m.pdf",
        Source::Mail,
        testing::t0(),
    ) else {
        panic!("not added")
    };
    let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
    let conn = ready.connection();
    documents::save_pages(conn, id, &read, "mail").unwrap();
    conn.execute(
        "UPDATE documents SET file_type = 'mail' WHERE id = ?1",
        [id],
    )
    .unwrap();
    documents::set_kind(conn, id, crate::kinds::Kind::Payslip, &["mail:model"]).unwrap();
    // The model took the bank line of a refund for its number.
    conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'invoice_number', 'Beispielbank eG Musterstadt ••1234', 'x', 'model:beispiel', 'x')",
            [id],
        )
        .unwrap();
    read_outdated(conn, testing::t0()).unwrap();
    let numbers: i64 = conn
        .query_row(
            "SELECT count(*) FROM field_values WHERE document_id = ?1 AND reader LIKE 'model:%'",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        numbers, 0,
        "a number refused now is dropped on reading again"
    );
    let kind: String = conn
        .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kind, "receipt");
}

#[test]
fn a_document_of_no_kind_read_again_may_turn_out_an_invoice() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let id = invoice(&ready, &dir.path().join("Archiv"));
    let conn = ready.connection();
    documents::set_kind(conn, id, crate::kinds::Kind::Other, &[]).unwrap();
    read_outdated(conn, testing::t0()).unwrap();
    let kind: String = conn
        .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kind, "invoice");
}

#[test]
fn a_filed_invoice_read_again_follows_its_template_and_the_owners_name_stays() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let root = dir.path().join("Archiv");
    let conn = ready.connection();
    let mut ids = Vec::new();
    for file in ["a.pdf", "b.pdf"] {
        let bytes = testing::pdf(&[
            "Rechnung",
            &format!("Zahlungsreferenznummer 1ABCDEF2GHIJK3L{}", ids.len()),
            "Verkauft von Beispiel Haendler GmbH",
            "Rechnungsdatum 10.11.2026",
            "Rechnungsnummer DE6ABCDEFGH",
            "Beschreibung Menge Preis",
            "Beispiel Grafikkarte 16 GB, PCIe 5.0 | B0ABCDEFGH 1 169,99",
            "Zahlbetrag 169,99",
        ]);
        let Outcome::Added { id } = documents::import_bytes(
            conn,
            &root,
            Some(testing::pdfium()),
            &bytes,
            file,
            Source::Dialog,
            testing::t0(),
        ) else {
            panic!("not added")
        };
        let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
        documents::save_pages(conn, id, &read, "text").unwrap();
        documents::set_kind(conn, id, crate::kinds::Kind::Invoice, &["rechnungsnummer"]).unwrap();
        // As the reader of version 7 read it: the reference as the sender.
        conn.execute(
                "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'sender', 'Zahlungsreferenznummer 1ABC', 'Zahlungsreferenznummer 1ABC', 'code:7', 'x')",
                [id],
            )
            .unwrap();
        conn.execute(
            "UPDATE documents SET state = 'filed', read_version = 7 WHERE id = ?1",
            [id],
        )
        .unwrap();
        crate::naming::name_document(conn, id).unwrap();
        ids.push(id);
    }
    crate::parties::assign(conn, testing::t0()).unwrap();
    crate::naming::rename(conn, ids[1], "Meine Grafikkarte").unwrap();
    assert_eq!(read_outdated(conn, testing::t0()).unwrap(), 2);
    let name = |id: i64| -> String {
        conn.query_row("SELECT name FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert_eq!(
        name(ids[0]),
        "2026-11-10_Beispiel Haendler_Beispiel Grafikkarte 16 GB"
    );
    assert_eq!(name(ids[1]), "Meine Grafikkarte", "the owner's name stays");
    let party: String = conn
        .query_row(
            "SELECT p.name FROM documents d JOIN parties p ON p.id = d.party_id WHERE d.id = ?1",
            [ids[0]],
            |row| row.get(0),
        )
        .unwrap();
    assert!(party.contains("Haendler"), "{party}");
}
