//! The way back from the log: a change is taken back whole from its rows, or refused whole, and the way back is a
//! change of its own, so taking it back makes the change again.

use std::collections::BTreeSet;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};

use super::{
    Action, Actor, Column, KeepError, Kept, Made, RowChange, columns_of, keep, key_of, literal,
    open_change, quoted, rows_of,
};

#[derive(Debug, thiserror::Error)]
pub enum UndoError {
    #[error("Diese Änderung gibt es nicht.")]
    NotFound,
    #[error("Diese Änderung ist schon zurückgenommen.")]
    AlreadyUndone,
    #[error("Diese Änderung lässt sich nicht zurücknehmen.")]
    NotUndoable,
    #[error("Seitdem wurde das geändert. Nimm zuerst die spätere Änderung zurück.")]
    ChangedSince { later: i64 },
    /// A rule of the app or a newer version changed a row since, outside the log.
    #[error("Seitdem hat die App das geändert, darum lässt es sich nicht mehr zurücknehmen.")]
    ChangedOutside,
    /// Another row holds since the value the way back would give back, where only one row may hold it.
    #[error(
        "Inzwischen trägt ein anderer Eintrag denselben Wert, darum lässt es sich nicht zurücknehmen."
    )]
    Taken,
    #[error("Eine andere Änderung läuft noch.")]
    Nested,
    #[error("Archiv: Datenbank")]
    Database(#[from] rusqlite::Error),
}

/// Takes `change` back: every row it touched as it stood before. Answers the id of the way back in the log. Refused
/// whole when a later change or the app touched a row since, for a change of a rule and for an action whose rows
/// cannot restore it.
pub fn undo(
    conn: &Connection,
    change: i64,
    actor: Actor<'_>,
    at: Timestamp,
) -> Result<i64, UndoError> {
    let logged = Logged::of(conn, change)?;
    let made = Made {
        action: Action::Undo,
        actor,
        at,
        summary: Some(format!("{} rückgängig gemacht", logged.action.label())),
    };
    let kept = keep(conn, made, |conn| take_back(conn, change, logged.undoes));
    match kept {
        Ok(Kept::Changed { change, .. }) => Ok(change),
        // The mirror check holds the way back to the rows of the change, so it always writes some.
        Ok(Kept::Unchanged { .. }) => Err(UndoError::ChangedOutside),
        Err(KeepError::Change(error)) => Err(error),
        Err(KeepError::Log(error)) if is_broken_reference(&error) => Err(UndoError::ChangedOutside),
        Err(KeepError::Log(error)) => Err(UndoError::Database(error)),
        Err(KeepError::Nested) => Err(UndoError::Nested),
    }
}

/// A change as the log holds it, checked that it may be taken back.
struct Logged {
    action: Action,
    /// The change this one took back, when it is a way back itself.
    undoes: Option<i64>,
}

