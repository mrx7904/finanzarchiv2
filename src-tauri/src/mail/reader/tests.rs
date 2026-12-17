use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use super::*;
use crate::archive;
use crate::intake::{self, jobs};
use crate::testing;

fn open(dir: &Path) -> Mutex<Opened> {
    Mutex::new(archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap())
}

use crate::testing::with_connection as with;

/// Runs every open job to its end in this thread, without a model.
fn drain(archive: &Mutex<Opened>) {
    let running = AtomicBool::new(false);
    loop {
        let open = with(archive, |conn| jobs::open_jobs(conn).unwrap());
        let Some(job) = open.into_iter().next() else {
            return;
        };
        intake::process(
            archive,
            Some(testing::pdfium()),
            None,
            &job,
            &running,
            &mut |_| false,
        )
        .unwrap();
    }
}

fn mailbox(conn: &Connection) -> i64 {
    conn.execute(
        "INSERT INTO mailboxes (address, host, added_at, last_uid) VALUES ('test@example.com', 'imap.gmail.com', '2026-11-26T00:00:00Z', 40)",
        [],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn looked(hash: char, verdict: &str, kind: Option<Kind>, files: Vec<(String, Vec<u8>)>) -> Looked {
    Looked {
        hash: hash.to_string().repeat(64),
        received_at: None,
        verdict: verdict.into(),
        kind,
        files,
        paypal_code: None,
        orders: Vec::new(),
    }
}

/// Keeps the mail, hands its files to the intake as a round would, and runs the intake.
fn take(archive: &Mutex<Opened>, staging: &Path, looked: &Looked) {
    with(archive, |conn| {
        let id = conn
            .query_row("SELECT id FROM mailboxes", [], |row| row.get(0))
            .unwrap_or_else(|_| mailbox(conn));
        keep(conn, staging, id, looked, testing::t0()).unwrap();
    });
    drain(archive);
}

fn document(archive: &Mutex<Opened>, name: &str) -> (String, String, String, Option<String>) {
    with(archive, |conn| {
        conn.query_row(
            "SELECT file_type, kind, coalesce(text_state, ''), kind_signals FROM documents WHERE original_name = ?1",
            [name],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap()
    })
}

#[test]
fn the_text_of_a_mail_is_a_document_and_takes_the_kind_of_its_mail() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(dir.path());
    let staging = dir.path().join(STAGING);
    // Nothing in it that code takes for a receipt: the mail's kind decides.
    let text = crate::mail::text::mail_file(
        &[
            "Von: Beispiel Verein <info@example.com>".into(),
            "Betreff: Ihr Monat".into(),
        ],
        "Danke für Ihren Beitrag von 12,00 EUR im November.",
    );
    take(
        &archive,
        &staging,
        &looked(
            'a',
            "Übernommen als Text der Mail (laut Modell ein Zahlungsbeleg).",
            Some(Kind::Receipt),
            vec![("Ihr Monat.txt".into(), text.into_bytes())],
        ),
    );
    let (file_type, kind, state, signals) = document(&archive, "Ihr Monat.txt");
    assert_eq!(
        (file_type.as_str(), kind.as_str(), state.as_str()),
        ("mail", "receipt", "mail")
    );
    assert_eq!(signals, Some(format!("[\"{HINT_SIGNAL}\"]")));
    let lines = with(&archive, |conn| {
        let id: i64 = conn
            .query_row("SELECT id FROM documents", [], |row| row.get(0))
            .unwrap();
        crate::documents::lines_of(conn, id).unwrap()
    });
    assert_eq!(
        lines,
        [
            "Von: Beispiel Verein <info@example.com>",
            "Betreff: Ihr Monat",
            "",
            "Danke für Ihren Beitrag von 12,00 EUR im November."
        ],
        "the mark is not a line"
    );
    let listed = with(&archive, |conn| crate::documents::list(conn).unwrap());
    assert_eq!(
        listed[0].arrival.as_deref(),
        Some("Aus einem Postfach. Übernommen als Text der Mail (laut Modell ein Zahlungsbeleg).")
    );
}

#[test]
fn an_attachment_takes_the_kind_of_its_mail_only_when_it_was_the_only_file() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(dir.path());
    let staging = dir.path().join(STAGING);
    let terms = testing::pdf(&["Allgemeine Geschäftsbedingungen", "Paragraf 1 Geltung"]);
    let notice = testing::pdf(&["Ihre Unterlagen zum Vertrag"]);
    take(
        &archive,
        &staging,
        &looked(
            'b',
            "Übernommen: 2 PDF-Anhänge (laut Modell eine Rechnung).",
            Some(Kind::Invoice),
            vec![
                ("agb.pdf".into(), terms),
                ("unterlagen.pdf".into(), notice.clone()),
            ],
        ),
    );
    assert_eq!(
        document(&archive, "unterlagen.pdf").1,
        "other",
        "two files: no hint"
    );
    assert_eq!(
        document(&archive, "agb.pdf").1,
        "contract",
        "terms are a paper of the contract by their title"
    );
    let alone = testing::pdf(&["Ihre Unterlagen zum Monat"]);
    take(
        &archive,
        &staging,
        &looked(
            'c',
            "Übernommen: der PDF-Anhang (laut Modell eine Rechnung).",
            Some(Kind::Invoice),
            vec![("monat.pdf".into(), alone)],
        ),
    );
    assert_eq!(
        document(&archive, "monat.pdf").1,
        "invoice",
        "the only file"
    );
}

#[test]
fn documents_taken_before_the_hint_get_it_at_start() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(dir.path());
    let staging = dir.path().join(STAGING);
    // A row of a version that kept the kind of the mail only in the words of its verdict.
    take(
        &archive,
        &staging,
        &looked(
            'd',
            "Übernommen: der PDF-Anhang (laut Modell eine Rechnung).",
            None,
            vec![(
                "monat.pdf".into(),
                testing::pdf(&["Ihre Unterlagen zum Monat"]),
            )],
        ),
    );
    assert_eq!(document(&archive, "monat.pdf").1, "other");
    // Migration 0020 reads the kind from the verdict.
    with(&archive, |conn| {
        conn.execute(
            "UPDATE mail_messages SET kind = 'invoice' WHERE verdict LIKE '%laut Modell eine Rechnung%'",
            [],
        )
        .unwrap();
        assert_eq!(apply_hints(conn, testing::t0()).unwrap(), 1);
        assert_eq!(apply_hints(conn, testing::t0()).unwrap(), 0, "once");
    });
    drain(&archive);
    let (_, kind, _, signals) = document(&archive, "monat.pdf");
    assert_eq!(
        (kind.as_str(), signals),
        ("invoice", Some(format!("[\"{HINT_SIGNAL}\"]")))
    );
}

