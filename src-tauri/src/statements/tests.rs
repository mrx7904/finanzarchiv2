use super::*;
use jiff::civil::date;

/// A line of a page at the given left edge, top to bottom in the order given.
fn line(page: u32, left: f64, text: &str, index: usize) -> Line {
    let top = 800.0 - 12.0 * index as f64;
    Line {
        page,
        text: text.into(),
        left,
        bottom: top - 9.0,
        right: 560.0,
        top,
    }
}

/// An invented statement of layout A over two pages, with a December booking in January, a carry
/// between the pages, a negative closing balance, the codes of the form at the left edge and the
/// text after the table. Every value is made up.
fn sample() -> Vec<Line> {
    let page_1 = [
        (125.0, "Beispielbank eG"),
        (336.0, "Kontoauszug Nr. 1/2026"),
        (335.0, "erstellt am 31.01.2026 08:00 Blatt 1 von 2"),
        (336.0, "IBAN: DE89 3704 0044 0532 0130 00 BIC: MUSTDEXXXXX"),
        (40.0, "Bu-Tag Wert Vorgang"),
        (234.0, "alter Kontostand vom 30.12.2025 100,00 H"),
        (40.0, "31.12. 31.12. Basislastschrift 30,00 S"),
        (116.0, "Testhaus Energie AG"),
        (116.0, "Abschlag Dezember"),
        (116.0, "Kunde 4711"),
        (40.0, "15.01. 15.01. Lohn/Gehalt 1.000,00 H"),
        (116.0, "Beispiel Arbeitgeber GmbH"),
        (278.0, "Übertrag auf Blatt 2 1.070,00 H"),
        (2.0, "9999"),
    ];
    let page_2 = [
        (125.0, "Beispielbank eG"),
        (336.0, "Kontoauszug Nr. 1/2026"),
        (40.0, "Bu-Tag Wert Vorgang"),
        (278.0, "Übertrag von Blatt 1 1.070,00 H"),
        (40.0, "20.01. 20.01. Überweisungsauftrag 1.120,50 S"),
        (116.0, "Muster Vermietung"),
        (116.0, "Miete Januar"),
        (234.0, "neuer Kontostand vom 31.01.2026 50,50 S"),
        (
            56.0,
            "Bitte prüfen Sie diesen Kontoauszug, 30,00 H gelten als genehmigt.",
        ),
    ];
    let mut lines: Vec<Line> = page_1
        .iter()
        .enumerate()
        .map(|(index, (left, text))| line(1, *left, text, index))
        .collect();
    lines.extend(
        page_2
            .iter()
            .enumerate()
            .map(|(index, (left, text))| line(2, *left, text, index)),
    );
    lines
}

#[test]
fn a_statement_of_layout_a_is_read_with_every_booking() {
    let statement = read(&sample()).expect("layout A");
    assert_eq!(statement.layout, "A");
    assert_eq!(statement.iban, "DE89370400440532013000");
    assert_eq!(statement.number.as_deref(), Some("1/2026"));
    assert_eq!(statement.bank.as_deref(), Some("Beispielbank eG"));
    assert_eq!(
        (statement.opening_day, statement.closing_day),
        (date(2025, 12, 30), date(2026, 1, 31))
    );
    assert_eq!(
        (statement.opening, statement.closing),
        (Cents::new(10_000), Cents::new(-5_050))
    );
    let days: Vec<Date> = statement
        .bookings
        .iter()
        .map(|booking| booking.day)
        .collect();
    assert_eq!(
        days,
        [date(2025, 12, 31), date(2026, 1, 15), date(2026, 1, 20)],
        "December is of the year before"
    );
    let amounts: Vec<i64> = statement
        .bookings
        .iter()
        .map(|booking| booking.amount.value())
        .collect();
    assert_eq!(amounts, [-3_000, 100_000, -112_050]);
    let first = &statement.bookings[0];
    assert_eq!(first.kind, "Basislastschrift");
    assert_eq!(first.other_side.as_deref(), Some("Testhaus Energie AG"));
    assert_eq!(first.purpose, "Abschlag Dezember Kunde 4711");
    assert_eq!(
        statement.bookings[2].line.page, 2,
        "the carry over the page is no booking"
    );
    assert_eq!(statement.difference(), Some(Cents::ZERO));
}

