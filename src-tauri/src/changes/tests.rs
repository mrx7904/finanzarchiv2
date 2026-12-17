use rusqlite::{Connection, params};

use super::*;
use crate::archive::{self, Opened};
use crate::parties::overview;
use crate::testing::{every_row, ready_archive, t0};

/// `json_object` takes two arguments a column, and 127 arguments is the limit a build of SQLite may keep.
const JSON_OBJECT_COLUMNS: usize = 63;

pub(super) fn made(action: Action) -> Made<'static> {
    Made {
        action,
        actor: Actor::Window,
        at: t0(),
        summary: None,
    }
}

pub(super) fn party(conn: &Connection, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO parties (name, created_at) VALUES (?1, 'x')",
        [name],
    )
    .unwrap();
    conn.last_insert_rowid()
}

pub(super) fn booking(conn: &Connection, party: i64) -> i64 {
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

pub(super) fn first_category(conn: &Connection) -> i64 {
    count(conn, "SELECT min(id) FROM categories")
}

pub(super) fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

pub(super) fn changed<T: std::fmt::Debug>(
    kept: Result<Kept<T>, KeepError<impl std::fmt::Debug>>,
) -> i64 {
    match kept.unwrap() {
        Kept::Changed { change, .. } => change,
        other => panic!("{other:?}"),
    }
}

fn a_document(conn: &Connection) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, original_name, size_bytes, source, imported_at)
         VALUES (?1, 'pdf', 'probe.pdf', 100, 'drop', 'x')",
        ["a".repeat(64)],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn an_archive_of_version_48_keeps_its_rows_and_gains_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let Opened::Ready(old) = archive::open_before(&path, t0(), 49).unwrap() else {
        panic!("not ready")
    };
    let probe = party(old.connection(), "Probe Laden");
    booking(old.connection(), probe);
    let before = every_row(old.connection());
    drop(old);
    let ready = crate::testing::ready_at(dir.path());
    let conn = ready.connection();
    assert_eq!(every_row(conn), before);
    for table in ["changes", "change_rows", "change_subjects"] {
        assert_eq!(count(conn, &format!("SELECT count(*) FROM {table}")), 0);
    }
    let kept = keep(conn, made(Action::RenameParty), |c| {
        overview::rename(c, probe, "Neuer Laden")
    });
    changed(kept);
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 1);
}

#[test]
fn watch_builds_three_triggers_for_every_kept_table() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let triggers = count(
        conn,
        "SELECT count(*) FROM sqlite_temp_master WHERE type = 'trigger' AND name LIKE 'kept\\_%' ESCAPE '\\'",
    );
    let tables = kept_tables(conn).unwrap();
    assert!(tables.contains(&"bookings".to_owned()));
    assert!(!tables.contains(&"intake_jobs".to_owned()));
    assert_eq!(triggers, 3 * i64::try_from(tables.len()).unwrap());
}

#[test]
fn no_kept_column_is_a_blob() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    for table in kept_tables(conn).unwrap() {
        let blobs: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info(?1) WHERE type = 'BLOB'",
                [&table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(blobs, 0, "{table}");
    }
}

#[test]
fn no_kept_table_has_more_columns_than_json_object_takes() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    for table in kept_tables(conn).unwrap() {
        let columns = columns_of(conn, &table).unwrap().len();
        assert!(columns <= JSON_OBJECT_COLUMNS, "{table} has {columns}");
    }
}

#[test]
fn a_write_without_an_open_change_is_not_kept() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    party(conn, "Probe Laden");
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 0);
    assert_eq!(count(conn, "SELECT count(*) FROM change_subjects"), 0);
}

#[test]
fn an_update_that_changes_nothing_captures_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let kept = keep(conn, made(Action::RenameParty), |c| {
        c.execute("UPDATE parties SET name = name WHERE id = ?1", [probe])
    });
    assert_eq!(kept.unwrap(), Kept::Unchanged { value: 1 });
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 0);
}

#[test]
fn a_change_is_kept_with_its_rows_its_subjects_and_who_made_it() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let category = first_category(conn);
    let change = changed(keep(conn, made(Action::SetPartyCategory), |c| {
        overview::set_category(c, probe, Some(category), t0())
    }));
    let tables: Vec<String> = rows_of(conn, change)
        .unwrap()
        .into_iter()
        .map(|row| row.table)
        .collect();
    assert_eq!(tables, ["parties", "corrections"]);
    let (action, actor, at): (String, String, String) = conn
        .query_row(
            "SELECT action, actor, made_at FROM changes WHERE id = ?1",
            [change],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (action.as_str(), actor.as_str()),
        ("party.category", "window")
    );
    assert_eq!(at, t0().to_string());
    let subject: (String, i64) = conn
        .query_row("SELECT kind, subject FROM change_subjects", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(subject, ("party".to_owned(), probe));
}

