use std::sync::Mutex;

use rusqlite::{Connection, params};

use super::*;
use crate::commands::{ErrorKind, NOTHING_CHANGED};
use crate::parties::overview;
use crate::testing::{every_row, ready_at, t0, with_connection};

fn party(conn: &Connection, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO parties (name, created_at) VALUES (?1, 'x')",
        [name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn booking(conn: &Connection, party: Option<i64>) -> i64 {
    conn.execute(
        "INSERT INTO accounts (name, created_at) VALUES ('Probekonto', 'x')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id)
         VALUES (?1, 0, '2026-03-10', -1234, 'Lastschrift', 'Probe', ?2)",
        params![conn.last_insert_rowid(), party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn rename(archive: &Mutex<Opened>, party: i64, name: &str) -> Result<(), CommandError> {
    with_change(archive, Actor::Window, Action::RenameParty, |conn| {
        overview::rename(conn, party, name).map_err(|_| CommandError::internal())
    })
}

#[test]
fn with_change_answers_unchanged_as_its_own_kind() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Mutex::new(Opened::Ready(ready_at(dir.path())));
    let probe = with_connection(&archive, |conn| party(conn, "Probe Laden"));
    rename(&archive, probe, "Probe Markt").unwrap();
    let again = rename(&archive, probe, "Probe Markt").unwrap_err();
    assert_eq!(again.kind, ErrorKind::Unchanged);
    assert_eq!(again.message, NOTHING_CHANGED);
    let entries = with_connection(&archive, |conn| {
        count(conn, "SELECT count(*) FROM changes WHERE actor = 'window'")
    });
    assert_eq!(entries, 1, "only the change that changed something");
}

#[test]
fn a_command_that_fails_answers_its_own_error_and_keeps_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Mutex::new(Opened::Ready(ready_at(dir.path())));
    let probe = with_connection(&archive, |conn| party(conn, "Probe Laden"));
    let failed = with_change(&archive, Actor::Window, Action::RenameParty, |conn| {
        overview::rename(conn, probe, "Probe Markt").map_err(|_| CommandError::internal())?;
        Err::<(), _>(CommandError::refused("Probe".into()))
    })
    .unwrap_err();
    assert_eq!(failed.kind, ErrorKind::Refused);
    with_connection(&archive, |conn| {
        assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
        let name: String = conn
            .query_row("SELECT name FROM parties WHERE id = ?1", [probe], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(name, "Probe Laden");
    });
}

#[test]
fn an_action_outside_the_archive_that_changed_no_row_answers_ok_without_an_entry() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let (change, removed) = change_on(conn, Actor::Window, Action::RemoveFolder, |conn| {
        conn.execute("DELETE FROM watched_folders WHERE id = -1", [])
            .map_err(|_| CommandError::internal())
    })
    .unwrap();
    assert_eq!((change, removed), (None, 0));
    let probe = party(conn, "Probe Laden");
    let (change, ()) = change_on(conn, Actor::Window, Action::RenameParty, |conn| {
        overview::rename(conn, probe, "Probe Markt").map_err(|_| CommandError::internal())
    })
    .unwrap();
    let logged = count(conn, "SELECT max(id) FROM changes");
    assert_eq!(
        change,
        Some(logged),
        "the entry that holds it, for Rückgängig"
    );
}

#[test]
fn rueckgaengig_takes_a_change_back_once_and_names_one_it_does_not_know() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let before = every_row(conn);
    let (change, ()) = change_on(conn, Actor::Window, Action::RenameParty, |conn| {
        overview::rename(conn, probe, "Probe Markt").map_err(|_| CommandError::internal())
    })
    .unwrap();
    let change = change.unwrap();
    undo_on(conn, change).unwrap();
    assert_eq!(every_row(conn), before);
    assert_eq!(
        undo_on(conn, change).unwrap_err().kind,
        ErrorKind::Refused,
        "taken back already"
    );
    assert_eq!(
        undo_on(conn, change + 100).unwrap_err().kind,
        ErrorKind::NotFound
    );
}

#[test]
fn a_booking_follows_its_party_again_and_a_second_time_changes_nothing() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let paid = booking(conn, Some(probe));
    let category: i64 = count(conn, "SELECT min(id) FROM categories");
    let own = crate::parties::Choice::for_booking(Some(category));
    crate::parties::choose_category(conn, paid, own, t0()).unwrap();
    let follow = |conn: &Connection| {
        change_on(conn, Actor::Window, Action::FollowParty, |conn| {
            follow_party(conn, paid)
        })
    };
    follow(conn).unwrap();
    let (own_category, open_choices) = conn
        .query_row(
            "SELECT category_id, (SELECT count(*) FROM corrections WHERE booking_id = ?1 AND undone_at IS NULL)
             FROM bookings WHERE id = ?1",
            [paid],
            |row| Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, i64>(1)?)),
        )
        .unwrap();
    assert_eq!((own_category, open_choices), (None, 0));
    assert_eq!(follow(conn).unwrap_err().kind, ErrorKind::Unchanged);
    let alone = booking(conn, None);
    let refused = follow_party(conn, alone).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Refused);
}
