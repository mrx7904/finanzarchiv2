use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::archive::{self, Opened};
use crate::testing;

pub(super) fn open(path: &Path) -> Mutex<Opened> {
    let opened = archive::open(path, testing::t0()).unwrap();
    assert!(matches!(opened, Opened::Ready(_)));
    Mutex::new(opened)
}

/// `count` distinct files in a folder: every tenth a PDF, the rest small PNGs.
pub(super) fn files(dir: &Path, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|index| {
            let (name, bytes) = if index % 10 == 0 {
                (
                    format!("rechnung-{index:03}.pdf"),
                    testing::pdf(&[&format!("Rechnung {index}")]),
                )
            } else {
                let mut png = testing::PNG.to_vec();
                png.extend_from_slice(format!("bild {index}").as_bytes());
                (format!("bild-{index:03}.png"), png)
            };
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

fn with_ready<T>(archive: &Mutex<Opened>, read: impl FnOnce(&rusqlite::Connection) -> T) -> T {
    // A worker of a test may panic under the lock on purpose, the lock is taken on as the app takes it on.
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        panic!("not ready")
    };
    read(ready.connection())
}

pub(super) fn count(archive: &Mutex<Opened>, sql: &str) -> i64 {
    with_ready(archive, |conn| {
        conn.query_row(sql, [], |row| row.get(0)).unwrap()
    })
}

/// Runs every open job to its end in this thread, asking `kill` at each point.
fn drain(archive: &Mutex<Opened>, kill: &mut dyn FnMut(Point) -> bool) -> Result<(), Stopped> {
    let running = AtomicBool::new(false);
    loop {
        let open = with_ready(archive, |conn| jobs::open_jobs(conn).unwrap());
        let Some(job) = open.into_iter().next() else {
            return Ok(());
        };
        process(archive, Some(testing::pdfium()), None, &job, &running, kill)?;
    }
}

#[test]
fn a_folder_becomes_one_job_per_file_without_system_files() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    std::fs::create_dir(source.path().join("unter")).unwrap();
    files(&source.path().join("unter"), 3);
    std::fs::write(source.path().join("Thumbs.db"), b"x").unwrap();
    let queued = with_ready(&archive, |conn| {
        jobs::enqueue(
            conn,
            &[source.path().to_path_buf()],
            Source::Drop,
            testing::t0(),
        )
        .unwrap()
    });
    assert_eq!(queued, 3);
    let open = with_ready(&archive, |conn| jobs::open_jobs(conn).unwrap());
    assert!(
        open.iter()
            .all(|job| job.stage == Stage::Queued && job.source == Source::Drop)
    );
}

#[test]
fn every_job_ends_filed_or_failed_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let mut paths = files(source.path(), 5);
    let copy = source.path().join("kopie.png");
    std::fs::copy(&paths[1], &copy).unwrap();
    let text = source.path().join("notiz.txt");
    std::fs::write(&text, b"Notiz").unwrap();
    paths.extend([copy, text]);
    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &paths, Source::Dialog, testing::t0()).unwrap()
    });
    drain(&archive, &mut |_| false).unwrap();

    assert_eq!(count(&archive, "SELECT count(*) FROM documents"), 5);
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting') AND known = 0"
        ),
        5
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage = 'filed' AND known = 1"
        ),
        1
    );
    let failed = with_ready(&archive, |conn| jobs::listed_failed(conn, 10).unwrap());
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].name, "notiz.txt");
    assert!(
        failed[0]
            .error
            .as_deref()
            .unwrap()
            .contains("PDF, PNG, JPEG, WebP")
    );
}

