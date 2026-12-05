//! The commands of the view "Dokumente" as designed (#46): the read values of a document with where
//! each stands and the bookings that paid it, deleting a document, showing its file, and the page
//! "Bestellungen" with "Rechnung zuordnen …" and "Braucht keine Rechnung".

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use rusqlite::OptionalExtension;

use super::CommandError;
use crate::archive::Opened;
use crate::checks;
use crate::money::Cents;

/// The fields the window shows, in this order, with their German names. Amounts are cents.
const FIELDS: [(&str, &str, bool); 16] = [
    ("sender", "Absender", false),
    ("employer", "Arbeitgeber", false),
    ("invoice_number", "Nummer", false),
    ("order_number", "Bestellung", false),
    ("item", "Posten", false),
    ("invoice_date", "Datum", false),
    ("due_date", "Fällig", false),
    ("period", "Monat", false),
    ("net", "Netto", true),
    ("vat", "Umsatzsteuer", true),
    ("gross", "Brutto", true),
    ("brutto", "Brutto", true),
    ("netto", "Netto", true),
    ("erstattung", "Erstattung", true),
    ("auszahlung", "Auszahlung", true),
    ("iban", "IBAN", false),
];

/// A read value: its name, the value as the window shows it, and where it stands.
#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentValue {
    pub field: String,
    pub name: String,
    pub value: String,
    pub amount: bool,
    /// "read", "checked", "sender" or "owner".
    pub source: String,
    /// Who read the value that counts, in German ("Code", "Modell", "E-Rechnung", "Bild", "Du") (#88).
    pub reader: String,
    /// The page the value stands on and its place there as fractions of the page (left, top, width, height), when the
    /// archive stored one (FA-15).
    pub page: Option<u32>,
    pub mark: Option<Vec<f64>>,
}

/// The reader of a value as the window names it.
fn reader_word(family: &str) -> &'static str {
    match family {
        "owner" => "Du",
        "e-invoice" => "E-Rechnung",
        "code" => "Code",
        "model" => "Modell",
        _ => "Bild",
    }
}

/// A stored place: its page, the box of the value and the size of the page.
type Place = (
    Option<i64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

/// The page and the place of the value that counts, the first the archive stored for it.
fn place_of(
    conn: &rusqlite::Connection,
    document: i64,
    field: &str,
    value: &str,
) -> Result<(Option<u32>, Option<Vec<f64>>), CommandError> {
    let found: Option<Place> = conn
        .query_row(
            "SELECT fv.page, fv.left, fv.bottom, fv.right, fv.top, p.width, p.height FROM field_values fv
             LEFT JOIN pages p ON p.document_id = fv.document_id AND p.number = fv.page
             WHERE fv.document_id = ?1 AND fv.field = ?2 AND fv.value = ?3 AND fv.page IS NOT NULL
             ORDER BY fv.top IS NULL, fv.id LIMIT 1",
            rusqlite::params![document, field, value],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)),
        )
        .optional()
        .map_err(internal)?;
    let Some((page, left, bottom, right, top, width, height)) = found else {
        return Ok((None, None));
    };
    let page = page.and_then(|page| u32::try_from(page).ok());
    let mark = match (left, bottom, right, top, width, height) {
        (Some(left), Some(bottom), Some(right), Some(top), Some(width), Some(height))
            if width > 0.0 && height > 0.0 =>
        {
            Some(vec![
                left / width,
                (height - top) / height,
                (right - left) / width,
                (top - bottom) / height,
            ])
        }
        _ => None,
    };
    Ok((page, mark))
}

/// A booking that paid a document.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidBy {
    pub booking: u32,
    pub account: u32,
    pub account_name: String,
    /// ISO day.
    pub day: String,
    pub amount: String,
    pub incoming: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDetail {
    /// A mail has no page to show, its text stands in its place (#158).
    pub file_type: String,
    pub values: Vec<DocumentValue>,
    pub paid_by: Vec<PaidBy>,
    /// The person who paid the invoice for the owner (#166).
    pub payer: Option<Payer>,
    /// The owner's word that an account without statements paid it (#167).
    pub outside: Option<PaidOutside>,
}

