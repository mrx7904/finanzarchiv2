//! The read values of a document, each with where it stands and who read it, and what paid the document.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::Opened;
use crate::changes::Subject;
use crate::checks;
use crate::commands::change::{LastChangeRow, last_change_of};
use crate::commands::{CommandError, mark_on_page, with_ready};
use crate::commands::{OrInternal, id32};
use crate::documents::FileType;
use crate::documents::detail as stored;
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentValue {
    pub field: String,
    pub name: String,
    pub value: String,
    pub amount: bool,
    /// "read", "checked", "sender" or "owner".
    pub source: String,
    /// Who read the value that counts, in German ("Code", "Modell", "E-Rechnung", "Bild", "Du").
    pub reader: String,
    /// The page the value stands on and its place there as fractions of the page (left, top, width, height), when the
    /// archive stored one.
    pub page: Option<u32>,
    pub mark: Option<Vec<f64>>,
    /// The amount of the document as Steuern marks it on its page: the gross amount, else the first amount, each
    /// where it stands on a page. One value at most.
    pub the_amount: bool,
}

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
    /// A mail has no page to show, its text stands in its place. Null for a type this version does not know and
    /// for a document that is gone.
    pub file_type: Option<FileType>,
    pub values: Vec<DocumentValue>,
    pub paid_by: Vec<PaidBy>,
    /// The person who paid the invoice for the owner.
    pub payer: Option<Payer>,
    /// The owner's word that an account without statements paid it.
    pub outside: Option<PaidOutside>,
    /// What goes and what stays when it is deleted.
    pub deleting: crate::documents::deleting::Consequences,
    /// "Warum?": the last change of the document.
    pub last_change: Option<LastChangeRow>,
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

