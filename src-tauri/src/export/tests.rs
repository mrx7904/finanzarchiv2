use rusqlite::params;
use sha2::{Digest, Sha256};

use super::*;
use crate::archive::{self, Opened};
use crate::documents::FileType;
use crate::taxes::Assignment;
use crate::testing;

fn ready(dir: &Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// A filed invoice with its original stored under the archive folder.
fn invoice(
    conn: &Connection,
    root: &Path,
    number: u8,
    sender: &str,
    gross: i64,
    date: &str,
) -> i64 {
    let sha = format!("{number:064x}");
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'invoice', ?2, ?3, 1, 'dialog', '2026-03-01T08:00:00Z', 'filed')",
        params![sha, format!("r{number}.pdf"), format!("Rechnung {sender}")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in [
        ("gross", gross.to_string()),
        ("invoice_date", date.to_owned()),
        ("sender", sender.to_owned()),
    ] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    let path = crate::documents::stored_path(root, &sha, FileType::Pdf);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, format!("%PDF-1.7 Rechnung {number}")).unwrap();
    id
}

fn assignment(category: &str, share: i64, refunded: i64) -> Assignment {
    Assignment {
        category: category.to_owned(),
        share_percent: share,
        refunded_cents: refunded,
        labour_cents: None,
    }
}

/// Every row of every table, hashed: the content of the database, whatever its file does.
fn content(conn: &Connection) -> String {
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let mut hasher = Sha256::new();
    for table in tables {
        let mut statement = conn.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let columns = statement.column_count();
        let mut rows = statement.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for at in 0..columns {
                let value: rusqlite::types::Value = row.get(at).unwrap();
                hasher.update(format!("{table}:{value:?};").as_bytes());
            }
        }
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Reads a table back as Excel would: the byte order mark, semicolons, quotes, CRLF.
fn read_back(path: &Path) -> Vec<Vec<String>> {
    let bytes = fs::read(path).unwrap();
    assert!(
        bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
        "UTF-8 with its mark"
    );
    let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    assert!(text.ends_with("\r\n"));
    let mut lines = Vec::new();
    let mut line = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (';', false) => line.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                line.push(std::mem::take(&mut field));
                lines.push(std::mem::take(&mut line));
            }
            (c, _) => field.push(c),
        }
    }
    lines
}

fn cents(text: &str) -> i64 {
    crate::money::Cents::parse_de(text).unwrap().value()
}

#[test]
fn a_tax_year_goes_out_as_a_table_with_the_sums_of_the_view_and_every_file() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = crate::documents::archive_root(ready.path());
    let laptop = invoice(
        conn,
        &root,
        1,
        "Beispiel Technik GmbH",
        89_999,
        "2026-02-10",
    );
    let course = invoice(
        conn,
        &root,
        2,
        "Akademie Müller; Söhne",
        300_000,
        "2026-01-08",
    );
    let books = invoice(
        conn,
        &root,
        3,
        "Beispiel Verlag \"Lesen\"",
        4_590,
        "2026-05-02",
    );
    for (id, assignment) in [
        (laptop, assignment("arbeitsmittel", 60, 0)),
        (course, assignment("fortbildung", 100, 200_000)),
        (books, assignment("arbeitsmittel", 100, 0)),
    ] {
        crate::taxes::assign(conn, On::Document(id), &assignment, testing::t0()).unwrap();
    }
    let before = content(conn);

    let target = dir.path().join("Export");
    let written = tax_year(conn, &root, 2026, &empty_only(&target)).unwrap();
    assert_eq!(content(conn), before, "the archive is unchanged");
    assert_eq!((written.rows, written.files), (3, 3));
    for id in [laptop, course, books] {
        let (source, _) = crate::documents::stored_of(conn, &root, id)
            .unwrap()
            .unwrap();
        assert!(source.exists(), "an original is copied, never moved");
    }

    let lines = read_back(&written.table);
    assert_eq!(
        lines[0],
        ["Keine Steuerberatung, bitte alles selbst prüfen."]
    );
    assert_eq!(lines[1][0], "Abschnitt");
    let view = crate::taxes::year(conn, 2026).unwrap();
    for section in &view.sections {
        let sum = lines
            .iter()
            .find(|line| line[0] == format!("Summe {}", section.category.label))
            .unwrap();
        assert_eq!(
            cents(&sum[5]),
            section.counted,
            "{}",
            section.category.label
        );
        let entries: i64 = lines
            .iter()
            .filter(|line| line.len() == 8 && line[0] == section.category.label)
            .map(|line| cents(&line[5]))
            .sum();
        assert_eq!(entries, section.counted);
    }
    let total = lines
        .iter()
        .find(|line| line[0] == "Werbungskosten zusammen")
        .unwrap();
    assert_eq!(cents(&total[5]), view.werbungskosten);
    assert!(
        lines
            .iter()
            .filter(|line| line.len() == 8)
            .any(|line| line[3] == "Akademie Müller; Söhne")
    );
    assert!(
        lines
            .iter()
            .filter(|line| line.len() == 8)
            .any(|line| line[3] == "Beispiel Verlag \"Lesen\"")
    );
    assert!(
        lines
            .iter()
            .filter(|line| line.len() == 8)
            .any(|line| line[2] == "10.02.2026" && line[4] == "899,99" && line[5] == "539,99")
    );
    for line in lines
        .iter()
        .filter(|line| line.len() == 8 && line[0] != "Abschnitt")
    {
        assert!(target.join(&line[7]).exists(), "{}", line[7]);
        assert!(line[7].starts_with(&line[0]));
    }

    assert!(matches!(
        tax_year(conn, &root, 2026, &empty_only(&target)),
        Err(ExportError::NotEmpty)
    ));
    let again = tax_year(conn, &root, 2026, &anyway(&target)).unwrap();
    assert_eq!(again.files, 3);
    assert_eq!(content(conn), before);
}

