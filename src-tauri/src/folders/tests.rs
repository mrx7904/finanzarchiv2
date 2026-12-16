use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::*;
use crate::archive::{self, Opened};
use crate::documents::Source;
use crate::intake::Intake;
use crate::testing;

fn opened(dir: &Path) -> Arc<Mutex<Opened>> {
    Arc::new(Mutex::new(
        archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap(),
    ))
}

use crate::testing::with_connection as with;

fn jobs(archive: &Mutex<Opened>) -> Vec<String> {
    with(archive, |conn| {
        conn.prepare("SELECT name FROM intake_jobs WHERE source = 'folder' ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    })
}

#[test]
fn the_inbox_is_made_once_and_can_be_moved_not_removed() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(&dir.path().join("archiv"));
    let documents = dir.path().join("Dokumente");
    let inbox = with(&archive, |conn| {
        ensure_inbox(conn, &documents, testing::t0()).unwrap()
    });
    assert_eq!(inbox, documents.join(INBOX_NAME));
    assert!(inbox.is_dir());
    std::fs::remove_dir(&inbox).unwrap();
    assert_eq!(
        with(&archive, |conn| ensure_inbox(
            conn,
            &documents,
            testing::t0()
        )
        .unwrap()),
        inbox,
        "made again, never twice"
    );
    assert!(inbox.is_dir());
    let folders = with(&archive, |conn| list(conn).unwrap());
    assert_eq!(folders.len(), 1);
    assert_eq!(
        with(&archive, |conn| remove(conn, folders[0].id)),
        Err(FolderError::Inbox)
    );
    let elsewhere = dir.path().join("Anderswo");
    with(&archive, |conn| {
        move_inbox(conn, &dir.path().join("archiv"), &elsewhere).unwrap()
    });
    let moved = with(&archive, |conn| list(conn).unwrap());
    assert_eq!(
        (moved.len(), moved[0].path.clone(), moved[0].is_inbox),
        (1, elsewhere, true)
    );
}

#[test]
fn a_folder_inside_the_archive_or_twice_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Rechnungen");
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    assert_eq!(
        with(&archive, |conn| add(
            conn,
            &archive_dir,
            &folder,
            testing::t0()
        )),
        Err(FolderError::Known)
    );
    assert_eq!(
        with(&archive, |conn| add(
            conn,
            &archive_dir,
            &archive_dir.join("Archiv"),
            testing::t0()
        )),
        Err(FolderError::InsideArchive)
    );
}

#[test]
fn downloads_still_running_and_system_files_are_not_taken() {
    for name in [
        "rechnung.pdf.crdownload",
        "a.part",
        "~$brief.docx",
        ".DS_Store",
        "Thumbs.db",
        "x.tmp",
    ] {
        assert!(!wanted(Path::new(name)), "{name}");
    }
    assert!(wanted(Path::new("Rechnung 2026.pdf")));
}

#[test]
fn a_new_file_is_taken_once_its_size_stood_still_and_never_again() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Eingang");
    std::fs::create_dir_all(&folder).unwrap();
    // A file that lay there while the app was closed.
    std::fs::write(folder.join("alt.pdf"), testing::pdf(&["Rechnung R-1"])).unwrap();
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    watcher.refresh();
    assert_eq!(watcher.tick(), 0, "the first look only notes its size");
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 1, "settled");
    assert_eq!(jobs(&archive), ["alt.pdf"]);

    let again = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    again.refresh();
    assert_eq!(
        again.tick(),
        0,
        "a file handed in before is not handed again"
    );
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(again.tick(), 0);
    assert_eq!(jobs(&archive).len(), 1);
    let documents_in_folder = std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(
        documents_in_folder, 1,
        "nothing in the folder is moved or deleted"
    );
}

/// A watched folder with one invoice in it, and a watcher that has read it once.
fn watched_invoice(dir: &Path) -> (Arc<Mutex<Opened>>, Arc<Watcher>) {
    let archive_dir = dir.join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.join("Eingang");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("rechnung.pdf"), testing::pdf(&["Rechnung R-2"])).unwrap();
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), intake, None, None);
    watcher.refresh();
    assert_eq!(watcher.tick(), 0, "the first look only notes its size");
    (archive, watcher)
}

