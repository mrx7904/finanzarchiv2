use super::*;
use crate::archive::{self, Opened};
use crate::testing;

struct Fixture {
    _dir: tempfile::TempDir,
    archive: archive::Archive,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let Opened::Ready(archive) = archive::open(&path, testing::t0()).unwrap() else {
        panic!("archive not ready")
    };
    let root = archive_root(&path);
    Fixture {
        _dir: dir,
        archive,
        root,
    }
}

fn import(fixture: &Fixture, bytes: &[u8], name: &str) -> Outcome {
    import_bytes(
        fixture.archive.connection(),
        &fixture.root,
        Some(testing::pdfium()),
        bytes,
        name,
        Source::Dialog,
        testing::t0(),
    )
}

#[test]
fn documents_read_before_the_kind_existed_get_it_once() {
    let fixture = fixture();
    let conn = fixture.archive.connection();
    let Outcome::Added { id } = import(
        &fixture,
        &testing::pdf(&["Rechnungsnummer 1", "Umsatzsteuer 1,00"]),
        "r.pdf",
    ) else {
        panic!("not added")
    };
    let read = crate::pages::read(
        testing::pdfium(),
        &testing::pdf(&["Rechnungsnummer 1", "Umsatzsteuer 1,00"]),
    )
    .unwrap();
    save_pages(conn, id, &read, "text").unwrap();
    assert_eq!(classify_missing(conn).unwrap(), 1);
    let kind: String = conn
        .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kind, "invoice");
    assert_eq!(
        classify_missing(conn).unwrap(),
        0,
        "a second start classifies nothing again"
    );
}

#[test]
fn detects_the_type_from_the_bytes() {
    assert_eq!(
        FileType::detect(&testing::pdf(&["Rechnung"])),
        Some(FileType::Pdf)
    );
    assert_eq!(FileType::detect(testing::PNG), Some(FileType::Png));
    assert_eq!(
        FileType::detect(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
        Some(FileType::Jpeg)
    );
    assert_eq!(
        FileType::detect(b"RIFF\x24\0\0\0WEBPVP8 "),
        Some(FileType::Webp)
    );
    assert_eq!(FileType::detect(b"Hallo"), None);
}

#[test]
fn stores_the_bytes_unchanged_under_their_hash() {
    let fixture = fixture();
    let bytes = testing::pdf(&["Rechnung 2026-001", "Summe 49,99 EUR"]);
    let Outcome::Added { id } = import(&fixture, &bytes, "rechnung.pdf") else {
        panic!("not added")
    };
    let sha256 = hex(&Sha256::digest(&bytes));
    let stored = stored_path(&fixture.root, &sha256, FileType::Pdf);
    assert_eq!(
        stored
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap(),
        &sha256[..2]
    );
    assert_eq!(hex(&Sha256::digest(fs::read(&stored).unwrap())), sha256);
    let listed = list(fixture.archive.connection()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id);
    assert_eq!(listed[0].name, "rechnung.pdf");
    assert_eq!(listed[0].kind, "unknown");
    assert_eq!(listed[0].pages, Some(1));
}

#[test]
fn the_same_file_twice_is_stored_once() {
    let fixture = fixture();
    let bytes = testing::pdf(&["Gehaltsabrechnung"]);
    let Outcome::Added { id } = import(&fixture, &bytes, "a.pdf") else {
        panic!("not added")
    };
    assert_eq!(import(&fixture, &bytes, "kopie.pdf"), Outcome::Known { id });
    assert_eq!(list(fixture.archive.connection()).unwrap().len(), 1);
}

#[test]
fn refuses_empty_unknown_damaged_and_protected_files() {
    let fixture = fixture();
    assert_eq!(
        import(&fixture, b"", "leer.pdf"),
        Outcome::Refused(Refusal::Empty)
    );
    assert_eq!(
        import(&fixture, b"nur Text", "notiz.txt"),
        Outcome::Refused(Refusal::UnknownType)
    );
    let whole = testing::pdf(&["Rechnung"]);
    let damaged = &whole[..whole.len() / 3];
    assert_eq!(
        import(&fixture, damaged, "kaputt.pdf"),
        Outcome::Refused(Refusal::Damaged)
    );
    let protected = testing::protected_pdf(&["Geheim"], "passwort");
    assert_eq!(
        import(&fixture, &protected, "geschuetzt.pdf"),
        Outcome::Refused(Refusal::PasswordProtected)
    );
    assert!(list(fixture.archive.connection()).unwrap().is_empty());
    assert!(
        !fixture.root.exists(),
        "a refused file leaves nothing in the archive folder"
    );
}

#[test]
fn a_pdf_cannot_be_taken_without_the_engine() {
    let fixture = fixture();
    let outcome = import_bytes(
        fixture.archive.connection(),
        &fixture.root,
        None,
        &testing::pdf(&["Rechnung"]),
        "r.pdf",
        Source::Drop,
        testing::t0(),
    );
    assert_eq!(outcome, Outcome::Refused(Refusal::PdfEngineMissing));
}

#[test]
fn a_folder_is_walked_through_and_system_files_are_left_out() {
    let fixture = fixture();
    let source = tempfile::tempdir().unwrap();
    let nested = source.path().join("2026").join("März");
    fs::create_dir_all(&nested).unwrap();
    fs::write(source.path().join("a.pdf"), testing::pdf(&["A"])).unwrap();
    fs::write(nested.join("b.png"), testing::PNG).unwrap();
    fs::write(nested.join("notiz.txt"), b"Notiz").unwrap();
    fs::write(nested.join(".DS_Store"), b"x").unwrap();
    let results = import_paths(
        fixture.archive.connection(),
        &fixture.root,
        Some(testing::pdfium()),
        &[source.path().to_path_buf()],
        Source::Drop,
        testing::t0(),
    );
    let names: Vec<&str> = results.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["b.png", "notiz.txt", "a.pdf"]);
    let added = results
        .iter()
        .filter(|r| matches!(r.outcome, Outcome::Added { .. }))
        .count();
    let refused = results
        .iter()
        .filter(|r| r.outcome == Outcome::Refused(Refusal::UnknownType))
        .count();
    assert_eq!((added, refused), (2, 1));
}

