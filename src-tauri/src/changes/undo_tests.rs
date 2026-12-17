use rusqlite::Connection;

use super::tests::{booking, changed, count, first_category, made, party};
use super::*;
use crate::parties::overview;
use crate::testing::{every_row, ready_archive, t0};

fn back(conn: &Connection, change: i64) -> Result<i64, UndoError> {
    undo(conn, change, Actor::Window, t0())
}

fn name_of(conn: &Connection, party: i64) -> String {
    conn.query_row("SELECT name FROM parties WHERE id = ?1", [party], |row| {
        row.get(0)
    })
    .unwrap()
}

fn renamed(conn: &Connection, party: i64, name: &str) -> i64 {
    changed(keep(conn, made(Action::RenameParty), |c| {
        overview::rename(c, party, name)
    }))
}

#[test]
fn a_change_taken_back_leaves_every_table_as_it_was() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    booking(conn, probe);
    let category = first_category(conn);
    let before = every_row(conn);
    let change = changed(keep(conn, made(Action::SetPartyCategory), |c| {
        overview::set_category(c, probe, Some(category), t0())
    }));
    assert_ne!(every_row(conn), before);
    let way_back = back(conn, change).unwrap();
    assert_eq!(every_row(conn), before);
    let marks: (Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT (SELECT undone_by FROM changes WHERE id = ?1), (SELECT undoes FROM changes WHERE id = ?2)",
            [change, way_back],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(marks, (Some(way_back), Some(change)));
}

#[test]
fn undoing_an_undo_makes_the_change_again() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let category = first_category(conn);
    let change = changed(keep(conn, made(Action::SetPartyCategory), |c| {
        overview::set_category(c, probe, Some(category), t0())
    }));
    let after = every_row(conn);
    let way_back = back(conn, change).unwrap();
    back(conn, way_back).unwrap();
    assert_eq!(every_row(conn), after);
    let undone_by: Option<i64> = conn
        .query_row(
            "SELECT undone_by FROM changes WHERE id = ?1",
            [change],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        undone_by, None,
        "the change stands again and can be taken back"
    );
    back(conn, change).unwrap();
    assert_eq!(name_of(conn, probe), "Probe Laden");
}

#[test]
fn an_undone_change_is_not_undone_twice() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let change = renamed(conn, probe, "Anders");
    back(conn, change).unwrap();
    assert!(matches!(back(conn, change), Err(UndoError::AlreadyUndone)));
}

#[test]
fn an_unknown_change_is_not_found() {
    let (_dir, ready) = ready_archive();
    assert!(matches!(
        back(ready.connection(), 7),
        Err(UndoError::NotFound)
    ));
}

#[test]
fn a_rule_change_is_not_undone() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let by_rule = Made {
        actor: Actor::Rule("probe.rule"),
        ..made(Action::RenameParty)
    };
    let change = changed(keep(conn, by_rule, |c| {
        overview::rename(c, probe, "Anders")
    }));
    assert!(matches!(back(conn, change), Err(UndoError::NotUndoable)));
    assert_eq!(name_of(conn, probe), "Anders");
}

#[test]
fn a_change_reaching_outside_the_archive_keeps_what_it_was_about_but_no_rows_and_is_not_undone() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let change = changed(keep(conn, made(Action::DeleteDocument), |c| {
        c.execute("DELETE FROM parties WHERE id = ?1", [probe])
    }));
    assert!(matches!(back(conn, change), Err(UndoError::NotUndoable)));
    assert_eq!(count(conn, "SELECT count(*) FROM parties"), 0);
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 0);
    let about = count(
        conn,
        &format!(
            "SELECT subject FROM change_subjects WHERE change_id = {change} AND kind = 'party'"
        ),
    );
    assert_eq!(about, probe);
}

#[test]
fn a_change_without_rows_that_wrote_nothing_is_not_kept() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let kept = keep(conn, made(Action::RemoveFolder), |c| {
        c.execute("DELETE FROM watched_folders WHERE id = -1", [])
    });
    assert_eq!(kept.unwrap(), Kept::Unchanged { value: 0 });
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
}

#[test]
fn an_undo_is_refused_when_a_later_change_touched_the_column() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let first = renamed(conn, probe, "Anders");
    let later = renamed(conn, probe, "Noch anders");
    let before = every_row(conn);
    assert!(
        matches!(back(conn, first), Err(UndoError::ChangedSince { later: found }) if found == later)
    );
    assert_eq!(every_row(conn), before);
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 2);
}

#[test]
fn an_undo_is_refused_when_a_later_change_touched_a_row_it_added() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let added = changed(keep(conn, made(Action::AddCategory), |c| {
        Ok::<_, ()>(party(c, "Probe Laden"))
    }));
    let probe = count(conn, "SELECT max(id) FROM parties");
    let later = renamed(conn, probe, "Anders");
    assert!(
        matches!(back(conn, added), Err(UndoError::ChangedSince { later: found }) if found == later)
    );
    assert_eq!(name_of(conn, probe), "Anders");
}

#[test]
fn an_undo_is_not_refused_when_a_later_change_set_other_columns() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let category = first_category(conn);
    let first = renamed(conn, probe, "Anders");
    changed(keep(conn, made(Action::SetPartyCategory), |c| {
        overview::set_category(c, probe, Some(category), t0())
    }));
    back(conn, first).unwrap();
    assert_eq!(name_of(conn, probe), "Probe Laden");
    let kept: i64 = count(conn, "SELECT category_id FROM parties");
    assert_eq!(kept, category);
}

