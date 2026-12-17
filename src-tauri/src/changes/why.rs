//! "Warum?" from the log: the last change of a booking, a document or the values of a depot that still stands, when
//! and by whom.

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::Action;

/// What "Warum?" is asked about.
#[derive(Debug, Clone, Copy)]
pub enum Subject {
    Booking(i64),
    Document(i64),
    /// The values of the depot of an account, which only the owner and the chat write, so the rows of the log name
    /// each change of them.
    DepotValues(i64),
}

/// Who made a change, as the log holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum By {
    Window,
    Rule { rule: String },
    Chat { sentence: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastChange {
    pub change: i64,
    pub action: Action,
    pub by: By,
    pub summary: Option<String>,
    /// The moment as stored, RFC 3339 in UTC.
    pub at: String,
    /// Whether `changes::undo` would take it back: no rule made it and its rows can restore it.
    pub undoable: bool,
}

/// The last change of `subject` that was not taken back. A booking also shows the name and the category of its
/// party, so a change of its party counts as its own.
pub fn last_of(conn: &Connection, subject: Subject) -> rusqlite::Result<Option<LastChange>> {
    match subject {
        Subject::Booking(id) => last_of_kind(conn, "booking", id),
        Subject::Document(id) => last_of_kind(conn, "document", id),
        Subject::DepotValues(account) => last_of_depot(conn, account),
    }
}

fn last_of_kind(conn: &Connection, kind: &str, id: i64) -> rusqlite::Result<Option<LastChange>> {
    conn.query_row(
        "SELECT c.id, c.action, c.actor, c.rule, c.sentence, c.summary, c.made_at
         FROM change_subjects s JOIN changes c ON c.id = s.change_id
         WHERE c.action <> ?3 AND c.undone_by IS NULL
           AND ((s.kind = ?1 AND s.subject = ?2)
             OR (?1 = 'booking' AND s.kind = 'party'
                 AND s.subject = (SELECT party_id FROM bookings WHERE id = ?2)))
         ORDER BY c.id DESC LIMIT 1",
        params![kind, id, Action::Undo.code()],
        last_change,
    )
    .optional()
}

fn last_of_depot(conn: &Connection, account: i64) -> rusqlite::Result<Option<LastChange>> {
    conn.query_row(
        "SELECT c.id, c.action, c.actor, c.rule, c.sentence, c.summary, c.made_at
         FROM change_rows r JOIN changes c ON c.id = r.change_id
         WHERE r.table_name = 'depot_values' AND c.action <> ?2 AND c.undone_by IS NULL
           AND ?1 IN (json_extract(r.before, '$.account_id'), json_extract(r.after, '$.account_id'))
         ORDER BY c.id DESC LIMIT 1",
        params![account, Action::Undo.code()],
        last_change,
    )
    .optional()
}

fn last_change(row: &Row<'_>) -> rusqlite::Result<LastChange> {
    let code: String = row.get(1)?;
    let action = Action::from_code(&code)
        .ok_or_else(|| rusqlite::Error::InvalidColumnType(1, "action".to_owned(), Type::Text))?;
    let by = match row.get::<_, String>(2)?.as_str() {
        "rule" => By::Rule {
            rule: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
        },
        "chat" => By::Chat {
            sentence: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
        },
        _ => By::Window,
    };
    Ok(LastChange {
        change: row.get(0)?,
        undoable: !matches!(by, By::Rule { .. }) && action.undoable(),
        action,
        by,
        summary: row.get(5)?,
        at: row.get(6)?,
    })
}