#[test]
fn the_kind_the_owner_chose_stays() {
    let fixture = fixture();
    let conn = fixture.archive.connection();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 3), 'pdf', 'unknown', 'a.pdf', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    set_kind(conn, id, crate::kinds::Kind::Invoice, &["owner"]).unwrap();
    // A reader, the image model or a mail's hint tells another kind.
    set_kind(conn, id, crate::kinds::Kind::Other, &["image"]).unwrap();
    set_kind(conn, id, crate::kinds::Kind::Receipt, &["mail:model"]).unwrap();
    let kind: String = conn
        .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kind, "invoice");
    set_kind(conn, id, crate::kinds::Kind::Payslip, &["owner"]).unwrap();
    let kind: String = conn
        .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kind, "payslip", "the owner changes it");
}

#[test]
fn a_document_of_a_type_this_version_does_not_know_is_an_error_and_not_missing() {
    let fixture = fixture();
    let conn = fixture.archive.connection();
    let Outcome::Added { id } = import(&fixture, testing::PNG, "bild.png") else {
        panic!("not added")
    };
    conn.execute_batch("PRAGMA ignore_check_constraints = ON")
        .unwrap();
    conn.execute(
        "UPDATE documents SET file_type = 'heic' WHERE id = ?1",
        [id],
    )
    .unwrap();

    assert!(stored_of(conn, &fixture.root, id).is_err());
    assert_eq!(stored_of(conn, &fixture.root, id + 1).unwrap(), None);
}

#[test]
fn the_type_of_a_file_crosses_the_border_as_the_code_it_is_stored_as() {
    for (file_type, code) in FileType::ALL
        .into_iter()
        .zip(["pdf", "png", "jpeg", "webp", "csv", "mail"])
    {
        assert_eq!(file_type.code(), code);
        assert_eq!(serde_json::to_value(file_type).unwrap(), code);
        assert_eq!(FileType::from_code(code), Some(file_type));
    }
}

#[test]
fn a_type_of_a_file_this_version_does_not_know_is_none() {
    assert_eq!(FileType::from_code("tiff"), None);
}