#[test]
fn a_file_whose_mark_cannot_be_written_gets_no_job_and_waits_for_the_next_round() {
    let dir = tempfile::tempdir().unwrap();
    let (archive, watcher) = watched_invoice(dir.path());
    with(&archive, |conn| {
        conn.execute_batch(
            "CREATE TRIGGER no_marks BEFORE INSERT ON seen_files BEGIN SELECT RAISE(ABORT, 'voll'); END;",
        )
        .unwrap()
    });
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 0, "no job without its mark");
    assert!(jobs(&archive).is_empty());

    with(&archive, |conn| {
        conn.execute_batch("DROP TRIGGER no_marks").unwrap()
    });
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 1, "the file waited, it was not forgotten");
    assert_eq!(jobs(&archive), ["rechnung.pdf"]);
}

#[test]
fn a_folder_whose_marks_cannot_be_read_is_not_handed_in_again() {
    let dir = tempfile::tempdir().unwrap();
    let (archive, watcher) = watched_invoice(dir.path());
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 1);
    with(&archive, |conn| {
        conn.execute_batch("ALTER TABLE seen_files RENAME TO seen_files_away")
            .unwrap()
    });

    watcher.refresh();
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 0);
    assert_eq!(jobs(&archive), ["rechnung.pdf"], "handed in once");
}

#[test]
fn a_document_the_owner_deleted_is_not_taken_again_from_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    let root = dir.path().join("Archiv");
    let bytes = testing::pdf(&["Rechnung R-2"]);
    with(&archive, |conn| {
        let crate::documents::Outcome::Added { id } = crate::documents::import_bytes(
            conn,
            &root,
            Some(testing::pdfium()),
            &bytes,
            "a.pdf",
            Source::Dialog,
            testing::t0(),
        ) else {
            panic!("not added")
        };
        crate::documents::delete(conn, &root, id).unwrap();
        let again = crate::documents::import_bytes(
            conn,
            &root,
            Some(testing::pdfium()),
            &bytes,
            "a.pdf",
            Source::Folder,
            testing::t0(),
        );
        assert_eq!(
            again,
            crate::documents::Outcome::Refused(crate::documents::Refusal::DeletedBefore)
        );
        let by_hand = crate::documents::import_bytes(
            conn,
            &root,
            Some(testing::pdfium()),
            &bytes,
            "a.pdf",
            Source::Dialog,
            testing::t0(),
        );
        assert!(
            matches!(by_hand, crate::documents::Outcome::Added { .. }),
            "the owner may take it in by hand"
        );
    });
}

#[test]
fn a_file_the_archive_does_not_read_makes_no_job_and_is_counted() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Gemischt");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("rechnung.pdf"), testing::pdf(&["Rechnung R-1"])).unwrap();
    std::fs::write(folder.join("tabelle.xlsx"), b"PK\x03\x04 eine Tabelle").unwrap();
    std::fs::write(folder.join("notiz.csv"), b"Name;Telefon\nBeispiel;0000\n").unwrap();
    std::fs::write(folder.join("pdf-ohne-pdf.pdf"), b"kein PDF").unwrap();
    assert!(readable(&folder.join("rechnung.pdf")));
    assert!(!readable(&folder.join("tabelle.xlsx")));
    assert!(
        !readable(&folder.join("notiz.csv")),
        "a CSV that is no statement"
    );
    assert!(
        !readable(&folder.join("pdf-ohne-pdf.pdf")),
        "the bytes tell, not the name"
    );
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    watcher.refresh();
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 1);
    assert_eq!(jobs(&archive), ["rechnung.pdf"]);
    let listed = with(&archive, |conn| list(conn).unwrap());
    let row = listed.iter().find(|one| one.path == folder).unwrap();
    assert_eq!((row.taken, row.left_out), (1, 3));
    let out = with(&archive, |conn| left_out(conn, row.id).unwrap());
    assert_eq!(out.len(), 3);
    assert!(out.iter().all(|file| file.reason == OTHER_KIND));
    let again = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    again.refresh();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    again.tick();
    assert_eq!(again.tick(), 0);
    assert_eq!(jobs(&archive).len(), 1);
}

