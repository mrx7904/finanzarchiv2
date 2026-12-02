use rusqlite::{Connection, params};

use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn invoice(conn: &Connection, number: u8, values: &[(&str, &str, &str)]) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'invoice', 'r.pdf', 1, 'dialog', 'x', 'filed')",
        [format!("{number:064x}")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value, reader) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, ?4, 1, 700.0, 'x')",
            params![id, field, value, reader],
        )
        .unwrap();
    }
    id
}

#[test]
fn a_value_says_where_it_stands_and_the_booking_that_paid_it_stands_beside() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = invoice(
        conn,
        1,
        &[
            ("sender", "Beispiel Musik", "code:5"),
            ("invoice_date", "2026-03-02", "code:5"),
            ("gross", "11900", "code:5"),
            ("net", "10000", "e-invoice"),
        ],
    );
    conn.execute(
        "INSERT INTO field_checks (document_id, field, check_id, passed, checked_at) VALUES (?1, 'gross', ?2, 1, 'x')",
        params![document, checks::SUM],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'sender', 'Beispiel Musikhaus', 'Beispiel Musikhaus', 'owner', 'x')",
        [document],
    )
    .unwrap();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, '2026-03-05', -11900, 'Lastschrift', '')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 11900, 'test', '{}', 'x')",
        params![document, booking],
    )
    .unwrap();
    let found = detail(conn, document).unwrap();
    let shown: Vec<(&str, &str, &str)> = found
        .values
        .iter()
        .map(|v| (v.name.as_str(), v.value.as_str(), v.source.as_str()))
        .collect();
    assert_eq!(
        shown,
        vec![
            ("Absender", "Beispiel Musikhaus", "owner"),
            ("Datum", "02.03.2026", "read"),
            ("Netto", "100,00 €", "sender"),
            ("Brutto", "119,00 €", "checked"),
        ]
    );
    assert_eq!(found.paid_by.len(), 1);
    assert_eq!(found.paid_by[0].amount, "119,00 €");
    assert_eq!(found.paid_by[0].day, "2026-03-05");
    // Each value names its reader and its page (#88); a value the owner typed stands on no page.
    let readers: Vec<(&str, &str, Option<u32>)> = found
        .values
        .iter()
        .map(|v| (v.name.as_str(), v.reader.as_str(), v.page))
        .collect();
    assert_eq!(
        readers,
        vec![
            ("Absender", "Du", None),
            ("Datum", "Code", Some(1)),
            ("Netto", "E-Rechnung", Some(1)),
            ("Brutto", "Code", Some(1))
        ]
    );
    assert!(
        found.values.iter().all(|v| v.mark.is_none()),
        "no box was stored"
    );
}

#[test]
fn a_value_with_its_box_marks_its_place_as_fractions_of_the_page() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = invoice(conn, 2, &[]);
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 2, 600.0, 800.0)",
        [document],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, read_at) VALUES (?1, 'gross', '85,00', '8500', 'code:5', 2, 60.0, 600.0, 180.0, 620.0, 'x')",
        [document],
    )
    .unwrap();
    let found = detail(conn, document).unwrap();
    let gross = found.values.iter().find(|v| v.field == "gross").unwrap();
    assert_eq!(gross.page, Some(2));
    assert_eq!(
        gross.mark.as_deref(),
        Some([0.1, 0.225, 0.2, 0.025].as_slice())
    );
}