#[tauri::command(async)]
#[specta::specta]
pub fn document_detail(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentDetail, CommandError> {
    with_ready(&archive, |conn| detail(conn, i64::from(document)))
}

pub fn detail(conn: &rusqlite::Connection, document: i64) -> Result<DocumentDetail, CommandError> {
    let mut values = values_of(conn, document)?;
    mark_the_amount(&mut values);
    let paid_by = paid_by_of(conn, document)?;
    let payer = payer_of(conn, document)?;
    let outside = crate::paid_outside::marked(conn)
        .or_internal()?
        .remove(&document)
        .map(|marked| PaidOutside {
            amount: Cents::new(marked.cents).to_string(),
            why: format!(
                "Du hast es am {} so entschieden.",
                german_day_of(&marked.decided_at)
            ),
        });
    let (file_type, kind) = stored::type_and_kind(conn, document)
        .or_internal()?
        .map_or_else(Default::default, |found| (found.file_type, found.kind));
    Ok(DocumentDetail {
        file_type: FileType::from_code(&file_type),
        deleting: crate::documents::deleting::of_one(&kind, paid_by.len()),
        values,
        paid_by,
        payer,
        outside,
        last_change: last_change_of(conn, Subject::Document(document))?,
    })
}

pub(super) struct Field {
    pub(super) key: &'static str,
    pub(super) name: &'static str,
    /// Stored as cents.
    is_amount: bool,
}

const fn text(key: &'static str, name: &'static str) -> Field {
    Field {
        key,
        name,
        is_amount: false,
    }
}

const fn amount(key: &'static str, name: &'static str) -> Field {
    Field {
        key,
        name,
        is_amount: true,
    }
}

/// In the order the window shows them.
pub(super) const FIELDS: [Field; 16] = [
    text("sender", "Absender"),
    text("employer", "Arbeitgeber"),
    text("invoice_number", "Nummer"),
    text("order_number", "Bestellung"),
    text("item", "Posten"),
    text("invoice_date", "Datum"),
    text("due_date", "Fällig"),
    text("period", "Monat"),
    amount("net", "Netto"),
    amount("vat", "Umsatzsteuer"),
    amount("gross", "Brutto"),
    amount("brutto", "Brutto"),
    amount("netto", "Netto"),
    amount("erstattung", "Erstattung"),
    amount("auszahlung", "Auszahlung"),
    text("iban", "IBAN"),
];

const ISO_DAY_LETTERS: usize = 10;

fn values_of(
    conn: &rusqlite::Connection,
    document: i64,
) -> Result<Vec<DocumentValue>, CommandError> {
    let chosen = checks::chosen(&checks::values(conn, document).or_internal()?);
    let passed = stored::checked_fields(conn, document).or_internal()?;
    FIELDS
        .iter()
        .filter_map(|field| Some((field, chosen.get(field.key)?)))
        .map(|(field, seen)| {
            let place = place_of(conn, document, field.key, &seen.value)?;
            Ok(DocumentValue {
                field: field.key.to_owned(),
                name: field.name.to_owned(),
                value: shown_value(field, seen),
                amount: field.is_amount,
                source: source_of(seen.family, passed.iter().any(|done| done == field.key))
                    .to_owned(),
                reader: reader_word(seen.family).to_owned(),
                page: place.page,
                mark: place.mark,
                the_amount: false,
            })
        })
        .collect()
}

/// An amount as "1.234,56 €", a day as "02.12.2026", anything else as it is stored.
fn shown_value(field: &Field, seen: &checks::Seen) -> String {
    if field.is_amount {
        seen.value.parse::<i64>().map_or_else(
            |_| seen.printed.clone(),
            |cents| Cents::new(cents).to_string(),
        )
    } else if seen.value.len() == ISO_DAY_LETTERS && seen.value.as_bytes().get(4) == Some(&b'-') {
        seen.value.split('-').rev().collect::<Vec<_>>().join(".")
    } else {
        seen.value.clone()
    }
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

fn reader_word(family: &str) -> &'static str {
    match family {
        "owner" => "Du",
        "e-invoice" => "E-Rechnung",
        "code" => "Code",
        "model" => "Modell",
        _ => "Bild",
    }
}

struct Place {
    page: Option<u32>,
    mark: Option<Vec<f64>>,
}

/// The page and the place of the value that counts, the first the archive stored for it.
fn place_of(
    conn: &rusqlite::Connection,
    document: i64,
    field: &str,
    value: &str,
) -> Result<Place, CommandError> {
    let Some(placed) = stored::place_of(conn, document, field, value).or_internal()? else {
        return Ok(Place {
            page: None,
            mark: None,
        });
    };
    Ok(Place {
        // A page is a small number above zero.
        page: placed.page.and_then(|page| u32::try_from(page).ok()),
        mark: placed
            .on_page
            .map(|on| mark_on_page(on.rect, (on.width, on.height))),
    })
}

fn paid_by_of(conn: &rusqlite::Connection, document: i64) -> Result<Vec<PaidBy>, CommandError> {
    stored::paid_with(conn, document)
        .or_internal()?
        .into_iter()
        .map(|paid| {
            Ok(PaidBy {
                booking: id32(paid.booking)?,
                account: id32(paid.account)?,
                account_name: paid.account_name,
                day: paid.day,
                amount: Cents::new(paid.cents.abs()).to_string(),
                incoming: paid.cents > 0,
            })
        })
        .collect()
}

fn payer_of(conn: &rusqlite::Connection, document: i64) -> Result<Option<Payer>, CommandError> {
    crate::paid_by::payers(conn)
        .or_internal()?
        .remove(&document)
        .map(|paid| {
            Ok(Payer {
                party: id32(paid.party)?,
                name: paid.name,
                share: Cents::new(paid.share).to_string(),
                why: format!(
                    "Du hast es am {} so entschieden.",
                    german_day_of(&paid.decided_at)
                ),
            })
        })
        .transpose()
}

/// The owner's day of a stored moment as "02.12.2026", empty when it is no moment.
fn german_day_of(moment: &str) -> String {
    crate::days::local_day(moment)
        .map(crate::days::german)
        .unwrap_or_default()
}

fn mark_the_amount(values: &mut [DocumentValue]) {
    let on_a_page = |value: &DocumentValue| value.page.is_some();
    let at = values
        .iter()
        .position(|value| value.field == "gross" && on_a_page(value))
        .or_else(|| {
            values
                .iter()
                .position(|value| value.amount && on_a_page(value))
        });
    if let Some(value) = at.and_then(|at| values.get_mut(at)) {
        value.the_amount = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(field: &str, amount: bool, page: Option<u32>) -> DocumentValue {
        DocumentValue {
            field: field.to_owned(),
            name: field.to_owned(),
            value: "1,00 €".to_owned(),
            amount,
            source: "read".to_owned(),
            reader: "Code".to_owned(),
            page,
            mark: None,
            the_amount: false,
        }
    }

    fn marked(mut values: Vec<DocumentValue>) -> Vec<String> {
        mark_the_amount(&mut values);
        values
            .into_iter()
            .filter(|value| value.the_amount)
            .map(|value| value.field)
            .collect()
    }

    #[test]
    fn the_amount_of_a_document_is_its_gross_amount_on_a_page_else_its_first_amount_on_one() {
        assert_eq!(
            marked(vec![
                value("net", true, Some(1)),
                value("gross", true, Some(2)),
            ]),
            ["gross"]
        );
        assert_eq!(
            marked(vec![
                value("gross", true, None),
                value("number", false, Some(1)),
                value("net", true, Some(1)),
                value("tax", true, Some(1)),
            ]),
            ["net"]
        );
        assert!(marked(vec![value("gross", true, None)]).is_empty());
    }
}
