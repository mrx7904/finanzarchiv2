//! What the dialog that asks before a delete says goes with the documents and what stays, in German. The bookings of
//! a statement go with it; a booking that paid another document stays in its account and loses only its link.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

use crate::kinds::Kind;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
pub struct Consequences {
    pub goes: Vec<String>,
    pub stays: Vec<String>,
}

const VALUES_GO: &str = "Die gelesenen Werte";
const FILE_STAYS: &str = "Die Datei im Papierkorb des Archivs";

/// "Löschen …" of the document shown: `linked` is how many bookings paid it.
pub fn of_one(kind: &str, linked: usize) -> Consequences {
    let statement = kind == Kind::Statement.code();
    let itself = if statement {
        "Der Kontoauszug und seine Buchungen"
    } else {
        "Das Dokument und seine Seiten"
    };
    let mut goes = vec![itself.to_owned(), VALUES_GO.to_owned()];
    let mut stays = vec![FILE_STAYS.to_owned()];
    if linked > 0 {
        goes.push("Die Verknüpfung mit der Buchung".to_owned());
        if !statement {
            stays.push("Die Buchung im Konto".to_owned());
        }
    }
    Consequences { goes, stays }
}

/// "Löschen …" of the documents chosen in the list, also of one chosen by "Entf".
pub fn of_chosen(conn: &Connection, documents: &[i64]) -> rusqlite::Result<Consequences> {
    Ok(of_count(
        documents.len(),
        statements_among(conn, documents)?,
    ))
}

fn statements_among(conn: &Connection, documents: &[i64]) -> rusqlite::Result<usize> {
    let mut statements = 0;
    for document in documents {
        let kind: Option<String> = conn
            .query_row(
                "SELECT kind FROM documents WHERE id = ?1",
                [document],
                |row| row.get(0),
            )
            .optional()?;
        statements += usize::from(kind.as_deref() == Some(Kind::Statement.code()));
    }
    Ok(statements)
}

/// `count` documents, `statements` of them statements.
fn of_count(count: usize, statements: usize) -> Consequences {
    let one = count == 1;
    let itself = if one {
        "Das Dokument und seine Seiten".to_owned()
    } else {
        format!("{count} Dokumente und ihre Seiten")
    };
    let mut goes = vec![
        itself,
        VALUES_GO.to_owned(),
        "Ihre Verknüpfungen mit Buchungen".to_owned(),
    ];
    if statements > 0 {
        goes.push(statement_bookings(statements, one));
    }
    let files = if one {
        FILE_STAYS
    } else {
        "Die Dateien im Papierkorb des Archivs"
    };
    let mut stays = vec![files.to_owned()];
    if statements < count {
        stays.push(other_bookings(statements).to_owned());
    }
    Consequences { goes, stays }
}

fn statement_bookings(statements: usize, one: bool) -> String {
    match (statements, one) {
        (1, true) => "Die Buchungen des Kontoauszugs".to_owned(),
        (1, false) => "Die Buchungen des Kontoauszugs darunter".to_owned(),
        _ => format!("Die Buchungen der {statements} Kontoauszüge darunter"),
    }
}

fn other_bookings(statements: usize) -> &'static str {
    if statements > 0 {
        "Die übrigen Buchungen im Konto, auch die, mit denen die anderen bezahlt wurden"
    } else {
        "Die Buchungen im Konto"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bookings_of_a_chosen_statement_go_with_it() {
        let one_statement = of_count(1, 1);
        assert!(
            one_statement
                .goes
                .contains(&"Die Buchungen des Kontoauszugs".to_owned())
        );
        assert_eq!(one_statement.stays, [FILE_STAYS]);
        let mixed = of_count(3, 2);
        assert!(
            mixed
                .goes
                .contains(&"Die Buchungen der 2 Kontoauszüge darunter".to_owned())
        );
        assert!(
            mixed.stays.contains(
                &"Die übrigen Buchungen im Konto, auch die, mit denen die anderen bezahlt wurden"
                    .to_owned()
            )
        );
    }

    #[test]
    fn the_bookings_stay_when_no_statement_is_chosen() {
        assert_eq!(
            of_count(3, 0),
            Consequences {
                goes: vec![
                    "3 Dokumente und ihre Seiten".into(),
                    VALUES_GO.into(),
                    "Ihre Verknüpfungen mit Buchungen".into()
                ],
                stays: vec![
                    "Die Dateien im Papierkorb des Archivs".into(),
                    "Die Buchungen im Konto".into()
                ],
            }
        );
        assert_eq!(
            of_count(2, 1).goes[3],
            "Die Buchungen des Kontoauszugs darunter"
        );
    }

    #[test]
    fn the_statements_among_the_chosen_are_counted_by_their_kind() {
        let (_dir, archive) = crate::testing::ready_archive();
        let conn = archive.connection();
        let mut chosen = Vec::new();
        for (number, kind) in [(1, "statement"), (2, "invoice"), (3, "statement")] {
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at)
                 VALUES (?1, 'pdf', ?2, 'd.pdf', 1, 'dialog', 'x')",
                rusqlite::params![format!("{number:064x}"), kind],
            )
            .unwrap();
            chosen.push(conn.last_insert_rowid());
        }
        assert_eq!(of_chosen(conn, &chosen).unwrap(), of_count(3, 2));
        assert_eq!(of_chosen(conn, &chosen[1..2]).unwrap(), of_count(1, 0));
    }

    #[test]
    fn a_statement_shown_goes_with_its_bookings_and_a_paid_document_leaves_its_booking() {
        assert_eq!(
            of_one("statement", 0),
            Consequences {
                goes: vec![
                    "Der Kontoauszug und seine Buchungen".into(),
                    VALUES_GO.into()
                ],
                stays: vec![FILE_STAYS.into()],
            }
        );
        assert_eq!(
            of_one("invoice", 1),
            Consequences {
                goes: vec![
                    "Das Dokument und seine Seiten".into(),
                    VALUES_GO.into(),
                    "Die Verknüpfung mit der Buchung".into()
                ],
                stays: vec![FILE_STAYS.into(), "Die Buchung im Konto".into()],
            }
        );
        assert_eq!(of_one("statement", 2).stays, [FILE_STAYS]);
    }
}