#[test]
fn a_change_by_the_chat_keeps_the_owners_sentence() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let by_chat = Made {
        actor: Actor::Chat {
            sentence: "Nenne den Probe Laden anders",
            message: None,
        },
        ..made(Action::RenameParty)
    };
    let change = changed(keep(conn, by_chat, |c| {
        overview::rename(c, probe, "Anders")
    }));
    let sentence: String = conn
        .query_row(
            "SELECT sentence FROM changes WHERE id = ?1",
            [change],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(sentence, "Nenne den Probe Laden anders");
}

#[test]
fn a_failing_change_writes_no_row_of_the_log() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let kept = keep(conn, made(Action::AddHandBooking), |c| {
        party(c, "Probe Laden");
        Err::<(), _>("refused")
    });
    assert!(matches!(kept, Err(KeepError::Change("refused"))));
    assert_eq!(count(conn, "SELECT count(*) FROM parties"), 0);
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
    assert_eq!(count(conn, "SELECT count(*) FROM change_rows"), 0);
    assert!(conn.is_autocommit());
}

#[test]
fn a_failing_log_row_undoes_the_change() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    conn.execute_batch(
        "CREATE TEMP TRIGGER refuse BEFORE INSERT ON change_rows BEGIN SELECT RAISE(ABORT, 'probe'); END",
    )
    .unwrap();
    let kept = keep(conn, made(Action::RenameParty), |c| {
        overview::rename(c, probe, "Anders")
    });
    assert!(matches!(kept, Err(KeepError::Change(_))));
    let name: String = conn
        .query_row("SELECT name FROM parties WHERE id = ?1", [probe], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(name, "Probe Laden");
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
}

#[test]
fn a_change_to_the_queue_alone_is_committed_and_not_kept() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let kept = keep(conn, made(Action::AnswerQuestion), |c| {
        c.execute(
            "INSERT INTO intake_jobs (source, path, name, stage, created_at, updated_at)
             VALUES ('drop', 'probe.pdf', 'probe.pdf', 'queued', 'x', 'x')",
            [],
        )
    });
    assert_eq!(kept.unwrap(), Kept::Unchanged { value: 1 });
    assert_eq!(count(conn, "SELECT count(*) FROM intake_jobs"), 1);
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
}

#[test]
fn a_keep_inside_a_keep_is_refused() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let kept = keep(conn, made(Action::AddCategory), |c| {
        party(c, "Probe Laden");
        match keep(c, made(Action::RenameParty), |_| Ok::<_, ()>(())) {
            Err(KeepError::Nested) => Err::<(), _>("nested"),
            other => panic!("{other:?}"),
        }
    });
    assert!(matches!(kept, Err(KeepError::Change("nested"))));
    assert_eq!(count(conn, "SELECT count(*) FROM parties"), 0);
}

#[test]
fn a_connection_without_the_capture_refuses_to_keep() {
    let (_dir, ready) = ready_archive();
    let other = Connection::open(ready.path()).unwrap();
    let kept = keep(&other, made(Action::AddCategory), |c| {
        party(c, "Probe Laden");
        Ok::<_, ()>(())
    });
    assert!(matches!(kept, Err(KeepError::Log(_))));
    assert_eq!(count(&other, "SELECT count(*) FROM parties"), 0);
}

#[test]
fn a_real_column_set_back_is_exact() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let document = a_document(conn);
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, left, read_at)
         VALUES (?1, 'gross', '1,00', '100', 'code:1', 0.1 + 0.2, 'x')",
        [document],
    )
    .unwrap();
    let before = every_row(conn);
    let change = changed(keep(conn, made(Action::CorrectValue), |c| {
        c.execute("UPDATE field_values SET left = 1.5", [])
    }));
    undo(conn, change, Actor::Window, t0()).unwrap();
    assert_eq!(every_row(conn), before);
    assert_eq!(count(conn, "SELECT left = 0.1 + 0.2 FROM field_values"), 1);
}

#[test]
fn a_real_column_of_a_removed_row_comes_back_exact() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let document = a_document(conn);
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, left, top, read_at)
         VALUES (?1, 'gross', '1,00', '100', 'code:1', 0.1 + 0.2, NULL, 'x')",
        [document],
    )
    .unwrap();
    let before = every_row(conn);
    let change = changed(keep(conn, made(Action::CorrectValue), |c| {
        c.execute("DELETE FROM field_values", [])
    }));
    let kept = rows_of(conn, change).unwrap();
    assert!(
        kept[0]
            .before
            .as_deref()
            .unwrap()
            .contains("\"0.30000000000000004\"")
    );
    undo(conn, change, Actor::Window, t0()).unwrap();
    assert_eq!(every_row(conn), before);
    assert_eq!(
        count(
            conn,
            "SELECT left = 0.1 + 0.2 AND top IS NULL FROM field_values"
        ),
        1
    );
}