/// An invoice paid from an account without statements: the decision with its "Warum?", undone by
/// `undo_paid_outside`.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidOutside {
    /// What counts as spending, "59,90 €".
    pub amount: String,
    /// "Warum?": who decided it and when.
    pub why: String,
}

/// Who paid an invoice for the owner: the decision with its "Warum?", undone by `undo_paid_by`.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Payer {
    pub party: u32,
    pub name: String,
    /// The owner's share, "250,00 €".
    pub share: String,
    /// "Warum?": who decided it and when.
    pub why: String,
}

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&crate::archive::Archive) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    run(ready)
}

fn internal<E>(_: E) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(internal)
}

/// Where a value stands: the owner's, the sender's own data, checked by the archive, or read.
pub fn source_of(family: &str, checked: bool) -> &'static str {
    match family {
        "owner" => "owner",
        "e-invoice" => "sender",
        _ if checked => "checked",
        _ => "read",
    }
}

/// The owner's day (#140) of a stored moment as "02.12.2026", empty when it is no moment.
fn local_day(moment: &str) -> String {
    moment
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|at| {
            at.to_zoned_datetime(jiff::tz::TimeZone::system())
                .date()
                .strftime("%d.%m.%Y")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn detail(conn: &rusqlite::Connection, document: i64) -> Result<DocumentDetail, CommandError> {
    let chosen = checks::chosen(&checks::values(conn, document).map_err(internal)?);
    let passed: Vec<String> = conn
        .prepare("SELECT field FROM field_checks WHERE document_id = ?1 AND passed = 1 AND field IS NOT NULL AND check_id IN (?2, ?3)")
        .map_err(internal)?
        .query_map(rusqlite::params![document, checks::AGREE, checks::SUM], |row| row.get(0))
        .map_err(internal)?
        .collect::<rusqlite::Result<_>>()
        .map_err(internal)?;
    let values = FIELDS
        .iter()
        .filter_map(|(field, name, amount)| {
            let seen = chosen.get(*field)?;
            let value = if *amount {
                seen.value.parse::<i64>().map_or_else(
                    |_| seen.printed.clone(),
                    |cents| Cents::new(cents).to_string(),
                )
            } else if seen.value.len() == 10 && seen.value.as_bytes().get(4) == Some(&b'-') {
                seen.value.split('-').rev().collect::<Vec<_>>().join(".")
            } else {
                seen.value.clone()
            };
            Some((*field, *name, *amount, value, seen))
        })
        .map(|(field, name, amount, value, seen)| {
            let (page, mark) = place_of(conn, document, field, &seen.value)?;
            Ok(DocumentValue {
                field: field.to_owned(),
                name: name.to_owned(),
                value,
                amount,
                source: source_of(seen.family, passed.iter().any(|done| done == field)).to_owned(),
                reader: reader_word(seen.family).to_owned(),
                page,
                mark,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let paid_by = conn
        .prepare(
            // A transfer to the person who paid the invoice shows the part it gives this invoice (#166).
            // So does a settlement of a credit card the owner chose for an invoice (#167): the invoice's own amount.
            "SELECT b.id, b.account_id, a.name, b.day,
                    iif(l.rule = 'reimbursement' OR (l.rule = 'link.owner:1' AND abs(l.cents) < abs(b.amount_cents)), l.cents, b.amount_cents) FROM links l
             JOIN bookings b ON b.id = l.booking_id JOIN accounts a ON a.id = b.account_id
             WHERE l.document_id = ?1 AND l.undone_at IS NULL ORDER BY b.day",
        )
        .map_err(internal)?
        .query_map([document], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?
        .into_iter()
        .map(|(booking, account, account_name, day, cents)| {
            Ok(PaidBy {
                booking: id32(booking)?,
                account: id32(account)?,
                account_name,
                day,
                amount: Cents::new(cents.abs()).to_string(),
                incoming: cents > 0,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    let payer = crate::paid_by::payers(conn)
        .map_err(internal)?
        .remove(&document)
        .map(|paid| {
            let decided = paid
                .decided_at
                .parse::<jiff::Timestamp>()
                .ok()
                .map(|at| {
                    at.to_zoned_datetime(jiff::tz::TimeZone::system())
                        .date()
                        .strftime("%d.%m.%Y")
                        .to_string()
                })
                .unwrap_or_default();
            Ok(Payer {
                party: id32(paid.party)?,
                name: paid.name,
                share: Cents::new(paid.share).to_string(),
                why: format!("Du hast es am {decided} so entschieden."),
            })
        })
        .transpose()?;
    let outside = crate::paid_outside::marked(conn)
        .map_err(internal)?
        .remove(&document)
        .map(|marked| PaidOutside {
            amount: Cents::new(marked.cents).to_string(),
            why: format!(
                "Du hast es am {} so entschieden.",
                local_day(&marked.decided_at)
            ),
        });
    let file_type: String = conn
        .query_row(
            "SELECT file_type FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()
        .map_err(internal)?
        .unwrap_or_default();
    Ok(DocumentDetail {
        file_type,
        values,
        paid_by,
        payer,
        outside,
    })
}

/// The read values of a document and the bookings that paid it.
#[tauri::command(async)]
#[specta::specta]
pub fn document_detail(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentDetail, CommandError> {
    with_ready(&archive, |ready| {
        detail(ready.connection(), i64::from(document))
    })
}

/// "Löschen …": the document and every row about it go, a statement with its bookings. The file
/// goes to the Papierkorb of the archive.
#[tauri::command(async)]
#[specta::specta]
pub fn delete_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    delete_all(&archive, &[document])
}

/// "Löschen …" of several documents chosen at once (#72): one question, one call.
#[tauri::command(async)]
#[specta::specta]
pub fn delete_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    documents: Vec<u32>,
) -> Result<(), CommandError> {
    delete_all(&archive, &documents)
}

fn delete_all(archive: &Mutex<Opened>, documents: &[u32]) -> Result<(), CommandError> {
    with_ready(archive, |ready| {
        let conn = ready.connection();
        let root = crate::documents::archive_root(ready.path());
        // One change for all of them (#129): a failure in the middle leaves every document as it was.
        let gone = crate::documents::in_savepoint(conn, || {
            let mut gone = Vec::new();
            for document in documents {
                let id = i64::from(*document);
                crate::statements::forget(conn, id)?;
                gone.push(crate::documents::delete_rows(conn, &root, id)?);
            }
            Ok(gone)
        })
        .map_err(internal)?;
        for one in gone {
            one.to_trash(&root);
        }
        // What the deleted bookings were half of or paid is looked for again.
        crate::moves::find(conn, jiff::Timestamp::now()).map_err(internal)?;
        crate::links::find(conn, jiff::Timestamp::now()).map_err(internal)?;
        // A document that waited as the twin of one of these is judged again.
        let twins: Vec<i64> = conn
            .prepare(
                "SELECT DISTINCT document_id FROM field_checks WHERE check_id = ?1 AND passed = 0",
            )
            .map_err(internal)?
            .query_map([checks::DUPLICATE], |row| row.get(0))
            .map_err(internal)?
            .collect::<rusqlite::Result<_>>()
            .map_err(internal)?;
        for twin in twins {
            checks::decide(conn, twin, jiff::Timestamp::now()).map_err(internal)?;
        }
        Ok(())
    })
}

/// "Datei im Ordner zeigen": the file manager of the system opens with the file chosen.
#[tauri::command(async)]
#[specta::specta]
pub fn reveal_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    let path = with_ready(&archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        crate::documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(internal)?
            .map(|(path, _)| path)
            .ok_or_else(CommandError::not_found)
    })?;
    show_in_folder(&path)
}

/// "Protokoll im Ordner zeigen" of Einstellungen › Archiv (#70): the log of the core, chosen in its folder.
#[tauri::command(async)]
#[specta::specta]
pub fn reveal_log() -> Result<(), CommandError> {
    let path = crate::log::file().ok_or_else(CommandError::not_found)?;
    if !path.exists() {
        // An empty log is a good sign; the folder opens with nothing chosen.
        return show_in_folder(path.parent().unwrap_or(&path));
    }
    show_in_folder(&path)
}

/// "Öffnen" (#72): the original in the program of the system. The core resolves the path from the archive itself, the
/// window sends only the number of the document, so nothing outside the archive folder can be opened this way, and the
/// window needs no opener permission at all.
#[tauri::command(async)]
#[specta::specta]
pub fn open_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<(), CommandError> {
    let path = with_ready(&archive, |ready| {
        let root = crate::documents::archive_root(ready.path());
        crate::documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(internal)?
            .map(|(path, _)| path)
            .filter(|path| path.starts_with(&root) && path.exists())
            .ok_or_else(CommandError::not_found)
    })?;
    let mut command = match std::env::consts::OS {
        "windows" => std::process::Command::new("explorer"),
        "macos" => std::process::Command::new("open"),
        _ => std::process::Command::new("xdg-open"),
    };
    command.arg(&path).spawn().map(|_| ()).map_err(internal)
}

/// The file manager of the system with `path` chosen.
pub(super) fn show_in_folder(path: &std::path::Path) -> Result<(), CommandError> {
    let mut command = match std::env::consts::OS {
        "windows" => {
            let mut command = std::process::Command::new("explorer");
            command.arg(format!("/select,{}", path.display()));
            command
        }
        "macos" => {
            let mut command = std::process::Command::new("open");
            command.arg("-R").arg(path);
            command
        }
        _ => {
            let mut command = std::process::Command::new("xdg-open");
            command.arg(path.parent().unwrap_or(path));
            command
        }
    };
    command.spawn().map(|_| ()).map_err(internal)
}

/// "Braucht keine Rechnung" (`needs` false) and its undoing (`needs` true).
#[tauri::command(async)]
#[specta::specta]
pub fn set_order_needs_invoice(
    archive: State<'_, Arc<Mutex<Opened>>>,
    order: u32,
    needs: bool,
) -> Result<(), CommandError> {
    with_ready(&archive, |ready| {
        crate::orders::set_needs_invoice(
            ready.connection(),
            i64::from(order),
            needs,
            jiff::Timestamp::now(),
        )
        .map_err(internal)?
        .then_some(())
        .ok_or_else(CommandError::not_found)
    })
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceCandidate {
    pub document: u32,
    pub name: String,
    pub gross: Option<String>,
    /// ISO day.
    pub day: Option<String>,
}

/// The invoices no order holds, the likeliest for this order first.
#[tauri::command(async)]
#[specta::specta]
pub fn order_invoice_candidates(
    archive: State<'_, Arc<Mutex<Opened>>>,
    order: u32,
) -> Result<Vec<InvoiceCandidate>, CommandError> {
    with_ready(&archive, |ready| {
        crate::orders::candidates(ready.connection(), i64::from(order))
            .map_err(internal)?
            .into_iter()
            .map(|candidate| {
                Ok(InvoiceCandidate {
                    document: id32(candidate.document)?,
                    name: candidate.name,
                    gross: candidate.gross.map(|cents| cents.to_string()),
                    day: candidate.day,
                })
            })
            .collect()
    })
}

/// "Rechnung zuordnen …".
#[tauri::command(async)]
#[specta::specta]
pub fn assign_order_invoice(
    archive: State<'_, Arc<Mutex<Opened>>>,
    order: u32,
    document: u32,
) -> Result<(), CommandError> {
    with_ready(&archive, |ready| {
        crate::orders::assign(ready.connection(), i64::from(order), i64::from(document))
            .map_err(internal)?
            .then_some(())
            .ok_or_else(CommandError::not_found)
    })
}

pub mod sender;
pub mod table;

/// The documents that came in per month by kind, for the strip of Dokumente at L (#88).
#[tauri::command(async)]
#[specta::specta]
pub fn documents_by_month(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<sender::MonthIn>, CommandError> {
    super::read(&reading, &archive, sender::months_in)
}

/// The sender of a document and its documents (#88).
#[tauri::command(async)]
#[specta::specta]
pub fn sender_documents(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
) -> Result<sender::SenderRow, CommandError> {
    super::read(&reading, &archive, |conn| {
        sender::of_document(conn, i64::from(document))
    })
}

/// The text of a page with the lines that carry a value (#88).
#[tauri::command(async)]
#[specta::specta]
pub fn page_text(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
    page: u32,
) -> Result<Vec<sender::TextLine>, CommandError> {
    super::read(&reading, &archive, |conn| {
        sender::page_text(conn, i64::from(document), i64::from(page))
    })
}

/// A statement exported as CSV as a table, in place of its page (#102).
#[tauri::command(async)]
#[specta::specta]
pub fn statement_table(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    document: u32,
) -> Result<table::StatementTable, CommandError> {
    super::read(&reading, &archive, |conn| {
        table::of_document(conn, i64::from(document))
    })
}

#[cfg(test)]
mod tests;

/// A field the owner may add to a document of its kind (#61): its key and its German name.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FieldChoice {
    pub field: String,
    pub name: String,
}

fn refused_or_internal(error: crate::review::AnswerError) -> CommandError {
    match error {
        crate::review::AnswerError::Refused(refused) => CommandError::refused(refused.to_string()),
        crate::review::AnswerError::Database(_) => CommandError::internal(),
    }
}

/// "Ändern" of a value (#61): the owner's value, parsed as in "Prüfen"; the document is checked again. Returns the
/// values as they stand now.
#[tauri::command(async)]
#[specta::specta]
pub fn correct_value(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    field: String,
    text: String,
) -> Result<DocumentDetail, CommandError> {
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        crate::corrections::correct(
            conn,
            i64::from(document),
            &field,
            &text,
            jiff::Timestamp::now(),
        )
        .map_err(refused_or_internal)?;
        detail(conn, i64::from(document))
    })
}

/// "Rückgängig" of a correction: the read value counts again.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_correction(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    field: String,
) -> Result<DocumentDetail, CommandError> {
    with_ready(&archive, |ready| {
        let conn = ready.connection();
        crate::corrections::undo(conn, i64::from(document), &field, jiff::Timestamp::now())
            .map_err(refused_or_internal)?;
        detail(conn, i64::from(document))
    })
}

/// "Art ändern …": the document becomes the kind and is read and checked again.
#[tauri::command(async)]
#[specta::specta]
pub fn change_kind(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    kind: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |ready| {
        crate::corrections::change_kind(
            ready.connection(),
            i64::from(document),
            crate::kinds::Kind::from_code(&kind),
            jiff::Timestamp::now(),
        )
        .map(|_| ())
        .map_err(refused_or_internal)
    })
}

/// The fields of the document's kind that the window can show, for "Wert hinzufügen".
#[tauri::command(async)]
#[specta::specta]
pub fn document_fields(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<Vec<FieldChoice>, CommandError> {
    with_ready(&archive, |ready| {
        let fields = crate::corrections::fields(ready.connection(), i64::from(document))
            .map_err(internal)?;
        Ok(fields
            .into_iter()
            .filter_map(|(field, _)| {
                FIELDS
                    .iter()
                    .find(|(known, _, _)| *known == field)
                    .map(|(_, name, _)| FieldChoice {
                        field: field.to_owned(),
                        name: (*name).to_owned(),
                    })
            })
            .collect())
    })
}

/// "Zur Frage": the reason a waiting document is asked about first in "Prüfen", none for any other.
#[tauri::command(async)]
#[specta::specta]
pub fn document_question(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<Option<String>, CommandError> {
    with_ready(&archive, |ready| {
        crate::corrections::first_question(ready.connection(), i64::from(document))
            .map_err(internal)
    })
}