#[test]
fn a_mail_taken_as_a_pdf_is_forgotten_and_its_document_goes_to_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(dir.path());
    let staging = dir.path().join(STAGING);
    let made = testing::pdf(&[
        "Von: Beispiel GmbH",
        "Betreff: Ihre Rechnung",
        "Rechnungsbetrag 23,80",
    ]);
    take(
        &archive,
        &staging,
        &looked(
            'e',
            "Übernommen als PDF der Mail (laut Modell eine Rechnung).",
            Some(Kind::Invoice),
            vec![("Ihre Rechnung.pdf".into(), made)],
        ),
    );
    with(&archive, |conn| {
        let id: i64 = conn
            .query_row("SELECT id FROM mailboxes", [], |row| row.get(0))
            .unwrap();
        keep(
            conn,
            &staging,
            id,
            &looked(
                'f',
                "Übernommen als PDF der Mail (laut Modell eine Rechnung).",
                Some(Kind::Invoice),
                vec![("Noch eine.pdf".into(), testing::pdf(&["Rechnung R-9"]))],
            ),
            testing::t0(),
        )
        .unwrap();
    });
    let root = dir.path().join("Archiv");
    with(&archive, |conn| {
        assert_eq!(replace_mail_pdfs(conn, &root).unwrap(), 2);
        let left: (i64, i64, i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM documents), (SELECT count(*) FROM mail_messages),
                        (SELECT count(*) FROM intake_jobs), (SELECT last_uid FROM mailboxes)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            left,
            (0, 0, 0, 0),
            "forgotten, and read again from the start"
        );
        assert_eq!(replace_mail_pdfs(conn, &root).unwrap(), 0, "once");
    });
    let trash = dir.path().join(crate::documents::TRASH_FOLDER);
    assert_eq!(
        std::fs::read_dir(&trash).unwrap().count(),
        1,
        "the document in the trash"
    );
    assert!(
        std::fs::read_dir(&staging).map_or(true, |mut dir| dir.next().is_none()),
        "no staged file is left"
    );
}

/// A keychain that refuses the first address and holds nothing for the others.
struct Refusing;