#[test]
fn the_first_statement_of_an_account_has_an_old_balance_without_a_day() {
    let mut lines = sample();
    for line in &mut lines {
        if line.text.starts_with("alter Kontostand") {
            line.text = "alter Kontostand 100,00 H".into();
        }
    }
    let statement = read(&lines).unwrap();
    assert_eq!(
        statement.opening_day,
        date(2025, 12, 30),
        "the day before the first booking"
    );
    assert_eq!(statement.difference(), Some(Cents::ZERO));
}

#[test]
fn another_layout_or_a_missing_balance_is_no_statement_of_layout_a() {
    let mut lines = sample();
    lines.retain(|line| !line.text.contains("neuer Kontostand"));
    assert_eq!(read(&lines), None);
    let other = vec![
        line(1, 60.0, "Umsatzübersicht 2/2026", 0),
        line(1, 60.0, "Saldo alt 100,00", 1),
    ];
    assert_eq!(read(&other), None);
}

#[test]
fn a_statement_that_does_not_add_up_shows_its_difference() {
    let mut lines = sample();
    for line in &mut lines {
        if line.text.starts_with("neuer Kontostand") {
            line.text = "neuer Kontostand vom 31.01.2026 49,50 S".into();
        }
    }
    let statement = read(&lines).unwrap();
    assert_eq!(statement.difference(), Some(Cents::new(-100)));
}

