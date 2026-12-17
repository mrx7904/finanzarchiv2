//! What a rule of the app changes in the background is a change of the log too, made by that rule. It keeps what it
//! was about and no rows: the rule would make it again, so it is never taken back from the log, and "Warum?" names
//! it all the same.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension};

use super::{Action, Actor, Made, Rows, Watching, open_change, write_entry};

/// Runs `run` as one change of `rule`. Unlike [`super::keep`] it leaves the transactions of `run` as they are: a
/// rule may commit piece by piece and move a file between two pieces, and one transaction around it all would take
/// back rows whose file is gone. What `run` writes to a subject of "Warum?" is kept with the transaction that wrote
/// it. When no kept row changed the log has no entry. A rule that runs inside a change of the owner is part of
/// that change, and of its "Rückgängig".
pub fn by_rule<T, E: From<rusqlite::Error>>(
    conn: &Connection,
    action: Action,
    rule: &'static str,
    run: impl FnOnce(&Connection) -> Result<T, E>,
) -> Result<T, E> {
    // The table is missing on a connection `watch` never ran on: that fails here, before the rule writes.
    if open_change(conn).optional()?.is_some() {
        return run(conn);
    }
    let made = Made {
        action,
        actor: Actor::Rule(rule),
        at: Timestamp::now(),
        summary: None,
    };
    let change = write_entry(conn, &made)?;
    let watching = match Watching::begin(conn, change, Rows::SubjectsOnly) {
        Ok(watching) => watching,
        Err(error) => {
            forget(conn, change)?;
            return Err(error.into());
        }
    };
    let ran = run(conn);
    let kept: bool = conn.query_row("SELECT kept FROM temp.open_change", [], |row| row.get(0))?;
    watching.end()?;
    if !kept {
        forget(conn, change)?;
    }
    ran
}

/// The entry of a change that wrote no kept row: nothing refers to it, since every subject came with a kept row.
fn forget(conn: &Connection, change: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM changes WHERE id = ?1", [change])
        .map(|_| ())
}
