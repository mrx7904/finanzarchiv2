//! One log of every change to the archive: what a change touched, before and after, when and who made it. A change
//! runs inside [`keep`], which writes its entry and its rows in the transaction of the change itself, so either both
//! stand or neither does. [`undo`] takes a change back from its rows, and is a change of its own.

mod action;
mod rule;
mod undo;
mod watch;
mod why;

use jiff::Timestamp;
use rusqlite::{Connection, params};

use crate::archive::{self, Atomic};

pub use action::Action;
pub use rule::by_rule;
pub use undo::{UndoError, undo};
pub(crate) use watch::{Column, columns_of, key_of, literal, quoted};
pub use watch::{NOT_KEPT, kept_tables, watch};
pub use why::{By, LastChange, Subject, last_of};

/// Who made a change.
#[derive(Debug, Clone, Copy)]
pub enum Actor<'a> {
    /// The owner in the window.
    Window,
    /// A rule of the app, by its code. Its changes are never taken back from the log: the rule would make them again.
    Rule(&'static str),
    /// The chat on a sentence of the owner, with the message that answered it when there is one.
    Chat {
        sentence: &'a str,
        message: Option<i64>,
    },
}

/// What a change is, who made it and when.
#[derive(Debug, Clone)]
pub struct Made<'a> {
    pub action: Action,
    pub actor: Actor<'a>,
    pub at: Timestamp,
    /// A German line of what changed, which outlives the chat it was asked in.
    pub summary: Option<String>,
}

/// What [`keep`] answers.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept<T> {
    /// Rows of the archive changed, and `change` is the entry of the log that holds them.
    Changed { change: i64, value: T },
    /// No kept row changed, so the log has no entry. What the change wrote outside the kept tables stands, so a
    /// caller whose own answer says it did something is told so by `value`.
    Unchanged { value: T },
}

#[derive(Debug)]
pub enum KeepError<E> {
    /// The change refused or failed. Nothing of it stands and the log has no entry.
    Change(E),
    /// The log could not be written. Nothing of the change stands.
    Log(rusqlite::Error),
    /// A change is open already. One change has one actor, so a change inside another is a fault of the code.
    Nested,
}

/// One row a change wrote, as the log holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowChange {
    pub table: String,
    /// The values of its primary key as a JSON array.
    pub key: String,
    /// The row as a JSON object before the change, `None` for a row the change added.
    pub before: Option<String>,
    /// The row after the change, `None` for a row the change removed.
    pub after: Option<String>,
}

/// Runs `change` as one change of the log: the rows it writes and its entry commit together or not at all. The
/// connection must be the one [`watch`] ran on, or the log answers that it cannot be written. An action its rows
/// cannot take back, and any change of a rule, keeps only what it was about, since its rows would never be read.
pub fn keep<T, E>(
    conn: &Connection,
    made: Made<'_>,
    change: impl FnOnce(&Connection) -> Result<T, E>,
) -> Result<Kept<T>, KeepError<E>> {
    let rows = if made.action.undoable() && !matches!(made.actor, Actor::Rule(_)) {
        Rows::Kept
    } else {
        Rows::SubjectsOnly
    };
    let open = Open::begin(conn, &made, rows)?;
    let ran = open.run(change)?;
    open.finish(ran).map_err(KeepError::Log)
}

/// Runs `change` as [`keep`] would and answers the rows it would write, then takes all of it back. `None` when the
/// action reaches outside the archive, where taking back is not possible, so it is not run.
pub fn preview<E>(
    conn: &Connection,
    made: Made<'_>,
    change: impl FnOnce(&Connection) -> Result<(), E>,
) -> Result<Option<Vec<RowChange>>, KeepError<E>> {
    if !made.action.previewable() {
        return Ok(None);
    }
    let open = Open::begin(conn, &made, Rows::Kept)?;
    open.run(change)?;
    let rows = rows_of(&open.atomic, open.change).map_err(KeepError::Log)?;
    open.atomic.rollback().map_err(KeepError::Log)?;
    Ok(Some(rows))
}

/// The rows a change wrote, in the order it wrote them.
pub fn rows_of(conn: &Connection, change: i64) -> rusqlite::Result<Vec<RowChange>> {
    let mut statement = conn.prepare(
        "SELECT table_name, row_key, before, after FROM change_rows WHERE change_id = ?1 ORDER BY id",
    )?;
    let rows = statement.query_map([change], |row| {
        Ok(RowChange {
            table: row.get(0)?,
            key: row.get(1)?,
            before: row.get(2)?,
            after: row.get(3)?,
        })
    })?;
    rows.collect()
}