#[test]
fn a_document_with_a_tax_assignment_can_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = invoice(
        conn,
        1,
        &[
            ("gross", "8900", "code:5"),
            ("invoice_date", "2026-02-01", "code:5"),
        ],
    );
    crate::taxes::assign(
        conn,
        crate::taxes::On::Document(document),
        &crate::taxes::Assignment {
            category: "arbeitsmittel".into(),
            share_percent: 100,
            refunded_cents: 0,
            labour_cents: None,
        },
        testing::t0(),
    )
    .unwrap();
    let root = crate::documents::archive_root(ready.path());
    crate::documents::delete(conn, &root, document).unwrap();
    let left: i64 = conn
        .query_row("SELECT count(*) FROM tax_assignments", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn an_order_needs_no_invoice_until_the_owner_says_otherwise_or_one_is_assigned() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    conn.execute(
        "INSERT INTO orders (shop, order_number, ordered_at, total_cents, found_at) VALUES ('Amazon', '123-1234567-1234567', '2026-03-01', 4995, 'x')",
        [],
    )
    .unwrap();
    let order = conn.last_insert_rowid();
    let near = invoice(
        conn,
        1,
        &[
            ("gross", "1999", "code:5"),
            ("invoice_date", "2026-03-02", "code:5"),
        ],
    );
    let same = invoice(
        conn,
        2,
        &[
            ("gross", "4995", "code:5"),
            ("invoice_date", "2026-05-20", "code:5"),
        ],
    );
    let far = invoice(
        conn,
        3,
        &[
            ("gross", "1999", "code:5"),
            ("invoice_date", "2025-01-02", "code:5"),
        ],
    );
    let order_of = |conn: &Connection| crate::orders::list(conn).unwrap().remove(0);
    assert!(!order_of(conn).no_invoice);
    assert!(crate::orders::set_needs_invoice(conn, order, false, testing::t0()).unwrap());
    assert!(order_of(conn).no_invoice);
    assert!(crate::orders::set_needs_invoice(conn, order, true, testing::t0()).unwrap());
    assert!(!order_of(conn).no_invoice);
    // The same total first, then the nearest day.
    let candidates: Vec<i64> = crate::orders::candidates(conn, order)
        .unwrap()
        .iter()
        .map(|c| c.document)
        .collect();
    assert_eq!(candidates, vec![same, near, far]);
    crate::orders::set_needs_invoice(conn, order, false, testing::t0()).unwrap();
    assert!(crate::orders::assign(conn, order, same).unwrap());
    let assigned = order_of(conn);
    assert_eq!(assigned.invoice.map(|(id, _)| id), Some(same));
    assert!(!assigned.no_invoice);
    // An invoice an order holds is no candidate of another.
    assert!(
        !crate::orders::candidates(conn, order)
            .unwrap()
            .iter()
            .any(|c| c.document == same)
    );
}

/// #72: several documents go with one call, the others stay.
#[test]
fn several_documents_are_deleted_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let ids: Vec<i64> = (1..=4)
        .map(|number| invoice(ready.connection(), number, &[]))
        .collect();
    let archive = Mutex::new(Opened::Ready(ready));
    let chosen: Vec<u32> = ids[..3]
        .iter()
        .map(|id| u32::try_from(*id).unwrap())
        .collect();
    delete_all(&archive, &chosen).unwrap();
    let Opened::Ready(ready) = &*archive.lock().unwrap() else {
        panic!("not ready")
    };
    let left: Vec<i64> = ready
        .connection()
        .prepare("SELECT id FROM documents")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(left, [ids[3]]);
}

/// An invented CSV export of layout B with a name of the account, newest first (#102).
const CSV: &str = "Umsatzanzeige;Datei erstellt am: 01.02.2026 08:00

IBAN;DE89 3704 0044 0532 0130 00
Kontoname;Girokonto Beispiel
Bank;Beispielbank
Zeitraum;01.01.2026 - 31.01.2026
Saldo;1.050,00;EUR

Buchung;Wertstellungsdatum;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Referenz;Saldo;Währung;Betrag;Währung
20.01.2026;20.01.2026;Muster Bäckerei;Lastschrift;\"Brot; Brötchen\";;1.050,00;EUR;-20,00;EUR
15.01.2026;15.01.2026;Beispiel Arbeitgeber GmbH;Gutschrift;-;;1.070,00;EUR;1.000,00;EUR
";

/// A CSV document with its lines stored as the intake stores them, and its statement read.
fn csv_document(conn: &Connection, number: u8, text: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'csv', 'statement', 'umsaetze.csv', 1, 'dialog', 'x', 'filed')",
        [format!("{number:064x}")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    let page = crate::pages::PageText {
        number: 1,
        width: 0.0,
        height: 0.0,
        lines: crate::statements::layout_b::lines_of(text),
    };
    crate::documents::save_pages(conn, id, &[page], "table").unwrap();
    let lines = crate::readers::lines_of(conn, id).unwrap();
    crate::statements::store(conn, id, &lines, testing::t0())
        .unwrap()
        .unwrap();
    id
}