#[test]
fn the_stage_text_stores_the_lines_and_marks_scans_and_images() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let invoice = source.path().join("rechnung.pdf");
    std::fs::write(
        &invoice,
        testing::pdf(&["Rechnung Nr. 7", "Brutto 49,99 EUR"]),
    )
    .unwrap();
    let scan = source.path().join("scan.pdf");
    std::fs::write(&scan, testing::pdf_without_text()).unwrap();
    let photo = source.path().join("foto.png");
    std::fs::write(&photo, testing::PNG).unwrap();
    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &[invoice, scan, photo], Source::Dialog, testing::t0()).unwrap()
    });
    drain(&archive, &mut |_| false).unwrap();

    let state = |name: &str| -> String {
        with_ready(&archive, |conn| {
            conn.query_row(
                "SELECT text_state FROM documents WHERE original_name = ?1",
                [name],
                |row| row.get(0),
            )
            .unwrap()
        })
    };
    assert_eq!(state("rechnung.pdf"), "text");
    assert_eq!(state("scan.pdf"), "scan");
    assert_eq!(state("foto.png"), "image");
    let lines: Vec<String> = with_ready(&archive, |conn| {
        let mut statement = conn
            .prepare("SELECT l.text FROM page_lines l JOIN documents d ON d.id = l.document_id WHERE d.original_name = 'rechnung.pdf' ORDER BY l.line")
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    });
    assert_eq!(lines, ["Rechnung Nr. 7", "Brutto 49,99 EUR"]);
    assert_eq!(
        count(&archive, "SELECT count(*) FROM pages"),
        2,
        "one page each for the two PDFs, none for the image"
    );
}

#[test]
fn the_stage_classified_gives_each_document_its_kind_and_signals() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let invoice = source.path().join("rechnung.pdf");
    std::fs::write(
        &invoice,
        testing::pdf(&[
            "Rechnungsnummer R-7",
            "Umsatzsteuer 19 % 7,98 EUR",
            "Rechnungsbetrag 49,99 EUR",
        ]),
    )
    .unwrap();
    let payslip = source.path().join("gehalt.pdf");
    std::fs::write(
        &payslip,
        testing::pdf(&[
            "Verdienstabrechnung März 2026",
            "Gesamtbrutto 3.800,00",
            "Auszahlungsbetrag 2.512,10",
        ]),
    )
    .unwrap();
    let scan = source.path().join("scan.pdf");
    std::fs::write(&scan, testing::pdf_without_text()).unwrap();
    with_ready(&archive, |conn| {
        jobs::enqueue(
            conn,
            &[invoice, payslip, scan],
            Source::Dialog,
            testing::t0(),
        )
        .unwrap()
    });
    drain(&archive, &mut |_| false).unwrap();

    let row = |name: &str| -> (String, String) {
        with_ready(&archive, |conn| {
            conn.query_row(
                "SELECT kind, kind_signals FROM documents WHERE original_name = ?1",
                [name],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
        })
    };
    assert_eq!(
        row("rechnung.pdf"),
        (
            "invoice".into(),
            r#"["rechnungsnummer","rechnungsbetrag","umsatzsteuer"]"#.into()
        )
    );
    assert_eq!(row("gehalt.pdf").0, "payslip");
    assert_eq!(row("scan.pdf"), ("unknown".into(), "[]".into()));
}

#[test]
fn a_large_import_is_saved_once_the_queue_is_empty() {
    use crate::archive::snapshots::{self, AFTER_IMPORT_THRESHOLD};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let archive = open(&path);
    let source = tempfile::tempdir().unwrap();
    let threshold = usize::try_from(AFTER_IMPORT_THRESHOLD).unwrap();
    let paths = files(source.path(), threshold);
    let now = Timestamp::now();

    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &paths[..threshold - 1], Source::Drop, testing::t0()).unwrap()
    });
    drain(&archive, &mut |_| false).unwrap();
    with_ready(&archive, |conn| {
        assert_eq!(
            snapshots::after_import(conn, &path, now).unwrap(),
            None,
            "below the threshold"
        )
    });

    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &paths[threshold - 1..], Source::Drop, testing::t0()).unwrap()
    });
    drain(&archive, &mut |_| false).unwrap();
    let taken = with_ready(&archive, |conn| {
        snapshots::after_import(conn, &path, now).unwrap()
    });
    assert!(taken.is_some_and(|file| file.to_string_lossy().ends_with("-nach-import.db")));
    let later = now + jiff::SignedDuration::from_secs(5);
    with_ready(&archive, |conn| {
        assert_eq!(
            snapshots::after_import(conn, &path, later).unwrap(),
            None,
            "nothing new since"
        )
    });
    assert_eq!(snapshots::list(&path).unwrap().len(), 1);
}

#[test]
fn the_workers_save_a_large_import_by_themselves() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let archive = Arc::new(open(&path));
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 25);
    intake.start(2, Some(testing::pdfium()));
    intake.enqueue(&paths, Source::Dialog).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while crate::archive::snapshots::list(&path).unwrap().is_empty() {
        assert!(Instant::now() < deadline, "no snapshot after the import");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(count(&archive, "SELECT count(*) FROM documents"), 25);
}