#[test]
fn an_undo_is_refused_when_the_column_changed_outside_the_log() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let change = renamed(conn, probe, "Anders");
    conn.execute("UPDATE parties SET name = 'Von der App'", [])
        .unwrap();
    assert!(matches!(back(conn, change), Err(UndoError::ChangedOutside)));
    assert_eq!(name_of(conn, probe), "Von der App");
}

#[test]
fn a_removed_category_comes_back_with_every_row_that_named_it() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let row = booking(conn, probe);
    let category = first_category(conn);
    overview::set_category(conn, probe, Some(category), t0()).unwrap();
    conn.execute(
        "UPDATE bookings SET category_id = ?1 WHERE id = ?2",
        [category, row],
    )
    .unwrap();
    let before = every_row(conn);
    let change = changed(keep(conn, made(Action::RemoveCategory), |c| {
        crate::parties::remove_category(c, category)
    }));
    assert_eq!(
        count(
            conn,
            "SELECT count(*) FROM bookings WHERE category_id IS NULL"
        ),
        1
    );
    back(conn, change).unwrap();
    assert_eq!(every_row(conn), before);
}

#[test]
fn a_row_keyed_by_its_columns_comes_back() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    conn.execute(
        "INSERT INTO recurring_none (party_id, incoming, rhythm, since, decided_at) VALUES (?1, 0, 'monthly', '2026-01', 'x')",
        [probe],
    )
    .unwrap();
    let before = every_row(conn);
    let change = changed(keep(conn, made(Action::NotRecurring), |c| {
        c.execute("DELETE FROM recurring_none", [])
    }));
    let key = rows_of(conn, change).unwrap().remove(0).key;
    assert_eq!(key, format!("[{probe},0,\"monthly\",\"2026-01\"]"));
    back(conn, change).unwrap();
    assert_eq!(every_row(conn), before);
}

#[test]
fn a_removed_row_without_a_column_added_later_takes_its_default() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    conn.execute("UPDATE parties SET needs_no_document = 1", [])
        .unwrap();
    let change = changed(keep(conn, made(Action::RemoveCategory), |c| {
        c.execute("DELETE FROM parties WHERE id = ?1", [probe])
    }));
    conn.execute(
        "UPDATE change_rows SET before = json_remove(before, '$.needs_no_document') WHERE change_id = ?1",
        [change],
    )
    .unwrap();
    back(conn, change).unwrap();
    assert_eq!(name_of(conn, probe), "Probe Laden");
    assert_eq!(count(conn, "SELECT needs_no_document FROM parties"), 0);
}

#[test]
fn a_logged_column_that_is_gone_refuses_the_undo() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let change = changed(keep(conn, made(Action::RemoveCategory), |c| {
        c.execute("DELETE FROM parties WHERE id = ?1", [probe])
    }));
    conn.execute(
        "UPDATE change_rows SET before = json_set(before, '$.gone', 1) WHERE change_id = ?1",
        [change],
    )
    .unwrap();
    assert!(matches!(back(conn, change), Err(UndoError::ChangedOutside)));
    assert_eq!(count(conn, "SELECT count(*) FROM parties"), 0);
}

#[test]
fn a_way_back_that_writes_more_than_the_change_is_refused() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let change = renamed(conn, probe, "Anders");
    conn.execute_batch(
        "CREATE TEMP TRIGGER probe_more AFTER UPDATE OF name ON main.parties
         BEGIN UPDATE categories SET position = position + 1; END",
    )
    .unwrap();
    let before = every_row(conn);
    assert!(matches!(back(conn, change), Err(UndoError::NotUndoable)));
    assert_eq!(every_row(conn), before);
}

#[test]
fn a_way_back_that_would_leave_a_reference_broken_is_refused() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let added = changed(keep(conn, made(Action::AddCategory), |c| {
        Ok::<_, ()>(party(c, "Probe Laden"))
    }));
    let probe = count(conn, "SELECT max(id) FROM parties");
    booking(conn, probe);
    assert!(matches!(back(conn, added), Err(UndoError::ChangedOutside)));
    assert_eq!(name_of(conn, probe), "Probe Laden");
    assert!(conn.is_autocommit());
}

#[test]
fn why_skips_a_change_that_was_undone() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let row = booking(conn, probe);
    let first = renamed(conn, probe, "Anders");
    let second = renamed(conn, probe, "Noch anders");
    back(conn, second).unwrap();
    let last = last_of(conn, Subject::Booking(row)).unwrap().unwrap();
    assert_eq!(last.change, first);
}

#[test]
fn an_undo_is_refused_when_another_row_took_the_value_since() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let add = |name: &str| {
        conn.execute(
            "INSERT INTO categories (name, direction, position) VALUES (?1, 'out', 99)",
            [name],
        )
    };
    add("Probe").unwrap();
    let probe = conn.last_insert_rowid();
    let rename = changed(keep(conn, made(Action::RenameCategory), |c| {
        c.execute(
            "UPDATE categories SET name = 'Anders' WHERE id = ?1",
            [probe],
        )
    }));
    changed(keep(conn, made(Action::AddCategory), |_| add("Probe")));
    assert!(matches!(back(conn, rename), Err(UndoError::Taken)));
    let name: String = conn
        .query_row(
            "SELECT name FROM categories WHERE id = ?1",
            [probe],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, "Anders");
}