#[test]
fn a_csv_statement_is_a_table_with_its_head_and_its_bookings() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = csv_document(conn, 1, CSV);
    let table = table::of_document(conn, document).unwrap();
    assert_eq!(table.name.as_deref(), Some("Girokonto Beispiel"));
    assert_eq!(table.iban, "DE89 3704 0044 0532 0130 00");
    assert_eq!(table.bank.as_deref(), Some("Beispielbank"));
    assert_eq!(
        (table.from.as_str(), table.to.as_str()),
        ("2026-01-01", "2026-01-31")
    );
    assert_eq!(table.closing, 105_000);
    type Row<'a> = (u32, &'a str, Option<&'a str>, &'a str, i32, i32);
    let rows: Vec<Row> = table
        .rows
        .iter()
        .map(|row| {
            (
                row.line,
                row.day.as_str(),
                row.other_side.as_deref(),
                row.purpose.as_str(),
                row.cents,
                row.balance,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                10,
                "2026-01-20",
                Some("Muster Bäckerei"),
                "Brot; Brötchen",
                -2_000,
                105_000
            ),
            (
                11,
                "2026-01-15",
                Some("Beispiel Arbeitgeber GmbH"),
                "",
                100_000,
                107_000
            ),
        ],
        "newest first as the file lists them, a quoted purpose whole, a dash no purpose"
    );
    let booking_of = |cents: i64| -> u32 {
        conn.query_row(
            "SELECT id FROM bookings WHERE amount_cents = ?1",
            [cents],
            |row| row.get(0),
        )
        .unwrap()
    };
    assert_eq!(
        table.rows.iter().map(|row| row.booking).collect::<Vec<_>>(),
        [Some(booking_of(-2_000)), Some(booking_of(100_000))],
        "each row leads to the booking read from its line"
    );
    let pdf = invoice(conn, 2, &[]);
    assert_eq!(
        table::of_document(conn, pdf).unwrap_err().kind,
        crate::commands::ErrorKind::NotFound,
        "a PDF has a page, no table"
    );
}

#[test]
fn a_row_another_export_took_over_leads_to_the_booking_that_counts() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let earlier = csv_document(conn, 1, CSV);
    // A later export of the same account repeats the booking of the 20th (#97).
    let later = csv_document(
        conn,
        2,
        &CSV.replace(
            "Zeitraum;01.01.2026 - 31.01.2026",
            "Zeitraum;20.01.2026 - 31.01.2026",
        )
        .replace(
            "15.01.2026;15.01.2026;Beispiel Arbeitgeber GmbH;Gutschrift;-;;1.070,00;EUR;1.000,00;EUR\n",
            "",
        ),
    );
    let first = table::of_document(conn, earlier).unwrap();
    let second = table::of_document(conn, later).unwrap();
    assert_eq!(second.rows.len(), 1);
    assert!(first.rows[0].booking.is_some());
    assert_eq!(second.rows[0].booking, first.rows[0].booking);
    let counting: i64 = conn
        .query_row(
            "SELECT count(*) FROM bookings WHERE replaced_by IS NULL AND amount_cents = -2000",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(counting, 1, "the booking of the 20th counts once");
}

#[test]
fn deleting_several_documents_is_one_change_and_takes_their_page_images() {
    let dir = tempfile::tempdir().unwrap();
    let archive = std::sync::Mutex::new(Opened::Ready(ready(dir.path())));
    let (first, second, root) = {
        let guard = archive.lock().unwrap();
        let Opened::Ready(ready) = &*guard else {
            panic!("ready")
        };
        let conn = ready.connection();
        let first = invoice(conn, 1, &[("gross", "8900", "code:5")]);
        let second = invoice(conn, 2, &[("gross", "1200", "code:5")]);
        (first, second, crate::documents::archive_root(ready.path()))
    };
    // A page image of the first, named by its hash as the cache names them.
    let cache = root.parent().unwrap().join(crate::previews::FOLDER);
    std::fs::create_dir_all(&cache).unwrap();
    let image = cache.join(format!("{:064x}-1-640.png", 1));
    std::fs::write(&image, b"png").unwrap();
    let count = |archive: &std::sync::Mutex<Opened>| -> i64 {
        let guard = archive.lock().unwrap();
        let Opened::Ready(ready) = &*guard else {
            panic!("ready")
        };
        ready
            .connection()
            .query_row("SELECT count(*) FROM documents", [], |row| row.get(0))
            .unwrap()
    };
    // The third does not exist: nothing goes (#129).
    let missing = u32::try_from(second + 100).unwrap();
    assert!(
        delete_all(
            &archive,
            &[
                u32::try_from(first).unwrap(),
                u32::try_from(second).unwrap(),
                missing
            ]
        )
        .is_err()
    );
    assert_eq!(count(&archive), 2, "a failure in the middle leaves both");
    assert!(image.exists());
    delete_all(
        &archive,
        &[
            u32::try_from(first).unwrap(),
            u32::try_from(second).unwrap(),
        ],
    )
    .unwrap();
    assert_eq!(count(&archive), 0);
    assert!(!image.exists(), "the pages of a deleted document go too");
}