#[test]
fn a_paused_job_keeps_its_stage_and_goes_on_later() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 1);
    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &paths, Source::Dialog, testing::t0()).unwrap()
    });
    let job = with_ready(&archive, |conn| jobs::open_jobs(conn).unwrap()).remove(0);
    let paused = AtomicBool::new(false);
    let stage = process(
        &archive,
        Some(testing::pdfium()),
        None,
        &job,
        &paused,
        &mut |point| {
            if point == Point::AfterCommit {
                paused.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            false
        },
    )
    .unwrap();
    assert_eq!(stage, Stage::Stored);
    let again = with_ready(&archive, |conn| jobs::open_jobs(conn).unwrap()).remove(0);
    assert_eq!(again.stage, Stage::Stored);
    paused.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        process(
            &archive,
            Some(testing::pdfium()),
            None,
            &again,
            &paused,
            &mut |_| false
        )
        .unwrap(),
        Stage::Waiting
    );
}

/// A small, seeded random source, so a failing round can be run again.
struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

#[test]
fn killed_at_random_points_and_started_again_ends_with_every_file_once() {
    const FILES: usize = 200;
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), FILES);
    for seed in [7_u64, 1_234, 99_991] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(archive::FILE_NAME);
        let first = open(&path);
        with_ready(&first, |conn| {
            jobs::enqueue(conn, &paths, Source::Drop, testing::t0()).unwrap()
        });
        drop(first);

        let mut rng = Rng(seed);
        let mut kills = 0;
        loop {
            // Every start opens the archive afresh from the disk, as the app does.
            let archive = open(&path);
            let mut budget = rng.below(120) + 1;
            let result = drain(&archive, &mut |_| {
                budget -= 1;
                budget == 0
            });
            match result {
                Ok(()) => {
                    assert_eq!(
                        count(&archive, "SELECT count(*) FROM documents"),
                        FILES as i64,
                        "seed {seed}"
                    );
                    assert_eq!(
                        count(&archive, "SELECT count(DISTINCT sha256) FROM documents"),
                        FILES as i64
                    );
                    assert_eq!(
                        count(
                            &archive,
                            "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting') AND known = 0"
                        ),
                        FILES as i64
                    );
                    let root = with_ready(&archive, |_| crate::documents::archive_root(&path));
                    let stored = walk_files(&root)
                        .into_iter()
                        .filter(|f| f.extension().is_some_and(|e| e != "part"))
                        .count();
                    assert_eq!(stored, FILES, "one file under its hash per document");
                    break;
                }
                Err(Stopped::Killed) => kills += 1,
                Err(other) => panic!("seed {seed}: {other:?}"),
            }
        }
        assert!(kills > 10, "seed {seed} was killed only {kills} times");
    }
}

fn walk_files(dir: &Path) -> Vec<PathBuf> {
    crate::documents::expand(&[dir.to_path_buf()])
}

