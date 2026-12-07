use std::sync::Arc;
use std::time::{Duration, Instant};

use super::tests::{PANICS, count, files, open};
use super::*;
use crate::archive;
use crate::testing;

const ENDED: &str =
    "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting', 'failed')";

fn ready_archive(dir: &std::path::Path) -> Arc<Mutex<Opened>> {
    Arc::new(open(&dir.join(archive::FILE_NAME)))
}

fn with_connection(archive: &Mutex<Opened>, run: impl FnOnce(&rusqlite::Connection)) {
    let guard = archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        panic!("not ready")
    };
    run(ready.connection());
}

#[test]
fn a_job_that_panics_ends_at_once_without_the_rest_of_a_refused_write() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready_archive(dir.path());
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    intake.set_rest(Duration::from_secs(30));
    let source = tempfile::tempdir().unwrap();
    let broken = source.path().join(PANICS);
    let mut png = testing::PNG.to_vec();
    png.extend_from_slice(b"bricht ab, der Arbeiter ruht nicht");
    std::fs::write(&broken, png).unwrap();
    let mut paths = vec![broken];
    paths.extend(files(source.path(), 1));
    intake.enqueue(&paths, Source::Dialog).unwrap();
    intake.start(1, Some(testing::pdfium()));
    let deadline = Instant::now() + Duration::from_secs(10);
    while count(&archive, ENDED) < 2 {
        assert!(
            Instant::now() < deadline,
            "the worker rested after the panic as after a refused write"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_job_another_worker_ended_after_the_list_was_read_is_not_run_again() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready_archive(dir.path());
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let source = tempfile::tempdir().unwrap();
    intake
        .enqueue(&files(source.path(), 1), Source::Dialog)
        .unwrap();
    let read_before = intake
        .with_archive(|ready| jobs::open_jobs(ready.connection()))
        .unwrap()
        .unwrap();
    let job = intake.claim().unwrap();
    intake.run(&job, Some(testing::pdfium()));
    assert_eq!(intake.claim_of(read_before), None);
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting') AND known = 0"
        ),
        1,
        "the job is not stored a second time as known"
    );
}

#[test]
fn a_number_of_workers_the_owner_cannot_set_is_the_default() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready_archive(dir.path());
    with_connection(&archive, |conn| {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, '8')",
            [jobs::WORKERS_SETTING],
        )
        .unwrap();
        assert_eq!(jobs::workers(conn).unwrap(), jobs::DEFAULT_WORKERS);
    });
}

#[test]
fn workers_that_cannot_be_read_are_an_error_and_no_default() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready_archive(dir.path());
    with_connection(&archive, |conn| {
        conn.execute_batch("DROP TABLE settings").unwrap();
        assert!(jobs::workers(conn).is_err());
    });
}