#[test]
fn why_names_the_last_change_of_a_booking_and_who_made_it() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let row = booking(conn, probe);
    let change = changed(keep(conn, made(Action::SetNeedsNoDocument), |c| {
        c.execute(
            "UPDATE bookings SET needs_no_document = 1 WHERE id = ?1",
            [row],
        )
    }));
    let last = last_of(conn, Subject::Booking(row)).unwrap().unwrap();
    assert_eq!(last.change, change);
    assert_eq!(last.action, Action::SetNeedsNoDocument);
    assert_eq!(last.by, By::Window);
    assert_eq!(last.at, t0().to_string());
    assert!(last.undoable);
    assert_eq!(last_of(conn, Subject::Document(row)).unwrap(), None);
}

#[test]
fn why_at_a_booking_names_a_change_of_its_party() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let row = booking(conn, probe);
    let change = changed(keep(conn, made(Action::RenameParty), |c| {
        overview::rename(c, probe, "Anders")
    }));
    let last = last_of(conn, Subject::Booking(row)).unwrap().unwrap();
    assert_eq!(last.change, change);
    assert_eq!(last.action, Action::RenameParty);
}

#[test]
fn why_at_a_booking_names_no_change_of_another_booking_of_its_party() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let mine = booking(conn, probe);
    let other = booking(conn, probe);
    changed(keep(conn, made(Action::SetNeedsNoDocument), |c| {
        c.execute(
            "UPDATE bookings SET needs_no_document = 1 WHERE id = ?1",
            [other],
        )
    }));
    assert_eq!(last_of(conn, Subject::Booking(mine)).unwrap(), None);
}

#[test]
fn why_at_a_booking_names_no_change_of_a_document_of_its_party() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let row = booking(conn, probe);
    let document = a_document(conn);
    changed(keep(conn, made(Action::ChangeKind), |c| {
        c.execute(
            "UPDATE documents SET kind = 'invoice', party_id = ?2 WHERE id = ?1",
            [document, probe],
        )
    }));
    assert_eq!(last_of(conn, Subject::Booking(row)).unwrap(), None);
}

#[test]
fn why_names_the_rule_and_says_it_is_not_taken_back() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let document = a_document(conn);
    let by_rule = Made {
        actor: Actor::Rule("probe.rule"),
        ..made(Action::ChangeKind)
    };
    changed(keep(conn, by_rule, |c| {
        c.execute(
            "UPDATE documents SET kind = 'invoice' WHERE id = ?1",
            [document],
        )
    }));
    let last = last_of(conn, Subject::Document(document)).unwrap().unwrap();
    assert_eq!(
        last.by,
        By::Rule {
            rule: "probe.rule".to_owned()
        }
    );
    assert!(!last.undoable);
}

#[test]
fn why_names_the_chat_and_its_sentence() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let probe = party(conn, "Probe Laden");
    let row = booking(conn, probe);
    let by_chat = Made {
        actor: Actor::Chat {
            sentence: "Diese Buchung braucht keinen Beleg",
            message: None,
        },
        ..made(Action::SetNeedsNoDocument)
    };
    changed(keep(conn, by_chat, |c| {
        c.execute(
            "UPDATE bookings SET needs_no_document = 1 WHERE id = ?1",
            [row],
        )
    }));
    let last = last_of(conn, Subject::Booking(row)).unwrap().unwrap();
    assert_eq!(
        last.by,
        By::Chat {
            sentence: "Diese Buchung braucht keinen Beleg".to_owned()
        }
    );
}

#[test]
fn why_at_a_depot_names_the_last_change_of_its_values_and_none_of_another() {
    use super::stage_rows::{day, depot};
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let mine = depot(conn);
    let other = crate::testing::account_by_hand(
        conn,
        "Anderes Probedepot",
        crate::hand::HandKind::Depot,
        day(1, 1),
    );
    let valued = |cents| crate::depot::Valued {
        day: day(3, 31),
        worth: crate::money::Cents::new(cents),
    };
    changed(keep(conn, made(Action::SetDepotValue), |c| {
        crate::depot::set_value(c, mine, valued(100_000), t0())
    }));
    let overwritten = changed(keep(conn, made(Action::SetDepotValue), |c| {
        crate::depot::set_value(c, mine, valued(120_000), t0())
    }));
    let last = last_of(conn, Subject::DepotValues(mine)).unwrap().unwrap();
    assert_eq!(last.change, overwritten);
    assert!(last.undoable);
    assert_eq!(last_of(conn, Subject::DepotValues(other)).unwrap(), None);
}