#[test]
fn several_workers_drain_the_queue_and_report_each_change() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
    let changes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let heard = Arc::clone(&changes);
    let intake = Intake::new(
        Arc::clone(&archive),
        Box::new(move || {
            heard.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }),
    );
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 40);
    intake.start(4, Some(testing::pdfium()));
    assert_eq!(intake.enqueue(&paths, Source::Dialog).unwrap(), 40);
    let deadline = Instant::now() + Duration::from_secs(60);
    while count(
        &archive,
        "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting')",
    ) < 40
    {
        assert!(Instant::now() < deadline, "the workers did not finish");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(count(&archive, "SELECT count(*) FROM documents"), 40);
    // A worker reports after the job is filed (and after the snapshot check), so the last
    // report may come a moment after the last row.
    while changes.load(std::sync::atomic::Ordering::SeqCst) < 40 {
        assert!(
            Instant::now() < deadline,
            "the workers did not report every change"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The name of a file whose job panics.
pub(super) const PANICS: &str = "panik-im-test.png";
/// The name of a file whose job panics while it holds the archive.
pub(super) const PANICS_LOCKED: &str = "panik-unter-sperre.png";

#[test]
fn a_panic_under_the_lock_does_not_end_the_commands() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let source = tempfile::tempdir().unwrap();
    let broken = source.path().join(PANICS_LOCKED);
    let mut png = testing::PNG.to_vec();
    png.extend_from_slice(b"unter der Sperre");
    std::fs::write(&broken, png).unwrap();
    intake.start(1, Some(testing::pdfium()));
    intake.enqueue(&[broken], Source::Dialog).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while count(
        &archive,
        "SELECT count(*) FROM intake_jobs WHERE stage = 'failed'",
    ) < 1
    {
        assert!(Instant::now() < deadline, "the broken job did not fail");
        std::thread::sleep(Duration::from_millis(20));
    }
    let reading = crate::commands::Reading(Mutex::new(None));
    let summary = crate::commands::read(&reading, &archive, |conn| {
        crate::commands::documents::filed_of(conn, "")
    });
    assert!(summary.is_ok());
    let other = Arc::clone(&archive);
    let _ = std::thread::spawn(move || {
        let _held = other.lock().unwrap();
        panic!("a thread that dies under the lock");
    })
    .join();
    assert!(archive.is_poisoned());
    assert!(
        crate::commands::read(&reading, &archive, |conn| {
            crate::commands::documents::filed_of(conn, "")
        })
        .is_ok()
    );
}

#[test]
fn a_worker_rests_after_the_archive_refused_a_write() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    intake.set_rest(Duration::from_millis(300));
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 1);
    intake.enqueue(&paths, Source::Dialog).unwrap();
    with_ready(&archive, |conn| {
        conn.pragma_update(None, "query_only", "ON").unwrap()
    });
    intake.start(1, Some(testing::pdfium()));
    std::thread::sleep(Duration::from_millis(1500));
    let attempts = intake.attempts();
    assert!(attempts >= 1, "the job was tried");
    assert!(
        attempts <= 6,
        "{attempts} attempts in 1.5 s with a rest of 300 ms"
    );
}

#[test]
fn a_job_that_panics_fails_and_the_queue_goes_on_with_the_rest_once_each() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let source = tempfile::tempdir().unwrap();
    let mut paths = files(source.path(), 6);
    let broken = source.path().join(PANICS);
    let mut png = testing::PNG.to_vec();
    png.extend_from_slice(b"bricht ab");
    std::fs::write(&broken, png).unwrap();
    paths.insert(3, broken);
    intake.start(1, Some(testing::pdfium()));
    assert_eq!(intake.enqueue(&paths, Source::Dialog).unwrap(), 7);
    let deadline = Instant::now() + Duration::from_secs(60);
    while count(
        &archive,
        "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting', 'failed')",
    ) < 7
    {
        assert!(
            Instant::now() < deadline,
            "the queue stopped after the panic"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        count(&archive, "SELECT count(*) FROM documents"),
        6,
        "the rest, once each"
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage = 'failed'"
        ),
        1
    );
    let reason: String = with_ready(&archive, |conn| {
        conn.query_row(
            "SELECT error FROM intake_jobs WHERE stage = 'failed'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    });
    assert_eq!(reason, BROKEN);
    assert!(!archive.is_poisoned());
}

const CHILD_ARCHIVE: &str = "FINANZARCHIV2_KILL_TEST_ARCHIVE";

/// The worker process of `the_process_killed_at_random_moments_loses_nothing`. It does nothing
/// unless that test starts it with the path of an archive.
#[test]
#[ignore = "started as a child process by the kill test"]
fn kill_test_child() {
    let Some(path) = std::env::var_os(CHILD_ARCHIVE) else {
        return;
    };
    let archive = Arc::new(open(Path::new(&path)));
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    intake.start(2, Some(testing::pdfium()));
    while count(
        &archive,
        "SELECT count(*) FROM intake_jobs WHERE stage NOT IN ('filed', 'waiting', 'failed')",
    ) > 0
    {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A real process is killed, not a thread asked to stop: the parent starts this test binary as a
/// child that works the queue, kills it after a random moment and starts it again until the
/// queue is empty.
#[test]
fn the_process_killed_at_random_moments_loses_nothing() {
    const FILES: usize = 200;
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), FILES);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    {
        let archive = open(&path);
        with_ready(&archive, |conn| {
            jobs::enqueue(conn, &paths, Source::Drop, testing::t0()).unwrap()
        });
    }
    let mut rng = Rng(2026);
    let (mut kills, mut starts) = (0, 0);
    loop {
        starts += 1;
        assert!(starts < 200, "the queue never emptied");
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "intake::tests::kill_test_child",
                "--ignored",
                "--test-threads=1",
            ])
            .env(CHILD_ARCHIVE, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_millis(rng.below(250) + 20);
        let finished = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break Some(status);
            }
            if Instant::now() >= deadline {
                break None;
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        match finished {
            Some(status) => {
                assert!(status.success(), "the child failed");
                break;
            }
            None => {
                child.kill().unwrap();
                child.wait().unwrap();
                kills += 1;
            }
        }
    }
    let archive = open(&path);
    assert_eq!(
        count(&archive, "SELECT count(*) FROM documents"),
        FILES as i64
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting') AND known = 0"
        ),
        FILES as i64
    );
    let stored = walk_files(&crate::documents::archive_root(&path))
        .into_iter()
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension != "part")
        })
        .count();
    assert_eq!(stored, FILES);
    assert!(
        kills >= 1,
        "the child was never killed, the test proved nothing"
    );
    println!("{kills} kills, {starts} starts");
}