impl crate::mail::secrets::Secrets for Refusing {
    fn set(&self, _: &str, _: &str) -> Result<(), crate::mail::secrets::SecretError> {
        Ok(())
    }
    fn get(&self, address: &str) -> Result<Option<String>, crate::mail::secrets::SecretError> {
        if address == "test@example.com" {
            Err(crate::mail::secrets::SecretError)
        } else {
            Ok(None)
        }
    }
    fn delete(&self, _: &str) -> Result<(), crate::mail::secrets::SecretError> {
        Ok(())
    }
}

#[test]
fn a_keychain_that_refuses_is_told_at_its_mailbox_and_the_round_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    with(&archive, |conn| {
        mailbox(conn);
        conn.execute(
            "INSERT INTO mailboxes (address, host, added_at, last_uid) VALUES ('zweites@example.com', 'imap.gmail.com', '2026-11-26T00:00:00Z', 0)",
            [],
        )
        .unwrap();
    });
    let intake = crate::intake::Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let reader = Reader::new(Arc::clone(&archive), intake, None, Box::new(Refusing));
    assert!(reader.round());
    let problems: Vec<(String, Option<String>)> = with(&archive, |conn| {
        conn.prepare("SELECT address, problem FROM mailboxes ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    });
    assert_eq!(
        problems[0].1.as_deref(),
        Some(MailboxError::KeychainRefused.to_string().as_str())
    );
    assert_eq!(
        problems[1].1.as_deref(),
        Some(MailboxError::NoPassword.to_string().as_str()),
        "the round went on"
    );
}

#[test]
fn a_mail_noted_as_taken_has_its_jobs_at_once() {
    // A round that breaks off after a mail was noted must not leave its files without a job:
    // the mail is known and never looked at again.
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    let mailbox = with(&archive, mailbox);
    let intake = crate::intake::Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let reader = Reader::new(Arc::clone(&archive), intake, None, Box::new(Refusing));
    let mut ledger = ArchiveLedger {
        reader: &reader,
        mailbox,
    };
    round::Ledger::note(
        &mut ledger,
        &looked(
            'a',
            "Übernommen",
            Some(Kind::Invoice),
            vec![("Rechnung.pdf".into(), b"%PDF-1.4 invented".to_vec())],
        ),
    )
    .unwrap();
    let queued: i64 = with(&archive, |conn| {
        conn.query_row(
            "SELECT count(*) FROM intake_jobs WHERE source = 'mail'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    });
    assert_eq!(queued, 1);
}

fn invoice_mail(hash: char) -> Looked {
    looked(
        hash,
        "Übernommen",
        Some(Kind::Invoice),
        vec![("Rechnung.pdf".into(), b"%PDF-1.4 invented".to_vec())],
    )
}

fn reader_of(archive: &Arc<Mutex<Opened>>) -> Arc<Reader> {
    let intake = crate::intake::Intake::new(Arc::clone(archive), Box::new(|| {}));
    Reader::new(Arc::clone(archive), intake, None, Box::new(Refusing))
}

#[test]
fn a_mail_whose_file_cannot_be_staged_stays_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    let mailbox = with(&archive, mailbox);
    std::fs::write(dir.path().join(STAGING), b"kein Ordner").unwrap();
    let reader = reader_of(&archive);
    let mut ledger = ArchiveLedger {
        reader: &reader,
        mailbox,
    };
    let mail = invoice_mail('b');

    assert!(round::Ledger::note(&mut ledger, &mail).is_err());
    assert!(!with(&archive, |conn| is_known(conn, &mail.hash).unwrap()));
}

#[test]
fn a_mail_whose_files_the_intake_refuses_stays_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    let mailbox = with(&archive, mailbox);
    with(&archive, |conn| {
        conn.execute_batch(
            "CREATE TRIGGER refused BEFORE INSERT ON intake_jobs BEGIN SELECT RAISE(ABORT, 'voll'); END;",
        )
        .unwrap()
    });
    let reader = reader_of(&archive);
    let mut ledger = ArchiveLedger {
        reader: &reader,
        mailbox,
    };
    let mail = invoice_mail('c');

    assert!(round::Ledger::note(&mut ledger, &mail).is_err());
    assert!(!with(&archive, |conn| is_known(conn, &mail.hash).unwrap()));
}

#[test]
fn an_archive_that_does_not_answer_knows_no_mail_and_keeps_none() {
    let archive = Arc::new(Mutex::new(Opened::Closed));
    let reader = reader_of(&archive);
    let mut ledger = ArchiveLedger {
        reader: &reader,
        mailbox: 1,
    };
    let mail = invoice_mail('d');

    assert!(round::Ledger::known(&ledger, &mail.hash).is_err());
    assert!(round::Ledger::note(&mut ledger, &mail).is_err());
}

#[test]
fn a_mail_pdf_that_cannot_be_forgotten_keeps_its_document_and_its_mail() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(dir.path());
    let staging = dir.path().join(STAGING);
    take(
        &archive,
        &staging,
        &looked(
            'g',
            "Übernommen als PDF der Mail (laut Modell eine Rechnung).",
            Some(Kind::Invoice),
            vec![("Rechnung.pdf".into(), testing::pdf(&["Rechnung R-8"]))],
        ),
    );
    let root = dir.path().join("Archiv");
    with(&archive, |conn| {
        conn.execute_batch(
            "CREATE TRIGGER kept BEFORE DELETE ON mail_messages BEGIN SELECT RAISE(ABORT, 'belegt'); END;",
        )
        .unwrap();

        assert!(replace_mail_pdfs(conn, &root).is_err());
        let left: (i64, i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM documents), (SELECT count(*) FROM mail_messages), (SELECT last_uid FROM mailboxes)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(left, (1, 1, 40), "nothing of the mail went");
    });
}

#[test]
fn an_archive_that_does_not_answer_says_neither_paid_nor_read() {
    let archive = Arc::new(Mutex::new(Opened::Closed));
    let reader = reader_of(&archive);
    let ledger = ArchiveLedger {
        reader: &reader,
        mailbox: 1,
    };

    assert!(round::Ledger::paid_before(&ledger, "1AB23456CD7890123").is_err());
    assert!(round::Ledger::orders_read(&ledger, &"e".repeat(64)).is_err());
}

#[test]
fn a_staging_folder_the_round_cannot_tidy_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    std::fs::create_dir_all(dir.path().join(STAGING).join("0123456789abcdef")).unwrap();
    with(&archive, |conn| {
        conn.execute_batch("ALTER TABLE intake_jobs RENAME TO intake_jobs_gone")
            .unwrap()
    });
    crate::log::told::taken();

    assert!(reader_of(&archive).round());
    assert!(crate::log::told::taken().contains(&"Mail-Eingang ließ sich nicht aufräumen"));
}

#[test]
fn mailboxes_the_round_cannot_list_are_told() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    with(&archive, |conn| {
        conn.execute_batch("ALTER TABLE mailboxes RENAME TO mailboxes_gone")
            .unwrap()
    });
    crate::log::told::taken();

    assert!(reader_of(&archive).round());
    assert!(crate::log::told::taken().contains(&"Die Postfächer ließen sich nicht lesen"));
}