impl Logged {
    fn of(conn: &Connection, change: i64) -> Result<Self, UndoError> {
        let entry = conn
            .query_row(
                "SELECT action, actor, undone_by IS NOT NULL, undoes,
                        (SELECT count(*) FROM change_rows WHERE change_id = changes.id)
                 FROM changes WHERE id = ?1",
                [change],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, bool>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                        row.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((code, actor, undone, undoes, rows)) = entry else {
            return Err(UndoError::NotFound);
        };
        if undone {
            return Err(UndoError::AlreadyUndone);
        }
        let action = Action::from_code(&code).filter(|action| action.undoable());
        match action {
            Some(action) if actor != "rule" && rows > 0 => Ok(Logged { action, undoes }),
            _ => Err(UndoError::NotUndoable),
        }
    }
}

fn take_back(conn: &Connection, change: i64, redone: Option<i64>) -> Result<(), UndoError> {
    // A row restored may name a row restored after it, so the references are checked at the commit.
    conn.pragma_update(None, "defer_foreign_keys", "ON")?;
    let mut rows = rows_of(conn, change)?;
    rows.reverse();
    for row in &rows {
        refuse_a_later_change(conn, change, row)?;
    }
    for row in &rows {
        restore(conn, row).map_err(refused_when_taken)?;
    }
    refuse_what_is_no_mirror(conn, &rows)?;
    mark(conn, change, redone)?;
    Ok(())
}

/// Refused when a later change, not taken back itself, touched the row: whole for a row added or removed, by its
/// columns for two changes of the same row.
fn refuse_a_later_change(conn: &Connection, change: i64, row: &RowChange) -> Result<(), UndoError> {
    let mut statement = conn.prepare(
        "SELECT r.change_id, r.before, r.after FROM change_rows r JOIN changes c ON c.id = r.change_id
         WHERE r.table_name = ?1 AND r.row_key = ?2 AND r.change_id > ?3
           AND c.undone_by IS NULL AND c.action <> ?4
         ORDER BY r.change_id",
    )?;
    let later = statement.query_map(
        params![row.table, row.key, change, Action::Undo.code()],
        |found| {
            Ok((
                found.get::<_, i64>(0)?,
                RowChange {
                    table: row.table.clone(),
                    key: row.key.clone(),
                    before: found.get(1)?,
                    after: found.get(2)?,
                },
            ))
        },
    )?;
    let mine = changed_columns(row)?;
    for found in later {
        let (later, theirs) = found?;
        let both_updates = mine.is_some() && theirs.before.is_some() && theirs.after.is_some();
        if !both_updates || overlaps(mine.as_ref(), &changed_columns(&theirs)?) {
            return Err(UndoError::ChangedSince { later });
        }
    }
    Ok(())
}

fn overlaps(mine: Option<&BTreeSet<String>>, theirs: &Option<BTreeSet<String>>) -> bool {
    match (mine, theirs) {
        (Some(mine), Some(theirs)) => !mine.is_disjoint(theirs),
        _ => true,
    }
}

/// The columns an UPDATE changed, `None` for a row added or removed.
fn changed_columns(row: &RowChange) -> Result<Option<BTreeSet<String>>, UndoError> {
    let (Some(before), Some(after)) = (&row.before, &row.after) else {
        return Ok(None);
    };
    let (before, after) = (object(before)?, object(after)?);
    let changed = before
        .iter()
        .filter(|(name, value)| after.get(*name) != Some(*value))
        .map(|(name, _)| name.clone())
        .chain(
            after
                .keys()
                .filter(|name| !before.contains_key(*name))
                .cloned(),
        )
        .collect();
    Ok(Some(changed))
}

fn object(json: &str) -> Result<Map<String, Value>, UndoError> {
    serde_json::from_str(json).map_err(|_| UndoError::ChangedOutside)
}

fn restore(conn: &Connection, row: &RowChange) -> Result<(), UndoError> {
    let table = Table::of(conn, &row.table)?;
    match (&row.before, &row.after) {
        (None, Some(after)) => table.remove(conn, after),
        (Some(before), Some(after)) => {
            let changed = changed_columns(row)?.unwrap_or_default();
            table.set_back(conn, &changed, Values { before, after })
        }
        (Some(before), None) => table.add_back(conn, before),
        (None, None) => Ok(()),
    }
}

/// A row before and after an UPDATE, each a JSON object of its columns.
struct Values<'a> {
    before: &'a str,
    after: &'a str,
}

/// A kept table as the schema has it now, and the SQL that finds and writes a row of it from its JSON.
struct Table {
    name: String,
    columns: Vec<Column>,
}

impl Table {
    fn of(conn: &Connection, name: &str) -> Result<Self, UndoError> {
        let columns = columns_of(conn, name)?;
        if columns.is_empty() {
            return Err(UndoError::ChangedOutside);
        }
        Ok(Table {
            name: name.to_owned(),
            columns,
        })
    }

    /// Takes back a row the change added. The row must still be there, but may differ in what the app fills later,
    /// as the text of the quick search.
    fn remove(&self, conn: &Connection, after: &str) -> Result<(), UndoError> {
        let sql = format!("DELETE FROM {} WHERE {}", quoted(&self.name), self.found(1));
        match conn.execute(&sql, [after])? {
            0 => Err(UndoError::ChangedOutside),
            _ => Ok(()),
        }
    }