#[test]
fn storing_makes_the_account_once_and_replaces_an_earlier_reading() {
    let dir = tempfile::tempdir().unwrap();
    let opened = crate::archive::open(
        &dir.path().join(crate::archive::FILE_NAME),
        crate::testing::t0(),
    )
    .unwrap();
    let crate::archive::Opened::Ready(ready) = opened else {
        panic!("not ready")
    };
    let conn = ready.connection();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'statement', 'a.pdf', 1, 'dialog', 'x')",
        [format!("{:064x}", 1)],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    store(conn, document, &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    store(conn, document, &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    let counts: (i64, i64, i64) = conn
        .query_row("SELECT (SELECT count(*) FROM accounts), (SELECT count(*) FROM statements), (SELECT count(*) FROM bookings)", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap();
    assert_eq!(counts, (1, 1, 3), "read again, never doubled");
    let name: String = conn
        .query_row("SELECT name FROM accounts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(name, "Beispielbank …3000");
    assert_eq!(
        difference_of(conn, document)
            .unwrap()
            .map(|(_, _, _, count)| count),
        Some(3)
    );
    forget(conn, document).unwrap();
    assert_eq!(difference_of(conn, document).unwrap(), None);
}

#[test]
fn a_bank_whose_letters_stand_apart_is_joined_and_its_account_follows() {
    // Invented, in the shape of a text layer that spaced the letters of the bank apart (#110).
    let spaced = "B e i s p i e l b a n k e G";
    let mut lines = sample();
    for line in lines
        .iter_mut()
        .filter(|line| line.text == "Beispielbank eG")
    {
        line.text = spaced.into();
    }
    let statement = read(&lines).expect("layout A");
    assert_eq!(statement.bank.as_deref(), Some("Beispielbank eG"));
    let dir = tempfile::tempdir().unwrap();
    let crate::archive::Opened::Ready(ready) = crate::archive::open(
        &dir.path().join(crate::archive::FILE_NAME),
        crate::testing::t0(),
    )
    .unwrap() else {
        panic!("not ready")
    };
    let conn = ready.connection();
    for (iban, name) in [
        (
            "DE89370400440532013000",
            "B e i s p i e l b a n k e G …3000",
        ),
        ("DE00123456780000004711", "Mein Konto"),
    ] {
        // As an older reader made them: the bank spaced apart, one account renamed by the owner.
        conn.execute(
            "INSERT INTO accounts (iban, bank, name, created_at) VALUES (?1, ?2, ?3, 'x')",
            params![iban, spaced, name],
        )
        .unwrap();
    }
    account_of(
        conn,
        "DE89370400440532013000",
        statement.bank.as_deref(),
        crate::testing::t0(),
    )
    .unwrap();
    account_of(
        conn,
        "DE00123456780000004711",
        statement.bank.as_deref(),
        crate::testing::t0(),
    )
    .unwrap();
    let accounts: Vec<(String, String)> = conn
        .prepare("SELECT bank, name FROM accounts ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        accounts,
        [
            (
                "Beispielbank eG".to_owned(),
                "Beispielbank …3000".to_owned()
            ),
            ("Beispielbank eG".to_owned(), "Mein Konto".to_owned()),
        ],
        "the owner's name stays"
    );
}

/// An invented CSV export in layout B of the same account as `sample`, newest first.
const CSV: &str = "Umsatzanzeige;Datei erstellt am: 01.02.2026 08:00

IBAN;DE89 3704 0044 0532 0130 00
Kontoname;Girokonto
Bank;Beispielbank
Kunde;Erika Musterfrau
Zeitraum;01.01.2026 - 31.01.2026
Saldo;1.050,00;EUR

Sortierung;Datum absteigend

Buchung;Valuta;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Referenz;Saldo;Währung;Betrag;Währung
20.01.2026;20.01.2026;Muster Bäckerei;Lastschrift;Brot \"Vollkorn\";;1.050,00;EUR;-20,00;EUR
15.01.2026;15.01.2026;Beispiel Arbeitgeber GmbH;Gutschrift;-;;1.070,00;EUR;1.000,00;EUR
";

fn csv_lines(text: &str) -> Vec<Line> {
    layout_b::lines_of(text)
        .into_iter()
        .map(|line| Line {
            page: 1,
            text: line.text,
            left: f64::from(line.left),
            bottom: f64::from(line.bottom),
            right: f64::from(line.right),
            top: f64::from(line.top),
        })
        .collect()
}

#[test]
fn a_csv_of_layout_b_is_read_oldest_first_and_proved_by_its_balances() {
    assert!(layout_b::looks_like(CSV));
    assert!(
        !layout_b::looks_like("Name;Betrag\nMiete;12,00\n"),
        "any other CSV is refused"
    );
    let statement = read(&csv_lines(CSV)).expect("layout B");
    assert_eq!(statement.layout, "B");
    assert_eq!(statement.iban, "DE89370400440532013000");
    assert_eq!(statement.bank.as_deref(), Some("Beispielbank"));
    assert_eq!(
        (statement.opening_day, statement.closing_day),
        (date(2025, 12, 31), date(2026, 1, 31))
    );
    assert_eq!(
        (statement.opening, statement.closing),
        (Cents::new(7_000), Cents::new(105_000))
    );
    let days: Vec<Date> = statement
        .bookings
        .iter()
        .map(|booking| booking.day)
        .collect();
    assert_eq!(days, [date(2026, 1, 15), date(2026, 1, 20)]);
    assert_eq!(statement.bookings[0].purpose, "", "a dash is no purpose");
    assert_eq!(statement.bookings[1].purpose, "Brot \"Vollkorn\"");
    assert_eq!(
        statement.bookings[1].other_side.as_deref(),
        Some("Muster Bäckerei")
    );
    assert_eq!(statement.difference(), Some(Cents::ZERO));
}

#[test]
fn a_csv_in_windows_1252_is_decoded() {
    let bytes: Vec<u8> =
        b"Umsatzanzeige;x\nIBAN;DE00\nBuchung;Valuta;Auftraggeber/Empf\xe4nger;Saldo;Betrag\n"
            .to_vec();
    let text = layout_b::decode(&bytes);
    assert!(text.contains("Empfänger"));
    assert!(layout_b::looks_like(&text));
    assert_eq!(
        layout_b::decode(b"\xEF\xBB\xBFUmsatz"),
        "Umsatz",
        "a BOM is dropped"
    );
    assert_eq!(
        layout_b::cells("a;\"b;c\";\"d \"\"e\"\"\""),
        ["a", "b;c", "d \"e\""]
    );
}

/// A fresh archive with a statement document for each file type given, in that order.
fn archive_with(file_types: &[&str]) -> (tempfile::TempDir, crate::archive::Archive, Vec<i64>) {
    let dir = tempfile::tempdir().unwrap();
    let crate::archive::Opened::Ready(ready) = crate::archive::open(
        &dir.path().join(crate::archive::FILE_NAME),
        crate::testing::t0(),
    )
    .unwrap() else {
        panic!("not ready")
    };
    let mut documents = Vec::new();
    for (number, file_type) in file_types.iter().enumerate() {
        ready
            .connection()
            .execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, ?2, 'statement', 'a', 1, 'dialog', 'x')",
                params![format!("{:064x}", number + 1), file_type],
            )
            .unwrap();
        documents.push(ready.connection().last_insert_rowid());
    }
    (dir, ready, documents)
}

/// How many bookings count and how many gave way.
fn counting(conn: &Connection) -> (i64, i64) {
    conn.query_row(
        "SELECT count(*) FILTER (WHERE replaced_by IS NULL), count(*) FILTER (WHERE replaced_by IS NOT NULL) FROM bookings",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}

/// The layouts of the statements whose bookings gave way, one per booking.
fn given_way(conn: &Connection) -> Vec<String> {
    conn.prepare("SELECT s.layout FROM bookings b JOIN statements s ON s.id = b.statement_id WHERE b.replaced_by IS NOT NULL ORDER BY b.id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn of_a_pdf_and_a_csv_with_the_same_closing_day_the_one_read_later_counts() {
    let (_dir, ready, documents) = archive_with(&["pdf", "csv"]);
    let conn = ready.connection();
    store(conn, documents[0], &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    store(conn, documents[1], &csv_lines(CSV), crate::testing::t0())
        .unwrap()
        .unwrap();
    // The PDF's salary gives way to its twin in the CSV, its rent to the CSV, which has none on
    // that day. Its booking of 31 December lies before the days of the CSV and counts.
    assert_eq!(counting(conn), (3, 2));
    assert_eq!(given_way(conn), ["A", "A"], "the PDF's bookings give way");
    store(conn, documents[1], &csv_lines(CSV), crate::testing::t0())
        .unwrap()
        .unwrap();
    assert_eq!(
        counting(conn),
        (3, 2),
        "read again, joined again, never doubled"
    );
    forget(conn, documents[1]).unwrap();
    assert_eq!(
        counting(conn),
        (3, 0),
        "without the CSV the PDF's bookings count again"
    );
}

#[test]
fn the_newer_statement_counts_whatever_order_they_were_read_in() {
    for order in [[0, 1], [1, 0]] {
        let (_dir, ready, documents) = archive_with(&["pdf", "csv"]);
        let conn = ready.connection();
        let files = [sample(), csv_lines(CSV_LATER)];
        for at in order {
            store(conn, documents[at], &files[at], crate::testing::t0())
                .unwrap()
                .unwrap();
        }
        // The CSV ends on 7 February, after the PDF: in the days from 18 January the PDF's
        // bookings give way, its rent too, though the CSV lists no rent.
        assert_eq!(counting(conn), (5, 1), "order {order:?}");
        assert_eq!(given_way(conn), ["A"], "order {order:?}");
    }
}

#[test]
fn a_statement_read_again_keeps_its_bookings_and_what_hangs_on_them() {
    let dir = tempfile::tempdir().unwrap();
    let crate::archive::Opened::Ready(ready) = crate::archive::open(
        &dir.path().join(crate::archive::FILE_NAME),
        crate::testing::t0(),
    )
    .unwrap() else {
        panic!("not ready")
    };
    let conn = ready.connection();
    let document_of = |number: u8, kind: &str| {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', ?2, 'a.pdf', 1, 'dialog', 'x')",
            rusqlite::params![format!("{number:064x}"), kind],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    let document = document_of(1, "statement");
    let invoice = document_of(2, "invoice");
    store(conn, document, &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    let ids = |conn: &Connection| -> Vec<i64> {
        conn.prepare("SELECT id FROM bookings ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let before = ids(conn);
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -100, 'link.owner:1', '{}', 'x')",
        rusqlite::params![invoice, before[0]],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO corrections (kind, booking_id, made_at) VALUES ('booking-category', ?1, 'x')",
        [before[1]],
    )
    .unwrap();
    // A reader of another kind changed: read again, nothing of it changes.
    store(conn, document, &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    assert_eq!(ids(conn), before, "the same bookings");
    let links: i64 = conn
        .query_row("SELECT count(*) FROM links", [], |row| row.get(0))
        .unwrap();
    assert_eq!(links, 1, "the link stays");

    // When the statement reads otherwise, what hung on its bookings goes before they do.
    let shorter: Vec<Line> = sample()
        .into_iter()
        .filter(|line| !line.text.contains("Miete"))
        .collect();
    let _ = store(conn, document, &shorter, crate::testing::t0()).unwrap();
    forget(conn, document).unwrap();
    let left: (i64, i64) = conn
        .query_row("SELECT (SELECT count(*) FROM links), (SELECT count(*) FROM corrections WHERE booking_id IS NOT NULL)", [], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap();
    assert_eq!(left, (0, 0));
    let broken: i64 = conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
}

/// The export of the same account a week later: it repeats the 20th and adds two equal bookings of the 25th.
const CSV_LATER: &str = "Umsatzanzeige;Datei erstellt am: 08.02.2026 08:00

IBAN;DE89 3704 0044 0532 0130 00
Kontoname;Girokonto
Bank;Beispielbank
Kunde;Erika Musterfrau
Zeitraum;18.01.2026 - 07.02.2026
Saldo;1.049,00;EUR

Sortierung;Datum absteigend

Buchung;Valuta;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Referenz;Saldo;Währung;Betrag;Währung
25.01.2026;25.01.2026;Kleingeld Sparen;Gutschrift;Aufrundung;;1.049,00;EUR;-0,50;EUR
25.01.2026;25.01.2026;Kleingeld Sparen;Gutschrift;Aufrundung;;1.049,50;EUR;-0,50;EUR
20.01.2026;20.01.2026;Muster Bäckerei;Lastschrift;Brot \"Vollkorn\";;1.050,00;EUR;-20,00;EUR
";

#[test]
fn two_csv_exports_that_overlap_count_each_booking_once_the_newer_first() {
    let (_dir, ready, documents) = archive_with(&["csv", "csv"]);
    let conn = ready.connection();
    store(conn, documents[0], &csv_lines(CSV), crate::testing::t0())
        .unwrap()
        .unwrap();
    store(
        conn,
        documents[1],
        &csv_lines(CSV_LATER),
        crate::testing::t0(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        counting(conn),
        (4, 1),
        "the 15th, the 20th once and both equal bookings of the 25th"
    );
    let earlier: i64 = conn
        .query_row(
            "SELECT b.statement_id FROM bookings b WHERE b.replaced_by IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let first: i64 = conn
        .query_row(
            "SELECT id FROM statements WHERE document_id = ?1",
            [documents[0]],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(earlier, first, "the earlier export's twin gives way");
    // Each export reckons with every booking printed on it, also the twin the other counts (#115).
    let account: i64 = conn
        .query_row("SELECT account_id FROM statements LIMIT 1", [], |row| {
            row.get(0)
        })
        .unwrap();
    for reckoning in crate::account_months::statements(conn, account).unwrap() {
        assert_eq!(
            reckoning.difference, 0,
            "statement {} adds up",
            reckoning.statement
        );
    }
    assert_eq!(
        crate::accounts::findings(conn, account).unwrap(),
        [],
        "the account holds against both exports"
    );
    assert_eq!(
        overlap::join_all(conn).unwrap(),
        0,
        "joined once, never again"
    );
    store(
        conn,
        documents[1],
        &csv_lines(CSV_LATER),
        crate::testing::t0(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(counting(conn), (4, 1), "read again, never doubled");
    forget(conn, documents[1]).unwrap();
    assert_eq!(
        counting(conn),
        (2, 0),
        "without the later export the earlier one's booking counts again"
    );
    // Read before #122, the earlier export counting: the pass at start turns it round.
    store(
        conn,
        documents[1],
        &csv_lines(CSV_LATER),
        crate::testing::t0(),
    )
    .unwrap()
    .unwrap();
    let ids = |conn: &Connection| -> (i64, i64) {
        conn.query_row(
            "SELECT b.id, b.replaced_by FROM bookings b WHERE b.replaced_by IS NOT NULL",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    };
    let (gave_way, twin) = ids(conn);
    conn.execute(
        "UPDATE bookings SET replaced_by = CASE id WHEN ?1 THEN NULL ELSE ?1 END WHERE id IN (?1, ?2)",
        params![gave_way, twin],
    )
    .unwrap();
    assert_eq!(overlap::join_all(conn).unwrap(), 2);
    assert_eq!(ids(conn), (gave_way, twin));
}

/// An invented statement of layout A of the same account as `sample`, on one page.
fn pdf(number: &str, opening: &str, bookings: &[[&str; 3]], closing: &str) -> Vec<Line> {
    let mut texts: Vec<(f64, String)> = vec![
        (125.0, "Beispielbank eG".into()),
        (336.0, format!("Kontoauszug Nr. {number}")),
        (
            336.0,
            "IBAN: DE89 3704 0044 0532 0130 00 BIC: MUSTDEXXXXX".into(),
        ),
        (40.0, "Bu-Tag Wert Vorgang".into()),
        (234.0, format!("alter Kontostand vom {opening}")),
    ];
    for [head, other, purpose] in bookings {
        texts.push((40.0, (*head).into()));
        texts.push((116.0, (*other).into()));
        if !purpose.is_empty() {
            texts.push((116.0, (*purpose).into()));
        }
    }
    texts.push((234.0, format!("neuer Kontostand vom {closing}")));
    texts
        .iter()
        .enumerate()
        .map(|(index, (left, text))| line(1, *left, text, index))
        .collect()
}

/// A statement the bank made on demand from 15 January to 15 February, over days of `sample`.
fn on_demand() -> Vec<Line> {
    pdf(
        "2/2026",
        "14.01.2026 70,00 H",
        &[
            [
                "15.01. 15.01. Lohn/Gehalt 1.000,00 H",
                "Beispiel Arbeitgeber GmbH",
                "",
            ],
            [
                "20.01. 20.01. Überweisungsauftrag 1.120,50 S",
                "Muster Vermietung",
                "Miete Januar",
            ],
            [
                "02.02. 02.02. Basislastschrift 30,00 S",
                "Testhaus Energie AG",
                "Abschlag Februar",
            ],
        ],
        "15.02.2026 80,50 S",
    )
}

#[test]
fn two_pdf_statements_that_overlap_count_each_booking_once_the_newer_first() {
    let (_dir, ready, documents) = archive_with(&["pdf", "pdf", "pdf"]);
    let conn = ready.connection();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'invoice', 'a.pdf', 1, 'dialog', 'x')",
        params![format!("{:064x}", 99)],
    )
    .unwrap();
    let invoice = conn.last_insert_rowid();
    store(conn, documents[0], &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    let rent = |conn: &Connection| -> i64 {
        conn.query_row(
            "SELECT id FROM bookings WHERE amount_cents = -112050 AND replaced_by IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap()
    };
    let first_rent = rent(conn);
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -112050, 'link.owner:1', '{}', 'x')",
        params![invoice, first_rent],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO corrections (kind, booking_id, made_at) VALUES ('booking-category', ?1, 'x')",
        [first_rent],
    )
    .unwrap();

    store(conn, documents[1], &on_demand(), crate::testing::t0())
        .unwrap()
        .unwrap();
    assert_eq!(
        counting(conn),
        (4, 2),
        "31 December of the first, the three of the second"
    );
    let second_rent = rent(conn);
    assert_ne!(second_rent, first_rent, "the newer statement's rent counts");
    let hanging = |conn: &Connection| -> (i64, i64) {
        conn.query_row(
            "SELECT (SELECT booking_id FROM links), (SELECT booking_id FROM corrections)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    };
    assert_eq!(
        hanging(conn),
        (second_rent, second_rent),
        "the link and the owner's category go with it"
    );
    let account: i64 = conn
        .query_row("SELECT account_id FROM statements LIMIT 1", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(
        crate::accounts::findings(conn, account).unwrap(),
        [],
        "each statement holds against the bank"
    );
    assert_eq!(
        crate::accounts::balance_on(conn, account, date(2026, 2, 15)).unwrap(),
        Some(Cents::new(-8_050))
    );

    // The next statement of the run starts where the on-demand one ended and shares no day with
    // it, also not a booking the bank dated with that day.
    store(
        conn,
        documents[2],
        &pdf(
            "3/2026",
            "15.02.2026 80,50 S",
            &[[
                "15.02. 15.02. Basislastschrift 30,00 S",
                "Testhaus Energie AG",
                "Abschlag Februar",
            ]],
            "28.02.2026 110,50 S",
        ),
        crate::testing::t0(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(counting(conn), (5, 2), "nothing more gave way");

    forget(conn, documents[1]).unwrap();
    assert_eq!(
        counting(conn),
        (4, 0),
        "without the newer statement the first one's bookings count again"
    );
    assert_eq!(
        hanging(conn),
        (first_rent, first_rent),
        "and what hung on them comes back"
    );
    let broken: i64 = conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
}

#[test]
fn a_statement_read_again_with_changed_bookings_keeps_the_owners_decisions() {
    let (_dir, ready, documents) = archive_with(&["pdf"]);
    let conn = ready.connection();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'invoice', 'a.pdf', 1, 'dialog', 'x')",
        params![format!("{:064x}", 98)],
    )
    .unwrap();
    let invoice = conn.last_insert_rowid();
    store(conn, documents[0], &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    let rent = |conn: &Connection| -> i64 {
        conn.query_row(
            "SELECT id FROM bookings WHERE amount_cents = -112050",
            [],
            |row| row.get(0),
        )
        .unwrap()
    };
    let before = rent(conn);
    let salary: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE amount_cents = 100000",
            [],
            |row| row.get(0),
        )
        .unwrap();
    // The owner's decisions on the rent: a link, a category, "Braucht keinen Beleg", a tax assignment.
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -112050, 'link.owner:1', '{}', 'x')",
        params![invoice, before],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES ('Wohnen zur Probe', 'out', 99)",
        [],
    )
    .unwrap();
    let category = conn.last_insert_rowid();
    conn.execute(
        "UPDATE bookings SET category_id = ?2, needs_no_document = 1 WHERE id = ?1",
        params![before, category],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO tax_assignments (booking_id, category, made_at) VALUES (?1, 'arbeitsmittel', 'x')",
        [before],
    )
    .unwrap();
    // And an open question that offers the salary.
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, 'x')",
        params![invoice, format!("[{salary}]")],
    )
    .unwrap();

    // A better reader reads the purpose of the rent otherwise.
    let changed: Vec<Line> = sample()
        .into_iter()
        .map(|mut line| {
            if line.text == "Miete Januar" {
                line.text = "Miete Januar 2026".into();
            }
            line
        })
        .collect();
    store(conn, documents[0], &changed, crate::testing::t0())
        .unwrap()
        .unwrap();
    let after = rent(conn);
    assert_ne!(after, before, "the rent was booked anew");
    let kept: (i64, Option<i64>, i64, i64) = conn
        .query_row(
            "SELECT (SELECT booking_id FROM links), category_id, needs_no_document, (SELECT booking_id FROM tax_assignments) FROM bookings WHERE id = ?1",
            [after],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        kept,
        (after, Some(category), 1, after),
        "the decisions went with it (#126)"
    );
    let candidates: String = conn
        .query_row("SELECT candidates FROM link_questions", [], |row| {
            row.get(0)
        })
        .unwrap();
    let salary_now: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE amount_cents = 100000",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        candidates,
        format!("[{salary_now}]"),
        "the question offers the new booking"
    );
    assert_eq!(counting(conn), (3, 0), "nothing doubled");
    let broken: i64 = conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
}

#[test]
fn a_statement_read_again_writes_its_head_anew() {
    let (_dir, ready, documents) = archive_with(&["pdf"]);
    let conn = ready.connection();
    store(conn, documents[0], &sample(), crate::testing::t0())
        .unwrap()
        .unwrap();
    // The same bookings, another number: the head follows (#126).
    let renumbered: Vec<Line> = sample()
        .into_iter()
        .map(|mut line| {
            line.text = line.text.replace("Nr. 1/2026", "Nr. 7/2026");
            line
        })
        .collect();
    store(conn, documents[0], &renumbered, crate::testing::t0())
        .unwrap()
        .unwrap();
    let number: String = conn
        .query_row("SELECT number FROM statements", [], |row| row.get(0))
        .unwrap();
    assert_eq!(number, "7/2026");
}
