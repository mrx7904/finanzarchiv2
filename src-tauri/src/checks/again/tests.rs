use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use super::*;
use crate::archive::{self, Opened};
use crate::documents::Source;
use crate::intake::jobs;
use crate::testing::{self, with_ready};

/// Runs every open job to its end in this thread, without a model.
fn run_the_intake(archive: &Mutex<Opened>) {
    let paused = AtomicBool::new(false);
    while let Some(job) = with_ready(archive, |ready| {
        jobs::open_jobs(ready.connection())
            .unwrap()
            .into_iter()
            .next()
    }) {
        crate::intake::process(
            archive,
            Some(testing::pdfium()),
            None,
            &job,
            &paused,
            &mut |_| false,
        )
        .unwrap();
    }
}

/// The stage of the newest job and the state of its document.
fn last_job(archive: &Mutex<Opened>) -> (String, String) {
    with_ready(archive, |ready| {
        ready
            .connection()
            .query_row(
                "SELECT j.stage, d.state FROM intake_jobs j JOIN documents d ON d.id = j.document_id ORDER BY j.id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    })
}

#[test]
fn a_document_put_back_at_the_stage_read_is_checked_without_the_path_of_its_job() {
    let dir = tempfile::tempdir().unwrap();
    let opened = archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap();
    let archive = Mutex::new(opened);
    let source = tempfile::tempdir().unwrap();
    let file = source.path().join("rechnung.pdf");
    let lines = ["Rechnung von Beispiel Werkstatt", "Rechnungsbetrag 11,90"];
    std::fs::write(&file, testing::pdf(&lines)).unwrap();
    with_ready(&archive, |ready| {
        jobs::enqueue(ready.connection(), &[file], Source::Dialog, testing::t0()).unwrap();
    });
    run_the_intake(&archive);
    let first = last_job(&archive);
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        conn.execute("UPDATE documents SET state = 'open'", [])
            .unwrap();
        let root = crate::documents::archive_root(ready.path());
        assert_eq!(requeue_unchecked(conn, &root, testing::t0()).unwrap(), 1);
        let emptied = conn
            .execute("UPDATE intake_jobs SET path = '' WHERE stage = 'read'", [])
            .unwrap();
        assert_eq!(emptied, 1, "the job of a document whose file is not known");
    });

    run_the_intake(&archive);
    assert_eq!(last_job(&archive), first);
}

#[test]
fn a_job_for_a_document_that_is_gone_is_refused_by_its_foreign_key() {
    let (_dir, ready) = testing::ready_archive();
    let written = ready.connection().execute(
        "INSERT INTO intake_jobs (source, path, name, stage, document_id, known, created_at, updated_at) VALUES ('dialog', '', 'weg.pdf', 'read', 4711, 1, ?1, ?1)",
        [testing::t0().to_string()],
    );
    assert!(written.is_err(), "{written:?}");
}