#[test]
fn a_folder_is_counted_before_it_is_added() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Viel");
    std::fs::create_dir_all(folder.join("unter")).unwrap();
    std::fs::write(folder.join("a.pdf"), testing::pdf(&["Rechnung"])).unwrap();
    std::fs::write(
        folder.join("unter").join("b.pdf"),
        testing::pdf(&["Rechnung"]),
    )
    .unwrap();
    std::fs::write(folder.join("c.txt"), b"Text").unwrap();
    assert_eq!(
        count(&folder, true),
        FileCount {
            files: 3,
            readable: 2
        }
    );
    assert_eq!(
        count(&folder, false),
        FileCount {
            files: 2,
            readable: 1
        }
    );
    assert_eq!(ASK_ABOVE, 1_000);
}

/// Run on demand (`cargo test --release --lib -- --ignored measure_a_large_folder --nocapture`): 10,000
/// generated files, 500 of them PDFs, read the first time while another thread asks for the lock as a command would.
#[test]
#[ignore = "a measurement, run on demand"]
fn measure_a_large_folder() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Gross");
    std::fs::create_dir_all(&folder).unwrap();
    let pdf = testing::pdf(&["Rechnung"]);
    for at in 0..10_000 {
        if at % 20 == 0 {
            let mut bytes = pdf.clone();
            bytes.extend_from_slice(format!("\n%{at}\n").as_bytes());
            std::fs::write(folder.join(format!("r{at:05}.pdf")), bytes).unwrap();
        } else {
            std::fs::write(folder.join(format!("t{at:05}.txt")), format!("Text {at}")).unwrap();
        }
    }
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let longest = {
        let archive = Arc::clone(&archive);
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut longest = Duration::ZERO;
            while !done.load(std::sync::atomic::Ordering::SeqCst) {
                let asked = Instant::now();
                drop(archive.lock().unwrap());
                longest = longest.max(asked.elapsed());
                std::thread::sleep(Duration::from_millis(5));
            }
            longest
        })
    };
    let started = Instant::now();
    watcher.refresh();
    let refreshed = started.elapsed();
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    let ticked = Instant::now();
    let taken = watcher.tick();
    let tick = ticked.elapsed();
    done.store(true, std::sync::atomic::Ordering::SeqCst);
    let longest = longest.join().unwrap();
    println!(
        "refresh {refreshed:?}, tick {tick:?}, taken {taken}, the longest wait for the lock {longest:?}"
    );
    assert_eq!(taken, 500);
    assert!(longest < Duration::from_millis(100), "{longest:?}");
}

#[test]
fn a_late_report_does_not_start_the_wait_again() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Eingang");
    std::fs::create_dir_all(&folder).unwrap();
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    watcher.refresh();
    let file = folder.join("neu.pdf");
    std::fs::write(&file, testing::pdf(&["Rechnung R-2"])).unwrap();
    watcher.reported([file.clone()]);
    assert_eq!(watcher.tick(), 0, "the first look notes its size");
    for _ in 0..4 {
        std::thread::sleep(SETTLE / 4 + Duration::from_millis(100));
        watcher.reported([file.clone()]);
        watcher.tick();
    }
    assert_eq!(
        jobs(&archive),
        ["neu.pdf"],
        "taken once its size stood still for SETTLE"
    );
}

#[test]
fn a_path_reported_in_its_resolved_form_takes_the_folders_spelling() {
    let kept = PathBuf::from("/var/folders/ab/T/eingang");
    let resolved = PathBuf::from("/private/var/folders/ab/T/eingang");
    let roots = vec![(kept.clone(), resolved.clone())];
    assert_eq!(
        own_spelling(&resolved.join("unter").join("r.pdf"), &roots),
        kept.join("unter").join("r.pdf")
    );
    assert_eq!(
        own_spelling(&kept.join("r.pdf"), &roots),
        kept.join("r.pdf")
    );
    assert_eq!(
        own_spelling(Path::new("/anderswo/r.pdf"), &roots),
        PathBuf::from("/anderswo/r.pdf")
    );
}