/// Prints how long 200 files take with one and with four workers. Run by hand:
/// `cargo test --release --lib measure_workers -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn measure_workers() {
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 200);
    for workers in [1, 2, 4] {
        let dir = tempfile::tempdir().unwrap();
        let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
        let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
        let started = Instant::now();
        intake.start(workers, Some(testing::pdfium()));
        intake.enqueue(&paths, Source::Dialog).unwrap();
        while count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage IN ('filed', 'waiting')",
        ) < 200
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        println!(
            "{workers} worker(s): 200 files in {} ms",
            started.elapsed().as_millis()
        );
    }
}

#[test]
fn an_e_invoice_is_read_from_its_xml_and_a_broken_one_falls_back() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let printed = [
        "Beispiel Stadtwerke GmbH",
        "Rechnungsnummer R-2026-0042",
        "Umsatzsteuer 19 % 234,57",
        "Rechnungsbetrag 1.469,13",
    ];
    let exact = source.path().join("e-rechnung.pdf");
    std::fs::write(
        &exact,
        testing::pdf_with_xml(&printed, "factur-x.xml", testing::E_INVOICE_XML),
    )
    .unwrap();
    let broken = source.path().join("kaputt.pdf");
    let cut = &testing::E_INVOICE_XML[..testing::E_INVOICE_XML.len() / 2];
    std::fs::write(
        &broken,
        testing::pdf_with_xml(&printed[1..], "factur-x.xml", cut),
    )
    .unwrap();
    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &[exact, broken], Source::Dialog, testing::t0()).unwrap()
    });
    drain(&archive, &mut |_| false).unwrap();

    let gross = |name: &str, reader: &str| -> Option<(String, Option<String>)> {
        with_ready(&archive, |conn| {
            conn.query_row(
                "SELECT v.value, v.element FROM field_values v JOIN documents d ON d.id = v.document_id
                 WHERE d.original_name = ?1 AND v.field = 'gross' AND v.reader LIKE ?2",
                rusqlite::params![name, format!("{reader}:%")],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok()
        })
    };
    let (value, element) = gross("e-rechnung.pdf", "e-invoice").expect("read from the XML");
    assert_eq!(value, "146913");
    assert!(element.unwrap().ends_with("/GrandTotalAmount"));
    assert!(
        gross("e-rechnung.pdf", "code").is_some(),
        "the code reader reads beside it"
    );
    assert_eq!(gross("kaputt.pdf", "e-invoice"), None);
    assert_eq!(
        gross("kaputt.pdf", "code").map(|(value, _)| value),
        Some("146913".into()),
        "a broken XML falls back to the other readers"
    );
    let check = |name: &str| -> (i64, Option<String>) {
        with_ready(&archive, |conn| {
            conn.query_row(
                "SELECT c.passed, c.detail FROM field_checks c JOIN documents d ON d.id = c.document_id
                 WHERE d.original_name = ?1 AND c.check_id = 'e-invoice:readable'",
                [name],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
        })
    };
    assert_eq!(check("e-rechnung.pdf"), (1, None));
    let (passed, detail) = check("kaputt.pdf");
    assert_eq!(passed, 0);
    assert!(detail.unwrap().contains("E-Rechnung"), "it says so");
}

#[test]
fn without_ollama_a_job_waits_with_its_reason_and_goes_on_when_it_answers() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    // Code finds the number and the gross, the sender line starts with a word code refuses.
    let file = source.path().join("rechnung.pdf");
    std::fs::write(
        &file,
        testing::pdf(&[
            "Rechnung von Beispiel Werkstatt",
            "Rechnungsnummer R-9",
            "Umsatzsteuer 19 % 1,90",
            // A weak label: a gross by code alone from it still waits for a second reader.
            "Summe 11,90",
            "Leistungsdatum 03.03.2026",
        ]),
    )
    .unwrap();
    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &[file], Source::Dialog, testing::t0()).unwrap()
    });
    let paused = AtomicBool::new(false);
    let job = || with_ready(&archive, |conn| jobs::open_jobs(conn).unwrap()).remove(0);

    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let nobody = closed.local_addr().unwrap().to_string();
    drop(closed);
    let missing =
        crate::ollama::Ollama::new(&nobody, "beispiel:1b", Duration::from_secs(10)).unwrap();
    let stage = process(
        &archive,
        Some(testing::pdfium()),
        Some(&missing),
        &job(),
        &paused,
        &mut |_| false,
    )
    .unwrap();
    assert_eq!(stage, Stage::Model);
    let (stage, error): (String, Option<String>) = with_ready(&archive, |conn| {
        conn.query_row("SELECT stage, error FROM intake_jobs", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap()
    });
    assert_eq!(stage, "model");
    assert!(
        error.unwrap().contains("Ollama antwortet nicht"),
        "a German reason"
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage = 'failed'"
        ),
        0
    );

    let answer = serde_json::json!({
        "message": { "role": "assistant", "content": serde_json::json!({
            "sender": { "printed": "Beispiel Werkstatt", "line": 1 },
            "invoice_date": { "printed": "03.03.2026", "line": 5 },
            "net": { "printed": "10,00", "line": 4 },
        }).to_string() },
        "done": true,
    })
    .to_string();
    let (address, requests) = testing::fake_server(testing::http_response("200 OK", "", &answer));
    let running =
        crate::ollama::Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let stage = process(
        &archive,
        Some(testing::pdfium()),
        Some(&running),
        &job(),
        &paused,
        &mut |_| false,
    )
    .unwrap();
    assert_eq!(stage, Stage::Waiting);
    let asked = requests.recv().unwrap();
    assert!(
        !asked.contains("invoice_number"),
        "only the fields code left empty"
    );
    let by_model = |field: &str| -> Option<String> {
        with_ready(&archive, |conn| {
            conn.query_row(
                "SELECT value FROM field_values WHERE field = ?1 AND reader = 'model:beispiel:1b'",
                [field],
                |row| row.get(0),
            )
            .ok()
        })
    };
    assert_eq!(by_model("sender").as_deref(), Some("Beispiel Werkstatt"));
    assert_eq!(by_model("invoice_date").as_deref(), Some("2026-03-03"));
    assert_eq!(by_model("net"), None, "10,00 is not in line 4");
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM field_checks WHERE check_id = 'model:source' AND field = 'net' AND passed = 0"
        ),
        1
    );
    let error: Option<String> = with_ready(&archive, |conn| {
        conn.query_row("SELECT error FROM intake_jobs", [], |row| row.get(0))
            .unwrap()
    });
    assert_eq!(error, None, "the reason is gone");
}