/// The change open on this connection, whose rows the triggers are writing.
pub(crate) fn open_change(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT id FROM temp.open_change", [], |row| row.get(0))
}

impl Actor<'_> {
    fn code(self) -> &'static str {
        match self {
            Actor::Window => "window",
            Actor::Rule(_) => "rule",
            Actor::Chat { .. } => "chat",
        }
    }
}

/// Whether the triggers write the rows of a change or only what it was about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rows {
    Kept,
    SubjectsOnly,
}

/// A change begun: its transaction and its entry in the log.
struct Open<'c> {
    atomic: Atomic<'c>,
    change: i64,
    rows: Rows,
}

/// What the change of an [`Open`] answered, and whether it wrote anything at all.
struct Ran<T> {
    value: T,
    wrote: bool,
}

impl<'c> Open<'c> {
    fn begin<E>(conn: &'c Connection, made: &Made<'_>, rows: Rows) -> Result<Self, KeepError<E>> {
        // The table is missing on a connection `watch` never ran on: that fails here, before anything is written.
        let nested: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM temp.open_change)",
                [],
                |row| row.get(0),
            )
            .map_err(KeepError::Log)?;
        if nested {
            return Err(KeepError::Nested);
        }
        let atomic = archive::atomic(conn).map_err(KeepError::Log)?;
        let change = write_entry(&atomic, made).map_err(KeepError::Log)?;
        Ok(Open {
            atomic,
            change,
            rows,
        })
    }

    fn run<T, E>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, E>,
    ) -> Result<Ran<T>, KeepError<E>> {
        let watching =
            Watching::begin(&self.atomic, self.change, self.rows).map_err(KeepError::Log)?;
        let written = self.atomic.total_changes();
        let result = change(&self.atomic);
        let wrote = self.atomic.total_changes() != written;
        watching.end().map_err(KeepError::Log)?;
        result
            .map(|value| Ran { value, wrote })
            .map_err(KeepError::Change)
    }

    /// Without its rows, a change counts as one by any write: a row of the queue then counts as well.
    fn finish<T>(self, ran: Ran<T>) -> rusqlite::Result<Kept<T>> {
        let changed = match self.rows {
            Rows::Kept => self.atomic.query_row(
                "SELECT EXISTS (SELECT 1 FROM change_rows WHERE change_id = ?1)",
                [self.change],
                |row| row.get(0),
            )?,
            Rows::SubjectsOnly => ran.wrote,
        };
        let Ran { value, .. } = ran;
        if changed {
            self.atomic.commit()?;
            return Ok(Kept::Changed {
                change: self.change,
                value,
            });
        }
        self.atomic.execute(
            "DELETE FROM change_subjects WHERE change_id = ?1",
            [self.change],
        )?;
        self.atomic
            .execute("DELETE FROM changes WHERE id = ?1", [self.change])?;
        self.atomic.commit()?;
        Ok(Kept::Unchanged { value })
    }
}

fn write_entry(conn: &Connection, made: &Made<'_>) -> rusqlite::Result<i64> {
    let (rule, sentence, message) = match made.actor {
        Actor::Window => (None, None, None),
        Actor::Rule(rule) => (Some(rule), None, None),
        Actor::Chat { sentence, message } => (None, Some(sentence), message),
    };
    conn.query_row(
        "INSERT INTO changes (action, actor, rule, sentence, chat_message, summary, made_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) RETURNING id",
        params![
            made.action.code(),
            made.actor.code(),
            rule,
            sentence,
            message,
            made.summary,
            made.at.to_string()
        ],
        |row| row.get(0),
    )
}

/// The triggers write while this stands. Dropped on any way out, so an early return never leaves them writing.
struct Watching<'c> {
    conn: &'c Connection,
    open: bool,
}

impl<'c> Watching<'c> {
    fn begin(conn: &'c Connection, change: i64, rows: Rows) -> rusqlite::Result<Self> {
        conn.execute(
            "INSERT INTO temp.open_change (id, with_rows) VALUES (?1, ?2)",
            params![change, rows == Rows::Kept],
        )?;
        Ok(Watching { conn, open: true })
    }

    fn end(mut self) -> rusqlite::Result<()> {
        self.open = false;
        self.conn
            .execute("DELETE FROM temp.open_change", [])
            .map(|_| ())
    }
}

impl Drop for Watching<'_> {
    fn drop(&mut self) {
        if self.open {
            // The transaction around it is taken back as well, and its error is the one to tell.
            let _ = self.conn.execute("DELETE FROM temp.open_change", []);
        }
    }
}

#[cfg(test)]
mod first_stage_tests;
#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod stage_rows;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unchanged_tests;
#[cfg(test)]
mod undo_tests;