#[test]
fn a_list_goes_out_with_its_columns_and_german_amounts() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = crate::documents::archive_root(ready.path());
    let first = invoice(conn, &root, 1, "Beispiel Markt", 123_456, "2026-03-02");
    let second = invoice(conn, &root, 2, "Bäckerei Muster", 320, "2026-03-04");
    let path = dir.path().join("Dokumente.csv");
    let written = documents(conn, &[second, first], &path).unwrap();
    assert_eq!(written.rows, 2);
    let lines = read_back(&path);
    assert_eq!(lines[0][0], "Name");
    assert_eq!(lines[1][3], "Bäckerei Muster");
    assert_eq!(lines[1][5], "3,20");
    assert_eq!(lines[2][5], "1234,56");
    assert_eq!(lines[2][2], "02.03.2026");

    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-05', -123456, 'Lastschrift', 'Beispiel Markt', 'Einkauf; Filiale 12')",
        [account],
    )
    .unwrap();
    let booking = conn.last_insert_rowid();
    let path = dir.path().join("Umsätze.csv");
    bookings(conn, &[booking], &path).unwrap();
    let lines = read_back(&path);
    assert_eq!(lines[1][0], "05.03.2026");
    assert_eq!(lines[1][4], "Einkauf; Filiale 12");
    assert_eq!(lines[1][6], "-1234,56");
}

#[test]
fn amounts_and_days_are_written_as_a_german_table_reads_them() {
    assert_eq!(amount(0), "0,00");
    assert_eq!(amount(-5), "-0,05");
    assert_eq!(amount(259_440), "2594,40");
    assert_eq!(day("2026-12-31"), "31.12.2026");
    assert_eq!(day("2026-03-01T08:00:00Z"), "01.03.2026");
    assert_eq!(safe("Rechnung: A/B?"), "Rechnung_ A_B_");
}

#[test]
fn a_document_with_its_sender_is_written_without_asking_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = crate::documents::archive_root(ready.path());
    let bill = invoice(conn, &root, 1, "Beispiel Verlag", 4_990, "2026-02-10");
    crate::taxes::assign(
        conn,
        crate::taxes::On::Document(bill),
        &assignment("fachliteratur", 100, 0),
        testing::t0(),
    )
    .unwrap();
    // The row of the document is gone, so its name cannot be asked; its values and its sender stay.
    conn.execute_batch(&format!(
        "PRAGMA foreign_keys = OFF; DELETE FROM documents WHERE id = {bill}; PRAGMA foreign_keys = ON;"
    ))
    .unwrap();
    let target = dir.path().join("Steuern");
    let written = tax_year(conn, &root, 2026, &empty_only(&target)).unwrap();
    assert_eq!(written.rows, 1);
}

#[test]
fn a_second_export_into_its_folder_numbers_the_new_copies_and_keeps_the_first_as_decided() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let root = crate::documents::archive_root(ready.path());
    let bill = invoice(conn, &root, 1, "Beispiel Verlag", 4_990, "2026-02-10");
    crate::taxes::assign(
        conn,
        crate::taxes::On::Document(bill),
        &assignment("fachliteratur", 100, 0),
        testing::t0(),
    )
    .unwrap();
    let target = dir.path().join("Steuern");
    tax_year(conn, &root, 2026, &empty_only(&target)).unwrap();
    let again = tax_year(conn, &root, 2026, &anyway(&target)).unwrap();
    let section = target.join("Fachliteratur");
    let mut copies: Vec<String> = fs::read_dir(&section)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    copies.sort();
    assert_eq!(
        copies,
        [
            "Rechnung Beispiel Verlag (2).pdf",
            "Rechnung Beispiel Verlag.pdf"
        ]
    );
    let lines = read_back(&again.table);
    assert!(
        lines
            .iter()
            .any(|line| line.len() == 8 && line[7].ends_with("Rechnung Beispiel Verlag (2).pdf"))
    );
}

#[test]
fn a_name_windows_keeps_for_a_device_is_no_name_of_a_file() {
    for reserved in ["CON", "nul", "Com1", "LPT9", "aux.pdf", "PRN "] {
        let named = safe(reserved);
        let stem = named.split('.').next().unwrap().trim().to_uppercase();
        assert!(
            !["CON", "PRN", "AUX", "NUL", "COM1", "LPT9"].contains(&stem.as_str()),
            "{reserved} became {named}"
        );
    }
    assert_eq!(safe("Rechnung CON"), "Rechnung CON");
    assert_eq!(safe("Console"), "Console");
}

fn empty_only(folder: &std::path::Path) -> Target {
    Target::empty_only(folder.to_owned())
}

fn anyway(folder: &std::path::Path) -> Target {
    Target::even_if_not_empty(folder.to_owned())
}
