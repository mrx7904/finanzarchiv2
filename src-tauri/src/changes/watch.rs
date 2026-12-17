//! The capture of the log: temporary triggers on every kept table, built from the schema each time the archive is
//! opened, so a later migration never has to keep them in step. They write only while a change is open.

use rusqlite::Connection;

/// The tables whose writes the log does not keep.
pub const NOT_KEPT: &[&str] = &[
    // The log itself.
    "changes",
    "change_rows",
    "change_subjects",
    // The chat keeps its own history.
    "chats",
    "chat_messages",
    // The queue of the intake: its rows come and go with the work, never with a decision.
    "intake_jobs",
    // What a file carries, its text and its XML, written only when a file is read or deleted. The search triggers
    // of the text would run twice on a restore, and the XML is a BLOB that JSON cannot hold.
    "pages",
    "page_lines",
    "page_lines_mended",
    "e_invoices",
];

/// The tables a subject of "Warum?" is a row of, with the kind `change_subjects` stores for it.
const SUBJECTS: &[(&str, &str)] = &[
    ("bookings", "booking"),
    ("documents", "document"),
    ("parties", "party"),
];

/// The kinds that are a subject only through their own row. A booking shows the name and the category of its
/// party, so a change of the party's row counts for every booking of it, but a booking or a document that merely
/// names the party says nothing about the others that name it.
const OWN_ROW_ONLY: &[&str] = &["party"];

/// A column of a table as the schema has it now.
#[derive(Debug, Clone)]
pub(crate) struct Column {
    pub name: String,
    /// A REAL is kept as text of 17 digits, since a number of JSON may lose its last bit.
    pub real: bool,
    /// Its place in the primary key from 1, 0 when it is no part of it.
    pub key: u32,
}

/// A column that names a subject of "Warum?", with the kind of the subject.
struct SubjectColumn {
    kind: &'static str,
    column: String,
}

#[derive(Clone, Copy)]
enum Write {
    Insert,
    Update,
    Delete,
}

/// The strict tables of the archive the log keeps: every one but [`NOT_KEPT`]. A virtual table of the search and
/// `sqlite_sequence` are not strict.
pub fn kept_tables(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT name FROM pragma_table_list WHERE schema = 'main' AND type = 'table' AND strict = 1 ORDER BY name",
    )?;
    let names = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut kept = Vec::new();
    for name in names {
        let name = name?;
        if !NOT_KEPT.contains(&name.as_str()) {
            kept.push(name);
        }
    }
    Ok(kept)
}

/// Builds the capture on the writing connection. An archive older than the log keeps nothing, so a test of a
/// migration may open one.
pub fn watch(conn: &Connection) -> rusqlite::Result<()> {
    if !holds_the_log(conn)? {
        return Ok(());
    }
    conn.execute_batch(
        // `kept` turns 1 with the first kept row the change writes, and back with a rollback of that write.
        "CREATE TEMP TABLE IF NOT EXISTS open_change (id INTEGER NOT NULL, with_rows INTEGER NOT NULL, kept INTEGER NOT NULL DEFAULT 0)",
    )?;
    for table in kept_tables(conn)? {
        let columns = columns_of(conn, &table)?;
        let subjects = subjects_of(conn, &table)?;
        for write in [Write::Insert, Write::Update, Write::Delete] {
            conn.execute_batch(&trigger_sql(&table, write, &columns, &subjects))?;
        }
    }
    Ok(())
}

fn holds_the_log(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'change_rows')",
        [],
        |row| row.get(0),
    )
}

/// The columns of `table` in their order, empty for a table that does not exist.
pub(crate) fn columns_of(conn: &Connection, table: &str) -> rusqlite::Result<Vec<Column>> {
    let mut statement =
        conn.prepare("SELECT name, type, pk FROM pragma_table_info(?1) ORDER BY cid")?;
    let columns = statement.query_map([table], |row| {
        Ok(Column {
            name: row.get(0)?,
            real: row.get::<_, String>(1)?.eq_ignore_ascii_case("REAL"),
            key: row.get(2)?,
        })
    })?;
    columns.collect()
}

/// The columns of the primary key in its order.
pub(crate) fn key_of(columns: &[Column]) -> Vec<&Column> {
    let mut key: Vec<&Column> = columns.iter().filter(|column| column.key > 0).collect();
    key.sort_by_key(|column| column.key);
    key
}