    /// Takes back a row the change removed, with its key, so every row that named it finds it again. A column added
    /// since keeps its default; a column logged that is gone refuses.
    fn add_back(&self, conn: &Connection, before: &str) -> Result<(), UndoError> {
        let names: BTreeSet<String> = object(before)?.keys().cloned().collect();
        let columns = self.columns_named(&names)?;
        let exists = format!(
            "SELECT 1 FROM {} WHERE {}",
            quoted(&self.name),
            self.found(1)
        );
        if conn
            .query_row(&exists, [before], |_| Ok(()))
            .optional()?
            .is_some()
        {
            return Err(UndoError::ChangedOutside);
        }
        let values: Vec<String> = columns.iter().map(|column| value_of(column, 1)).collect();
        let names: Vec<String> = columns.iter().map(|column| quoted(&column.name)).collect();
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            quoted(&self.name),
            names.join(", "),
            values.join(", ")
        );
        conn.execute(&sql, [before])?;
        Ok(())
    }

    /// Sets the columns the change changed back, when each still holds what the change wrote.
    fn set_back(
        &self,
        conn: &Connection,
        changed: &BTreeSet<String>,
        values: Values<'_>,
    ) -> Result<(), UndoError> {
        let columns = self.columns_named(changed)?;
        let still: Vec<String> = columns
            .iter()
            .map(|column| format!("{} IS {}", quoted(&column.name), value_of(column, 1)))
            .collect();
        let check = format!(
            "SELECT {} FROM {} WHERE {}",
            still.join(" AND "),
            quoted(&self.name),
            self.found(1)
        );
        let unchanged: Option<bool> = conn
            .query_row(&check, [values.after], |row| row.get(0))
            .optional()?;
        if unchanged != Some(true) {
            return Err(UndoError::ChangedOutside);
        }
        let set: Vec<String> = columns
            .iter()
            .map(|column| format!("{} = {}", quoted(&column.name), value_of(column, 2)))
            .collect();
        let sql = format!(
            "UPDATE {} SET {} WHERE {}",
            quoted(&self.name),
            set.join(", "),
            self.found(1)
        );
        conn.execute(&sql, [values.after, values.before])?;
        Ok(())
    }

    fn columns_named(&self, names: &BTreeSet<String>) -> Result<Vec<&Column>, UndoError> {
        let columns: Vec<&Column> = self
            .columns
            .iter()
            .filter(|column| names.contains(&column.name))
            .collect();
        if columns.len() != names.len() {
            return Err(UndoError::ChangedOutside);
        }
        Ok(columns)
    }

    /// The condition that finds the row by the key in the JSON of parameter `at`.
    fn found(&self, at: u8) -> String {
        let parts: Vec<String> = key_of(&self.columns)
            .iter()
            .map(|column| format!("{} IS {}", quoted(&column.name), value_of(column, at)))
            .collect();
        parts.join(" AND ")
    }
}

/// The value of `column` in the JSON of parameter `at`, a REAL read back from the text it was kept as.
fn value_of(column: &Column, at: u8) -> String {
    let path = literal(&format!("$.{}", quoted(&column.name)));
    if column.real {
        format!("CAST(json_extract(?{at}, {path}) AS REAL)")
    } else {
        format!("json_extract(?{at}, {path})")
    }
}

/// The way back must touch exactly the rows the change touched. A row more is a write the rows cannot answer for,
/// as a reference set to NULL by a removal, and so the way back is refused whole.
fn refuse_what_is_no_mirror(conn: &Connection, rows: &[RowChange]) -> Result<(), UndoError> {
    let wanted: BTreeSet<(&str, &str)> = rows
        .iter()
        .map(|row| (row.table.as_str(), row.key.as_str()))
        .collect();
    let written = rows_of(conn, open_change(conn)?)?;
    let written: BTreeSet<(&str, &str)> = written
        .iter()
        .map(|row| (row.table.as_str(), row.key.as_str()))
        .collect();
    if written != wanted {
        return Err(UndoError::NotUndoable);
    }
    Ok(())
}

/// Notes the way back on both entries. A way back taken back gives its change back its place.
fn mark(conn: &Connection, change: i64, redone: Option<i64>) -> rusqlite::Result<()> {
    let way_back = open_change(conn)?;
    conn.execute(
        "UPDATE changes SET undone_by = ?2 WHERE id = ?1",
        [change, way_back],
    )?;
    conn.execute(
        "UPDATE changes SET undoes = ?1 WHERE id = ?2",
        [change, way_back],
    )?;
    if let Some(redone) = redone {
        conn.execute(
            "UPDATE changes SET undone_by = NULL WHERE id = ?1",
            [redone],
        )?;
    }
    Ok(())
}

/// A value given back that another row holds since, as a name of a category taken again, refuses the way back.
fn refused_when_taken(error: UndoError) -> UndoError {
    match error {
        UndoError::Database(rusqlite::Error::SqliteFailure(failure, _))
            if failure.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                || failure.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY =>
        {
            UndoError::Taken
        }
        other => other,
    }
}

/// A row restored that names a row gone, or a row removed that another still names, fails the commit.
fn is_broken_reference(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY
    )
}
