use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use rusqlite::Connection;

use super::tests::{count, party};
use super::*;
use crate::archive;
use crate::documents::Source;
use crate::intake::{self, jobs};
use crate::testing::{self, ready_archive, t0};

fn a_party_renamed(conn: &Connection, party: i64, name: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE parties SET name = ?1 WHERE id = ?2",
        rusqlite::params![name, party],
    )
}

#[test]
fn a_rule_keeps_what_it_was_about_and_no_rows() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    by_rule(conn, Action::CatchUp, "probe.rule", |c| {
        a_party_renamed(c, probe, "Probe Markt")
    })
    .unwrap();
    assert_eq!(
        count(
            conn,
            "SELECT count(*) FROM changes WHERE actor = 'rule' AND rule = 'probe.rule' AND action = 'catch-up'"
        ),
        1
    );
    assert_eq!(
        count(
            conn,
            "SELECT count(*) FROM change_subjects WHERE kind = 'party'"
        ),
        1
    );
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 0);
}

#[test]
fn a_change_of_a_rule_is_named_by_why_and_not_taken_back() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let booking = super::tests::booking(conn, probe);
    by_rule(conn, Action::CatchUp, "probe.rule", |c| {
        a_party_renamed(c, probe, "Probe Markt")
    })
    .unwrap();
    let last = last_of(conn, Subject::Booking(booking)).unwrap().unwrap();
    assert_eq!(last.action, Action::CatchUp);
    assert!(!last.undoable);
    assert!(matches!(
        undo(conn, last.change, Actor::Window, t0()),
        Err(UndoError::NotUndoable)
    ));
    assert_eq!(
        count(
            conn,
            "SELECT count(*) FROM parties WHERE name = 'Probe Markt'"
        ),
        1
    );
}

#[test]
fn a_rule_that_changes_no_kept_row_leaves_no_entry() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    by_rule(conn, Action::CatchUp, "probe.rule", |c| {
        a_party_renamed(c, probe, "Probe Laden")
    })
    .unwrap();
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
}

#[test]
fn a_rule_keeps_the_pieces_it_committed_before_it_failed() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let first = party(conn, "Probe Laden");
    let second = party(conn, "Probe Kiosk");
    let ran: rusqlite::Result<()> = by_rule(conn, Action::CatchUp, "probe.rule", |c| {
        let piece = archive::atomic(c)?;
        a_party_renamed(&piece, first, "Probe Markt")?;
        piece.commit()?;
        let piece = archive::atomic(c)?;
        a_party_renamed(&piece, second, "Probe Bude")?;
        Err(rusqlite::Error::QueryReturnedNoRows)
    });
    assert!(ran.is_err());
    assert_eq!(
        count(
            conn,
            "SELECT count(*) FROM parties WHERE name IN ('Probe Markt', 'Probe Kiosk')"
        ),
        2
    );
    let subjects = format!("SELECT count(*) FROM change_subjects WHERE subject = {second}");
    assert_eq!(count(conn, &subjects), 0);
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 1);
}

#[test]
fn a_rule_inside_a_change_of_the_owner_is_part_of_it() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let kept = keep(conn, super::tests::made(Action::RenameParty), |c| {
        by_rule(c, Action::CatchUp, "probe.rule", |c| {
            a_party_renamed(c, probe, "Probe Markt")
        })
    });
    super::tests::changed(kept);
    assert_eq!(
        count(conn, "SELECT count(*) FROM changes WHERE actor = 'window'"),
        1
    );
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 1);
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 1);
}

#[test]
fn a_connection_without_the_capture_refuses_a_rule() {
    let (_dir, ready) = ready_archive();
    let other = Connection::open(ready.path()).unwrap();
    let ran = by_rule(&other, Action::CatchUp, "probe.rule", |c| {
        party(c, "Probe Laden");
        Ok::<_, rusqlite::Error>(())
    });
    assert!(ran.is_err());
    assert_eq!(count(&other, "SELECT count(*) FROM parties"), 0);
}

#[test]
fn an_intake_stage_is_kept_as_a_rule_and_cannot_be_undone() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Mutex::new(archive::open(&dir.path().join(archive::FILE_NAME), t0()).unwrap());
    let source = tempfile::tempdir().unwrap();
    let file = source.path().join("rechnung-probe.pdf");
    std::fs::write(&file, testing::pdf(&["Rechnung Probe"])).unwrap();
    let job = testing::with_connection(&archive, |conn| {
        jobs::enqueue(conn, &[file], Source::Dialog, t0()).unwrap();
        jobs::open_jobs(conn).unwrap().remove(0)
    });
    let running = AtomicBool::new(false);
    intake::process(
        &archive,
        Some(testing::pdfium()),
        None,
        &job,
        &running,
        &mut |_| false,
    )
    .unwrap();
    testing::with_connection(&archive, |conn| {
        let stored = "SELECT count(*) FROM changes c JOIN change_subjects s ON s.change_id = c.id
                      WHERE c.actor = 'rule' AND c.rule = 'intake.store' AND s.kind = 'document'";
        assert_eq!(count(conn, stored), 1);
        assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 0);
        let document = count(conn, "SELECT id FROM documents");
        let last = last_of(conn, Subject::Document(document)).unwrap().unwrap();
        assert_eq!(last.action, Action::ReadDocument);
        assert!(matches!(
            undo(conn, last.change, Actor::Window, t0()),
            Err(UndoError::NotUndoable)
        ));
    });
}