/// The row itself when it is a subject, each column that refers to a subject, and each column named for one,
/// since some name a subject without a foreign key. A kind of [`OWN_ROW_ONLY`] counts only as the row itself.
fn subjects_of(conn: &Connection, table: &str) -> rusqlite::Result<Vec<SubjectColumn>> {
    let mut found: Vec<SubjectColumn> = SUBJECTS
        .iter()
        .filter(|(subject, _)| *subject == table)
        .map(|(_, kind)| SubjectColumn {
            kind,
            column: "id".to_owned(),
        })
        .collect();
    let mut statement =
        conn.prepare(r#"SELECT "from", "table" FROM pragma_foreign_key_list(?1)"#)?;
    let references = statement.query_map([table], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for reference in references {
        let (column, target) = reference?;
        add_subject(&mut found, kind_of_table(&target), column);
    }
    for column in columns_of(conn, table)? {
        add_subject(&mut found, kind_of_name(&column.name), column.name);
    }
    Ok(found)
}

fn add_subject(found: &mut Vec<SubjectColumn>, kind: Option<&'static str>, column: String) {
    let Some(kind) = kind else { return };
    if OWN_ROW_ONLY.contains(&kind) {
        return;
    }
    if !found.iter().any(|subject| subject.column == column) {
        found.push(SubjectColumn { kind, column });
    }
}

fn kind_of_table(table: &str) -> Option<&'static str> {
    SUBJECTS
        .iter()
        .find(|(subject, _)| *subject == table)
        .map(|(_, kind)| *kind)
}

fn kind_of_name(column: &str) -> Option<&'static str> {
    SUBJECTS
        .iter()
        .find(|(_, kind)| column.strip_suffix("_id") == Some(kind))
        .map(|(_, kind)| *kind)
}

/// The trigger of one write to one table. Its identifiers come from the schema and are quoted, never from a value,
/// which is why it is built as text: a trigger takes no parameters.
fn trigger_sql(
    table: &str,
    write: Write,
    columns: &[Column],
    subjects: &[SubjectColumn],
) -> String {
    let (op, rows): (&str, &[&str]) = match write {
        Write::Insert => ("INSERT", &["NEW"]),
        Write::Update => ("UPDATE", &["OLD", "NEW"]),
        Write::Delete => ("DELETE", &["OLD"]),
    };
    let keyed = if matches!(write, Write::Delete) {
        "OLD"
    } else {
        "NEW"
    };
    let before = if rows.contains(&"OLD") {
        json_of("OLD", columns)
    } else {
        "NULL".to_owned()
    };
    let after = if rows.contains(&"NEW") {
        json_of("NEW", columns)
    } else {
        "NULL".to_owned()
    };
    let mut body = format!(
        "UPDATE open_change SET kept = 1 WHERE kept = 0; \
         INSERT INTO change_rows (change_id, table_name, row_key, before, after) \
         SELECT id, {name}, {key}, {before}, {after} FROM open_change WHERE with_rows = 1;",
        name = literal(table),
        key = key_json(keyed, columns),
    );
    for row in rows {
        for subject in subjects {
            let value = format!("{row}.{}", quoted(&subject.column));
            body.push_str(&format!(
                " INSERT OR IGNORE INTO change_subjects (change_id, kind, subject) \
                 SELECT id, {kind}, {value} FROM open_change WHERE {value} IS NOT NULL;",
                kind = literal(subject.kind),
            ));
        }
    }
    format!(
        "CREATE TEMP TRIGGER IF NOT EXISTS {trigger} AFTER {op} ON main.{target} \
         WHEN EXISTS (SELECT 1 FROM open_change){changed} BEGIN {body} END;",
        trigger = quoted(&format!("kept_{table}_{}", op.to_lowercase())),
        target = quoted(table),
        changed = if matches!(write, Write::Update) {
            changed_sql(columns)
        } else {
            String::new()
        },
    )
}

/// An UPDATE that leaves every value as it was changes nothing, so it is not kept.
fn changed_sql(columns: &[Column]) -> String {
    let differ: Vec<String> = columns
        .iter()
        .map(|column| {
            let name = quoted(&column.name);
            format!("OLD.{name} IS NOT NEW.{name}")
        })
        .collect();
    format!(" AND ({})", differ.join(" OR "))
}

/// The row as a JSON object of its columns.
fn json_of(row: &str, columns: &[Column]) -> String {
    let pairs: Vec<String> = columns
        .iter()
        .map(|column| {
            let value = format!("{row}.{}", quoted(&column.name));
            let value = if column.real {
                format!("iif({value} IS NULL, NULL, format('%!.17g', {value}))")
            } else {
                value
            };
            format!("{}, {value}", literal(&column.name))
        })
        .collect();
    format!("json_object({})", pairs.join(", "))
}

/// The values of the primary key as a JSON array, so a row is found again also in a table whose key is text.
fn key_json(row: &str, columns: &[Column]) -> String {
    let values: Vec<String> = key_of(columns)
        .iter()
        .map(|column| format!("{row}.{}", quoted(&column.name)))
        .collect();
    format!("json_array({})", values.join(", "))
}

/// An identifier of the schema, quoted so a column named like a keyword (`left`, `right`, `top`) stays a name.
pub(crate) fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A name of the schema as a string of SQL.
pub(crate) fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}