#[test]
fn a_file_refused_without_pdfium_is_taken_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Eingang");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("rechnung.pdf");
    std::fs::write(&file, testing::pdf(&["Rechnung R-3"])).unwrap();
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    watcher.refresh();
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 1);
    let reason = crate::documents::Refusal::PdfEngineMissing.to_string();
    with(&archive, |conn| {
        conn.execute(
            "UPDATE intake_jobs SET stage = 'failed', error = ?1",
            [&reason],
        )
        .unwrap()
    });
    let again = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    again.refresh();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    again.tick();
    assert_eq!(again.tick(), 0, "still seen");
    assert_eq!(
        with(&archive, |conn| forget_refused_without_pdf(conn).unwrap()),
        1
    );
    let next = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    next.refresh();
    next.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(next.tick(), 1, "taken again");
    assert_eq!(
        jobs(&archive),
        ["rechnung.pdf"],
        "once, the refused job gone"
    );
    assert_eq!(
        with(&archive, |conn| forget_refused_without_pdf(conn).unwrap()),
        0
    );
}

#[test]
fn a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(access_problem(dir.path()), None);
    assert_eq!(access_problem(&dir.path().join("weg")), Some(GONE));
    // A folder without any right of access gives the kind the system gives a refused folder.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = dir.path().join("gesperrt");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let problem = access_problem(&locked);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(problem, Some(REFUSED));
    }
    assert_ne!(REFUSED, GONE);
}

#[test]
fn the_inbox_moves_onto_a_watched_folder_and_the_downloads_never_take_one() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let documents = dir.path().join("Dokumente");
    let watched = dir.path().join("Belege");
    std::fs::create_dir_all(&watched).unwrap();
    std::fs::write(watched.join("a.pdf"), testing::pdf(&["Rechnung R-1"])).unwrap();
    with(&archive, |conn| {
        ensure_inbox(conn, &documents, testing::t0()).unwrap();
        let id = add(conn, &archive_dir, &watched, testing::t0()).unwrap();
        mark_seen(conn, id, &watched.join("a.pdf"), testing::t0()).unwrap();
        // The seen file of the watched folder must not stand in the way.
        move_inbox(conn, &archive_dir, &watched).unwrap();
        let (inbox, rows): (i64, i64) = conn
            .query_row(
                "SELECT (SELECT is_inbox FROM watched_folders WHERE path = ?1), (SELECT count(*) FROM watched_folders)",
                [watched.to_string_lossy()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!((inbox, rows), (1, 1));
        assert!(crate::downloads::watched_already(conn, &watched).unwrap());
        assert_eq!(
            crate::downloads::switch_on(conn, &watched, testing::t0()).unwrap(),
            crate::downloads::SwitchedOn::FolderOfOwner
        );
        crate::downloads::switch_off(conn).unwrap();
        let still: i64 = conn
            .query_row(
                "SELECT count(*) FROM watched_folders WHERE path = ?1 AND is_inbox = 1",
                [watched.to_string_lossy()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            still, 1,
            "switching the downloads off never deletes the inbox"
        );
    });
}

#[cfg(unix)]
#[test]
fn a_link_to_a_folder_above_is_not_walked() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Belege");
    std::fs::create_dir_all(folder.join("2026")).unwrap();
    std::fs::write(folder.join("2026").join("a.pdf"), b"%PDF").unwrap();
    std::os::unix::fs::symlink(&folder, folder.join("2026").join("zurück")).unwrap();
    let files = crate::documents::expand(std::slice::from_ref(&folder));
    assert_eq!(
        files,
        [folder.join("2026").join("a.pdf")],
        "the linked folder is not walked"
    );
}

#[test]
fn a_poisoned_lock_does_not_stop_a_watched_folder() {
    let dir = tempfile::tempdir().unwrap();
    let archive_dir = dir.path().join("archiv");
    let archive = opened(&archive_dir);
    let folder = dir.path().join("Eingang");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.pdf"), testing::pdf(&["Rechnung R-1"])).unwrap();
    with(&archive, |conn| {
        add(conn, &archive_dir, &folder, testing::t0()).unwrap()
    });
    // A command panicked while it held the archive.
    let held = Arc::clone(&archive);
    let _ = std::thread::spawn(move || {
        let _guard = held.lock().unwrap();
        panic!("a command broke off");
    })
    .join();
    assert!(archive.is_poisoned());
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::without_reports(Arc::clone(&archive), Arc::clone(&intake), None, None);
    watcher.refresh();
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    assert_eq!(watcher.tick(), 1, "the settled file is taken");
    archive.clear_poison();
    assert_eq!(jobs(&archive), ["a.pdf"]);
}

/// A cloud that keeps one file until its content is asked for while the connection is there.
#[derive(Default)]
struct PlayedCloud {
    kept: Mutex<Option<PathBuf>>,
    connected: std::sync::atomic::AtomicBool,
}

impl cloud::Cloud for Arc<PlayedCloud> {
    fn holds(&self, path: &Path) -> bool {
        self.kept.lock().unwrap().as_deref() == Some(path)
    }

    fn ask_for(&self, _: &Path) -> std::io::Result<()> {
        if !self.connected.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(std::io::ErrorKind::NotConnected.into());
        }
        *self.kept.lock().unwrap() = None;
        Ok(())
    }
}

