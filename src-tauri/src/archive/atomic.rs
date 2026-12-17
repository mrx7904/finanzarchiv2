//! A change to the archive as one piece that nests: a savepoint in place of a transaction.

use std::ops::Deref;

use rusqlite::Connection;

/// Takes back what was written since the newest savepoint of the name and ends it. SQLite allows several savepoints
/// of one name, and both statements act on the newest, so a guard inside a guard ends only its own.
const UNDO: &str = "ROLLBACK TO atomic; RELEASE atomic";

/// All of a change or nothing of it. Outside a transaction it begins one, as `BEGIN DEFERRED` does. Inside one it is
/// a savepoint, so a function that keeps its own writes whole can be called by a change that holds more. Dropped
/// without `commit`, it takes its writes back.
pub(crate) struct Atomic<'c> {
    conn: &'c Connection,
    open: bool,
}

/// Begins a change that nests, see [`Atomic`].
pub(crate) fn atomic(conn: &Connection) -> rusqlite::Result<Atomic<'_>> {
    conn.execute_batch("SAVEPOINT atomic")?;
    Ok(Atomic { conn, open: true })
}

impl Atomic<'_> {
    /// Keeps the writes. The outermost guard commits them to the file, an inner one hands them to the guard around it.
    pub(crate) fn commit(mut self) -> rusqlite::Result<()> {
        self.open = false;
        if let Err(error) = self.conn.execute_batch("RELEASE atomic") {
            // A release that fails would leave the connection in a transaction for good. The first error is the
            // one to tell: a roll back that fails after it changes nothing of the answer.
            let _ = self.conn.execute_batch(UNDO);
            return Err(error);
        }
        Ok(())
    }

    /// Takes the writes back and ends the guard.
    pub(crate) fn rollback(mut self) -> rusqlite::Result<()> {
        self.open = false;
        self.conn.execute_batch(UNDO)
    }
}

impl Deref for Atomic<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.conn
    }
}

impl Drop for Atomic<'_> {
    fn drop(&mut self) {
        if self.open {
            // A drop has no one to answer, and the error that made the caller leave early is the one to tell.
            let _ = self.conn.execute_batch(UNDO);
        }
    }
}