#[test]
fn the_state_of_a_mailbox_that_cannot_be_written_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(dir.path()));
    with(&archive, |conn| {
        mailbox(conn);
        conn.execute_batch(
            "CREATE TRIGGER refused BEFORE UPDATE ON mailboxes BEGIN SELECT RAISE(ABORT, 'voll'); END;",
        )
        .unwrap()
    });
    crate::log::told::taken();

    assert!(reader_of(&archive).round());
    assert!(
        crate::log::told::taken().contains(&"Der Stand eines Postfachs ließ sich nicht schreiben")
    );
}

#[test]
fn a_first_round_reaches_back_from_the_owners_day_not_the_day_of_utc() {
    // Half past midnight on the 15th in a zone an hour ahead of UTC is still the 14th in UTC.
    let now: Timestamp = "2026-12-14T23:30:00Z".parse().unwrap();
    let ahead = jiff::tz::TimeZone::fixed(jiff::tz::offset(1));

    assert_eq!(since_at(now, &ahead), jiff::civil::date(2025, 12, 15));
}

#[test]
fn a_kept_mail_is_a_change_of_its_rule() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(dir.path());
    let staging = dir.path().join(STAGING);
    with(&archive, |conn| {
        let id = mailbox(conn);
        keep(
            conn,
            &staging,
            id,
            &looked('g', "Nicht übernommen: keine Rechnung.", None, Vec::new()),
            testing::t0(),
        )
        .unwrap();
        let ruled: i64 = conn
            .query_row(
                "SELECT count(*) FROM changes WHERE actor = 'rule' AND rule = 'mail.kept' AND action = 'mail.kept'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(ruled, 1);
    });
}