/// A watched folder with one file of the given name that the cloud keeps.
fn watched_file_in_the_cloud(
    dir: &Path,
    name: &str,
) -> (Arc<Mutex<Opened>>, Arc<Watcher>, Arc<PlayedCloud>) {
    let archive = opened(&dir.join("archiv"));
    let folder = dir.join("Belege");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(name);
    std::fs::write(&file, testing::pdf(&["Rechnung R-3"])).unwrap();
    with(&archive, |conn| {
        add(conn, &dir.join("archiv"), &folder, testing::t0()).unwrap()
    });
    let played = Arc::new(PlayedCloud::default());
    *played.kept.lock().unwrap() = Some(file);
    let intake = Intake::new(Arc::clone(&archive), Box::new(|| {}));
    let watcher = Watcher::with_cloud(Arc::clone(&archive), intake, Box::new(Arc::clone(&played)));
    watcher.refresh();
    (archive, watcher, played)
}

#[test]
fn a_file_in_the_cloud_is_counted_fetched_once_the_connection_is_there_and_then_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (archive, watcher, played) = watched_file_in_the_cloud(dir.path(), "a.pdf");
    let folder = dir.path().join("Belege");
    watcher.ask_the_cloud();
    assert_eq!(
        watcher.in_cloud(&folder),
        1,
        "no connection, it still waits"
    );
    assert!(jobs(&archive).is_empty());
    played
        .connected
        .store(true, std::sync::atomic::Ordering::Relaxed);
    watcher.ask_the_cloud();
    assert_eq!(watcher.in_cloud(&folder), 0);
    watcher.tick();
    std::thread::sleep(SETTLE + Duration::from_millis(300));
    watcher.tick();
    assert_eq!(jobs(&archive), ["a.pdf"]);
}

#[test]
fn a_file_the_archive_does_not_read_stays_in_the_cloud() {
    let dir = tempfile::tempdir().unwrap();
    let (_archive, watcher, _played) = watched_file_in_the_cloud(dir.path(), "film.mov");
    assert_eq!(watcher.in_cloud(&dir.path().join("Belege")), 0);
}

#[test]
fn a_seen_file_the_cloud_took_back_from_the_disk_is_not_fetched_again() {
    let dir = tempfile::tempdir().unwrap();
    let (archive, watcher, _played) = watched_file_in_the_cloud(dir.path(), "a.pdf");
    let folder = dir.path().join("Belege");
    with(&archive, |conn| {
        let id = list(conn).unwrap()[0].id;
        mark_seen(conn, id, &folder.join("a.pdf"), testing::t0()).unwrap();
    });
    watcher.refresh();
    assert_eq!(watcher.in_cloud(&folder), 0);
}