#[test]
fn a_scan_gets_its_kind_and_values_from_the_page_image() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let scan = source.path().join("scan.pdf");
    std::fs::write(&scan, testing::pdf_without_text()).unwrap();
    with_ready(&archive, |conn| {
        jobs::enqueue(conn, &[scan], Source::Dialog, testing::t0()).unwrap()
    });
    let answer = serde_json::json!({
        "message": { "role": "assistant", "content": serde_json::json!({
            "kind": "invoice",
            "gross": { "printed": "11,90", "page": 1 },
            "sender": { "printed": "Beispiel Werkstatt", "page": 1 },
        }).to_string() },
        "done": true,
    })
    .to_string();
    let (address, requests) = testing::fake_server(testing::http_response("200 OK", "", &answer));
    let model =
        crate::ollama::Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let job = with_ready(&archive, |conn| jobs::open_jobs(conn).unwrap()).remove(0);
    let paused = AtomicBool::new(false);
    let stage = process(
        &archive,
        Some(testing::pdfium()),
        Some(&model),
        &job,
        &paused,
        &mut |_| false,
    )
    .unwrap();
    assert_eq!(stage, Stage::Waiting);
    let asked = requests.recv().unwrap();
    let body: serde_json::Value =
        serde_json::from_str(asked.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert!(
        body["messages"][1]["images"][0]
            .as_str()
            .is_some_and(|png| png.len() > 100),
        "the page went as an image"
    );
    assert!(
        requests.try_recv().is_err(),
        "one question, no text to ask about"
    );
    let (kind, signals): (String, String) = with_ready(&archive, |conn| {
        conn.query_row("SELECT kind, kind_signals FROM documents", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap()
    });
    assert_eq!(
        (kind.as_str(), signals.as_str()),
        ("invoice", r#"["image"]"#)
    );
    let (value, page): (String, i64) = with_ready(&archive, |conn| {
        conn.query_row(
            "SELECT value, page FROM field_values WHERE field = 'gross' AND reader = 'image:beispiel:1b'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    });
    assert_eq!((value.as_str(), page), ("1190", 1));
}

/// A model that counts its questions and answers with the error it is given.
struct Refusing {
    error: fn(&str) -> crate::ollama::ModelError,
    asked: std::sync::atomic::AtomicUsize,
}

impl LocalModel for Refusing {
    fn name(&self) -> String {
        "beispiel:1b".into()
    }

    fn ask(&self, _: &crate::ollama::Question) -> Result<String, crate::ollama::ModelError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Err((self.error)("beispiel:1b"))
    }
}

fn invoice_file(dir: &Path) -> PathBuf {
    let file = dir.join("rechnung.pdf");
    std::fs::write(
        &file,
        testing::pdf(&[
            "Rechnung von Beispiel Werkstatt",
            "Rechnungsnummer R-9",
            "Rechnungsbetrag 11,90",
        ]),
    )
    .unwrap();
    file
}

fn until(what: impl Fn() -> bool) {
    let started = Instant::now();
    while !what() {
        assert!(started.elapsed() < Duration::from_secs(20), "not in time");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_missing_model_is_asked_once_until_the_owner_checks_again() {
    for (error, missing) in [
        (
            (|name: &str| crate::ollama::ModelError::NotInstalled(name.into()))
                as fn(&str) -> crate::ollama::ModelError,
            true,
        ),
        (
            |_: &str| crate::ollama::ModelError::Unreachable("127.0.0.1:1".into()),
            false,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
        let source = tempfile::tempdir().unwrap();
        let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
        let model = Arc::new(Refusing {
            error,
            asked: std::sync::atomic::AtomicUsize::new(0),
        });
        intake.set_model(Arc::clone(&model) as Arc<dyn LocalModel>);
        intake.start(1, Some(testing::pdfium()));
        intake
            .enqueue(&[invoice_file(source.path())], Source::Dialog)
            .unwrap();
        until(|| {
            model.asked.load(Ordering::SeqCst) == 1
                && count(
                    &archive,
                    "SELECT count(*) FROM intake_jobs WHERE stage = 'model'",
                ) == 1
        });
        until(|| intake.model_missing() == missing);
        // Without the rest of 30 s, only a missing model keeps its jobs resting.
        intake.end_model_rest();
        std::thread::sleep(Duration::from_millis(2_500));
        let asked = model.asked.load(Ordering::SeqCst);
        if missing {
            assert_eq!(asked, 1, "asked once");
            intake.recheck_model();
            until(|| model.asked.load(Ordering::SeqCst) == 2);
        } else {
            assert!(asked >= 2, "an Ollama out of reach is asked again");
        }
        intake.set_paused(true);
    }
}

#[test]
fn without_the_model_a_document_goes_on_and_waits_for_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    with_ready(&archive, |conn| {
        jobs::enqueue(
            conn,
            &[invoice_file(source.path())],
            Source::Dialog,
            testing::t0(),
        )
        .unwrap();
        crate::readers::model::set_without_model(conn, true).unwrap();
    });
    let model = Refusing {
        error: |name| crate::ollama::ModelError::NotInstalled(name.into()),
        asked: std::sync::atomic::AtomicUsize::new(0),
    };
    let paused = AtomicBool::new(false);
    for _ in 0..8 {
        let open = with_ready(&archive, |conn| jobs::open_jobs(conn).unwrap());
        let Some(job) = open.into_iter().next() else {
            break;
        };
        process(
            &archive,
            Some(testing::pdfium()),
            Some(&model),
            &job,
            &paused,
            &mut |_| false,
        )
        .unwrap();
    }
    assert_eq!(
        model.asked.load(Ordering::SeqCst),
        0,
        "the model is not asked"
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage = 'model'"
        ),
        0
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM documents WHERE state = 'waiting'"
        ),
        1,
        "a decisive value without its second reader is a question"
    );
}

#[test]
fn the_failed_jobs_are_listed_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let crate::archive::Opened::Ready(ready) = crate::archive::open(
        &dir.path().join(crate::archive::FILE_NAME),
        crate::testing::t0(),
    )
    .unwrap() else {
        panic!("not ready")
    };
    let conn = ready.connection();
    for name in ["alt.pdf", "neu.pdf"] {
        conn.execute(
            "INSERT INTO intake_jobs (source, path, name, stage, error, created_at, updated_at) VALUES ('dialog', ?1, ?1, 'failed', 'kaputt', 'x', 'x')",
            [name],
        )
        .unwrap();
    }
    let names: Vec<String> = jobs::listed_failed(conn, 200)
        .unwrap()
        .into_iter()
        .map(|job| job.name)
        .collect();
    assert_eq!(
        names,
        ["neu.pdf", "alt.pdf"],
        "the failures are listed newest first"
    );
}

#[test]
fn a_job_the_model_ran_out_of_time_on_three_times_goes_to_pruefen() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Arc::new(open(&dir.path().join(archive::FILE_NAME)));
    let source = tempfile::tempdir().unwrap();
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let model = Arc::new(Refusing {
        error: |_| crate::ollama::ModelError::Timeout,
        asked: std::sync::atomic::AtomicUsize::new(0),
    });
    intake.set_model(Arc::clone(&model) as Arc<dyn LocalModel>);
    intake.start(1, Some(testing::pdfium()));
    intake
        .enqueue(&[invoice_file(source.path())], Source::Dialog)
        .unwrap();
    until(|| {
        // The rest of 30 s between two questions is ended again and again, so the test does not wait for it.
        intake.end_model_rest();
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage = 'waiting'",
        ) == 1
    });
    assert_eq!(
        model.asked.load(Ordering::SeqCst),
        usize::try_from(MODEL_TIMEOUTS).unwrap(),
        "asked three times, then no more"
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM intake_jobs WHERE stage = 'model'"
        ),
        0
    );
    assert_eq!(
        count(
            &archive,
            "SELECT count(*) FROM documents WHERE state = 'waiting'"
        ),
        1,
        "the document waits for the owner"
    );
    assert!(
        count(
            &archive,
            "SELECT count(*) FROM field_values WHERE field = 'gross' AND reader LIKE 'code:%'"
        ) >= 1
    );
    intake.set_paused(true);
}

#[test]
fn the_jobs_being_read_are_the_open_ones_but_those_waiting_for_the_model() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 5);
    let ids: Vec<i64> = with_ready(&archive, |conn| {
        jobs::enqueue(conn, &paths, Source::Dialog, testing::t0()).unwrap();
        jobs::open_jobs(conn)
            .unwrap()
            .iter()
            .map(|job| job.id)
            .collect()
    });
    with_ready(&archive, |conn| {
        jobs::hold_for_model(conn, ids[0], "Das Modell antwortet nicht.", testing::t0()).unwrap();
        jobs::hold_for_model(conn, ids[1], "Das Modell antwortet nicht.", testing::t0()).unwrap();
        jobs::fail(conn, ids[2], "Keine lesbare Datei.", testing::t0()).unwrap();
        jobs::set_stage(conn, ids[3], Stage::Text, testing::t0()).unwrap();
    });

    let (open, waiting_for_model, reading) = with_ready(&archive, |conn| {
        (
            jobs::count_open(conn).unwrap(),
            jobs::count_waiting_for_model(conn).unwrap(),
            jobs::count_busy(conn).unwrap(),
        )
    });
    assert_eq!((open, waiting_for_model), (4, 2));
    assert_eq!(reading, open - waiting_for_model);
}
